package com.turbotransfer.data.repository

import android.content.Context
import android.media.MediaScannerConnection
import com.turbotransfer.UriUtils
import com.turbotransfer.core.common.DispatcherProvider
import com.turbotransfer.core.common.Resource
import com.turbotransfer.core.util.TransferLockManager
import com.turbotransfer.data.source.local.SettingsLocalDataSource
import com.turbotransfer.data.source.rust.RustCoreDataSource
import com.turbotransfer.domain.model.HistoryItem
import com.turbotransfer.domain.model.SelectedFileInfo
import com.turbotransfer.domain.model.TransferProgressInfo
import com.turbotransfer.domain.model.TransferSession
import com.turbotransfer.domain.model.TransferStatus
import com.turbotransfer.service.TransferService
import dagger.hilt.android.qualifiers.ApplicationContext
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.emitAll
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.shareIn
import kotlinx.coroutines.flow.transformWhile
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import uniffi.turbotransfer_core.FfiTransferRole
import uniffi.turbotransfer_core.FfiTransferStatus
import uniffi.turbotransfer_core.FfiTransportPreference

private const val BENCHMARK_FILE_NAME = "benchmark_payload.bin"

@Singleton
open class TransferRepositoryImpl(
        private val context: Context?,
        private val rustCoreDataSource: RustCoreDataSource?,
        private val settingsLocalDataSource: SettingsLocalDataSource?,
        private val transferLockManager: TransferLockManager?,
        private val dispatcherProvider: DispatcherProvider?,
        private val historyRepository: HistoryRepositoryImpl?,
        @Suppress("UNUSED_PARAMETER") dummy: Unit?
) {
    @Inject
    constructor(
            @ApplicationContext context: Context,
            rustCoreDataSource: RustCoreDataSource,
            settingsLocalDataSource: SettingsLocalDataSource,
            transferLockManager: TransferLockManager,
            dispatcherProvider: DispatcherProvider,
            historyRepository: HistoryRepositoryImpl
    ) : this(
            context,
            rustCoreDataSource,
            settingsLocalDataSource,
            transferLockManager,
            dispatcherProvider,
            historyRepository,
            null
    )

    constructor() : this(null, null, null, null, null, null, null)

    private val _activeSessionFlow = MutableStateFlow<TransferSession?>(null)
    open val activeSessionFlow: StateFlow<TransferSession?> = _activeSessionFlow.asStateFlow()

    private val _isListeningFlow = MutableStateFlow(false)
    open val isListeningFlow: StateFlow<Boolean> = _isListeningFlow.asStateFlow()

    private val _isReceiveArmedFlow = MutableStateFlow(false)
    open val isReceiveArmedFlow: StateFlow<Boolean> = _isReceiveArmedFlow.asStateFlow()

    private val _isReceiveYieldedForTxFlow = MutableStateFlow(false)
    open val isReceiveYieldedForTxFlow: StateFlow<Boolean> = _isReceiveYieldedForTxFlow.asStateFlow()

    private val receiveModeMutex = Mutex()

    private val _transportPrefFlow = MutableStateFlow(FfiTransportPreference.AUTOMATIC)
    open val transportPrefFlow: StateFlow<FfiTransportPreference> = _transportPrefFlow.asStateFlow()

    private val _activePeerNameFlow = MutableStateFlow("Nearby PC")
    open val activePeerNameFlow: StateFlow<String> = _activePeerNameFlow.asStateFlow()

    open fun setTransportPreference(pref: FfiTransportPreference) {
        _transportPrefFlow.value = pref
    }

    open fun setActivePeerName(name: String) {
        if (name.isNotBlank()) {
            _activePeerNameFlow.value = name
        }
    }

    private val _batchQueueFlow = MutableStateFlow<List<SelectedFileInfo>>(emptyList())
    open val batchQueueFlow: StateFlow<List<SelectedFileInfo>> = _batchQueueFlow.asStateFlow()

    private val _currentQueueIndexFlow = MutableStateFlow(0)
    open val currentQueueIndexFlow: StateFlow<Int> = _currentQueueIndexFlow.asStateFlow()

    open fun setBatchQueue(files: List<SelectedFileInfo>) {
        _batchQueueFlow.value = files
        _currentQueueIndexFlow.value = 0
    }

    open fun updateCurrentQueueIndex(index: Int) {
        _currentQueueIndexFlow.value = index
    }

    open fun clearBatchQueue() {
        _batchQueueFlow.value = emptyList()
        _currentQueueIndexFlow.value = 0
    }

    private val _receiveStatusFlow = MutableStateFlow("Idle")
    open val receiveStatusFlow: StateFlow<String> = _receiveStatusFlow.asStateFlow()

    private val _receiveDestDirFlow by lazy {
        MutableStateFlow(settingsLocalDataSource?.getReceiveDestDir() ?: "/sdcard/Download")
    }
    open val receiveDestDirFlow: StateFlow<String>
        get() = _receiveDestDirFlow.asStateFlow()

    open fun setReceiveDestDir(path: String) {
        settingsLocalDataSource?.setReceiveDestDir(path)
        _receiveDestDirFlow.value = path
    }

    open fun setActiveSession(session: TransferSession?) {
        _activeSessionFlow.value = session
        if (session != null && context != null) {
            TransferService.start(context, session.transferId)
        }
    }

    open fun clearActiveSession() {
        _activeSessionFlow.value = null
        if (context != null) {
            TransferService.stop(context)
        }
    }

    open suspend fun startTransfer(
            filePath: String,
            address: String?,
            fileName: String?
    ): Resource<String> = startTransfer(filePath, address, fileName, _transportPrefFlow.value)

    open suspend fun startTransfer(
            filePath: String,
            address: String?,
            fileName: String?,
            transportPref: FfiTransportPreference
    ): Resource<String> {
        // Yield only the local TCP listener on port 9876 during outgoing TX;
        // LocalOnlyHotspot stays alive so SSID/passphrase never rotate mid-session.
        receiveModeMutex.withLock {
            if (_isListeningFlow.value || _isReceiveArmedFlow.value) {
                val wasListening = _isListeningFlow.value
                rustCoreDataSource?.stopReceiveMode()
                if (wasListening) {
                    transferLockManager?.releaseLocks()
                }
                _isListeningFlow.value = false
                if (_isReceiveArmedFlow.value) {
                    _isReceiveYieldedForTxFlow.value = true
                    _receiveStatusFlow.value = "Paused while sending"
                }
            }
        }

        val ds = rustCoreDataSource ?: return Resource.Error("RustCoreDataSource unavailable")
        val result =
                ds.startTransfer(
                        filePath = filePath,
                        fileName = fileName,
                        deviceId = null,
                        transportPref = transportPref,
                        address = address?.ifBlank { null }
                )
        return result.fold(
                onSuccess = { transferId ->
                    val name = fileName ?: File(filePath).name
                    val size = if (File(filePath).exists()) File(filePath).length() else 0L
                    val session =
                            TransferSession(
                                    transferId = transferId,
                                    fileName = name,
                                    fileSize = size,
                                    formattedSize = UriUtils.formatFileSize(size),
                                    filePath = filePath,
                                    isOutgoing = true
                            )
                    _activeSessionFlow.value = session
                    if (context != null) {
                        TransferService.start(context, transferId)
                    }
                    Resource.Success(transferId)
                },
                onFailure = { error ->
                    Resource.Error(error.message ?: "Failed to start transfer", error)
                }
        )
    }

    open suspend fun resumeArmedReceiveIfNeeded(destDir: String): Boolean {
        if (!_isReceiveArmedFlow.value) return false
        if (_isListeningFlow.value) {
            _isReceiveYieldedForTxFlow.value = false
            return true
        }
        val res = enterReceiveMode(destDir, "0.0.0.0:9876")
        if (res is Resource.Success) {
            _isReceiveYieldedForTxFlow.value = false
            return true
        }
        return false
    }

    private val progressScope: CoroutineScope by lazy {
        CoroutineScope(SupervisorJob() + (dispatcherProvider?.io ?: kotlinx.coroutines.Dispatchers.IO))
    }
    private val activeProgressFlows = ConcurrentHashMap<String, SharedFlow<TransferProgressInfo?>>()

    private fun isTerminalProgress(progress: TransferProgressInfo?): Boolean =
            progress != null &&
                    (progress.status == TransferStatus.COMPLETED ||
                            progress.status == TransferStatus.FAILED ||
                            progress.status == TransferStatus.CANCELLED)

    private fun createSharedProgressFlow(transferId: String): SharedFlow<TransferProgressInfo?> {
        var sharedRef: SharedFlow<TransferProgressInfo?>? = null
        val shared =
                flow {
                            transferLockManager?.acquireLocks()
                            var nullSamples = 0
                            try {
                                while (true) {
                                    val progress = rustCoreDataSource?.getProgress(transferId)
                                    progress?.peerName?.takeIf { it.isNotBlank() }?.let {
                                        setActivePeerName(it)
                                    }
                                    nullSamples = if (progress == null) nullSamples + 1 else 0
                                    emit(progress)
                                    // A transient null must not strand the UI in Listening state.
                                    if (isTerminalProgress(progress) || nullSamples >= 30) {
                                        break
                                    }
                                    delay(180)
                                }
                            } finally {
                                sharedRef?.let { activeProgressFlows.remove(transferId, it) }
                                transferLockManager?.releaseLocks()
                            }
                        }
                        .shareIn(
                                scope = progressScope,
                                started =
                                        SharingStarted.WhileSubscribed(
                                                stopTimeoutMillis = 250L,
                                                replayExpirationMillis = 0L
                                        ),
                                replay = 1
                        )
        sharedRef = shared
        return shared
    }

    /**
     * Shares one active core polling loop per transfer ID across all UI/service collectors so
     * concurrent observers never multiply FFI mutex pressure or EMA speed distortion.
     */
    open fun observeTransferProgress(transferId: String): Flow<TransferProgressInfo?> = flow {
        val shared =
                activeProgressFlows.computeIfAbsent(transferId) { id ->
                    createSharedProgressFlow(id)
                }
        emitAll(
                shared.transformWhile { progress ->
                    emit(progress)
                    !isTerminalProgress(progress)
                }
        )
    }

    open suspend fun enterReceiveMode(destDir: String, address: String?): Resource<String> =
            receiveModeMutex.withLock {
                val ds = rustCoreDataSource ?: return@withLock Resource.Error("RustCoreDataSource unavailable")
                val wasListening = _isListeningFlow.value
                if (!wasListening) {
                    transferLockManager?.acquireLocks()
                }
                val result = ds.enterReceiveMode(address, destDir)
                result.fold(
                        onSuccess = { statusMsg ->
                            _isReceiveArmedFlow.value = true
                            _isReceiveYieldedForTxFlow.value = false
                            _isListeningFlow.value = true
                            _receiveStatusFlow.value = statusMsg
                            Resource.Success(statusMsg)
                        },
                        onFailure = { error ->
                            if (!wasListening) {
                                transferLockManager?.releaseLocks()
                            }
                            _isListeningFlow.value = false
                            _isReceiveArmedFlow.value = false
                            _isReceiveYieldedForTxFlow.value = false
                            Resource.Error(error.message ?: "Failed to enter receive mode", error)
                        }
                )
            }

    open suspend fun stopReceiveMode(): Boolean = yieldReceiveListener()

    open suspend fun yieldReceiveListener(): Boolean =
            receiveModeMutex.withLock {
                if (!_isListeningFlow.value) {
                    return@withLock false
                }
                val stopped = rustCoreDataSource?.stopReceiveMode() ?: false
                transferLockManager?.releaseLocks()
                _isListeningFlow.value = false
                _receiveStatusFlow.value = if (_isReceiveArmedFlow.value) "Paused while sending" else "Receive listener stopped"
                stopped
            }

    open suspend fun disarmReceiveMode(): Boolean =
            receiveModeMutex.withLock {
                val wasListening = _isListeningFlow.value
                _isReceiveArmedFlow.value = false
                _isReceiveYieldedForTxFlow.value = false
                val stopped = rustCoreDataSource?.stopReceiveMode() ?: false
                if (wasListening) {
                    transferLockManager?.releaseLocks()
                }
                _isListeningFlow.value = false
                _receiveStatusFlow.value = "Idle"
                stopped
            }

    open suspend fun pauseTransfer(transferId: String): Resource<Unit> {
        val ds = rustCoreDataSource ?: return Resource.Error("RustCoreDataSource unavailable")
        val result = ds.pauseTransfer(transferId)
        return result.fold(
                onSuccess = { Resource.Success(Unit) },
                onFailure = { Resource.Error(it.message ?: "Failed to pause transfer", it) }
        )
    }

    open suspend fun resumeTransfer(transferId: String): Resource<String> =
            resumeTransfer(transferId, _transportPrefFlow.value)

    open suspend fun resumeTransfer(
            transferId: String,
            transportPref: FfiTransportPreference
    ): Resource<String> {
        receiveModeMutex.withLock {
            if (_isListeningFlow.value || _isReceiveArmedFlow.value) {
                val wasListening = _isListeningFlow.value
                rustCoreDataSource?.stopReceiveMode()
                if (wasListening) {
                    transferLockManager?.releaseLocks()
                }
                _isListeningFlow.value = false
                if (_isReceiveArmedFlow.value) {
                    _isReceiveYieldedForTxFlow.value = true
                }
            }
        }
        val ds = rustCoreDataSource ?: return Resource.Error("RustCoreDataSource unavailable")
        val result = ds.resumeTransfer(transferId, transportPref)
        return result.fold(
                onSuccess = { resumedId ->
                    val summary = ds.getTransfers().firstOrNull { it.transferId == resumedId }
                    if (summary != null) {
                        val size = summary.fileSize.toLong()
                        val saveDir = settingsLocalDataSource?.getReceiveDestDir() ?: "/sdcard/Download"
                        val resolvedPath = File(saveDir, summary.fileName).absolutePath
                        val resumedPeer = summary.peerName?.trim()?.takeIf { it.isNotEmpty() }
                        if (resumedPeer != null) {
                            setActivePeerName(resumedPeer)
                        }
                        val session = TransferSession(
                            transferId = resumedId,
                            fileName = summary.fileName,
                            fileSize = size,
                            formattedSize = UriUtils.formatFileSize(size),
                            filePath = resolvedPath,
                            isOutgoing = summary.role == FfiTransferRole.SENDER,
                            peerName = resumedPeer
                        )
                        _activeSessionFlow.value = session
                        if (context != null) {
                            TransferService.start(context, resumedId)
                        }
                    }
                    Resource.Success(resumedId)
                },
                onFailure = { Resource.Error(it.message ?: "Failed to resume transfer", it) }
        )
    }

    open suspend fun getResumableTransfers(): List<uniffi.turbotransfer_core.FfiTransferSummary> {
        return rustCoreDataSource?.getTransfers()
            ?.filter { it.status == FfiTransferStatus.PAUSED }
            ?: emptyList()
    }

    open suspend fun discardPausedTransfer(transferId: String) {
        rustCoreDataSource?.cancelTransfer(transferId)
        val appFilesDir = context?.filesDir ?: return
        try {
            File(appFilesDir, "$transferId.meta.json").delete()
        } catch (_: Exception) {}
    }

    open suspend fun getBottleneckReport(transferId: String): uniffi.turbotransfer_core.FfiBottleneckReport? {
        return rustCoreDataSource?.getTransferBottleneckReport(transferId)
    }

    open suspend fun cancelTransfer(transferId: String): Resource<Unit> {
        val ds = rustCoreDataSource ?: return Resource.Error("RustCoreDataSource unavailable")
        val result = ds.cancelTransfer(transferId)
        _activeSessionFlow.value = null
        return result.fold(
                onSuccess = { Resource.Success(Unit) },
                onFailure = { Resource.Error(it.message ?: "Failed to cancel transfer", it) }
        )
    }

    /**
     * The core keeps a persistent record of every receive, but Android's Activity is a local
     * list that was previously written only by the UI progress observer. Mirror completed
     * incoming transfers so a receive that finishes between polls still shows in Activity.
     * Recorded IDs are remembered persistently so deleting a history row does not resurrect it.
     */
    open suspend fun syncCompletedIncomingTransfers() {
        val ds = rustCoreDataSource ?: return
        val history = historyRepository ?: return
        val saveDir = settingsLocalDataSource?.getReceiveDestDir() ?: "/sdcard/Download"
        val knownIds = history.historyFlow.value.map { it.id }.toSet()

        ds.getTransfers()
            .asSequence()
            .filter { it.role == FfiTransferRole.RECEIVER && it.status == FfiTransferStatus.COMPLETED }
            .filter { it.fileName != BENCHMARK_FILE_NAME }
            .filter { !history.isIncomingSeen(it.transferId) }
            .filter { it.transferId !in knownIds }
            .forEach { t ->
                val finalPath = File(saveDir, t.fileName).absolutePath
                val item = HistoryItem(
                    id = t.transferId,
                    fileName = t.fileName,
                    fileSize = t.fileSize.toLong(),
                    formattedSize = UriUtils.formatFileSize(t.fileSize.toLong()),
                    filePath = finalPath,
                    isOutgoing = false,
                    timestamp = System.currentTimeMillis(),
                    formattedDate = "Just now",
                    durationMs = 0L,
                    avgSpeedMBps = 0.0,
                    peakSpeedMBps = 0.0,
                    usbSpeedMBps = 0.0,
                    wifiSpeedMBps = 0.0,
                    peakUsbSpeedMBps = 0.0,
                    peakWifiSpeedMBps = 0.0,
                    peerName = t.peerName?.trim()?.takeIf { it.isNotEmpty() } ?: _activePeerNameFlow.value,
                    status = "Completed"
                )
                // addTransferRecord also marks the ID as seen, so later deletes stick.
                history.addTransferRecord(item)
                if (context != null) {
                    try {
                        MediaScannerConnection.scanFile(context, arrayOf(finalPath), null, null)
                    } catch (_: Exception) {}
                }
            }
    }

    open suspend fun pollPendingIncomingTransfer(saveDir: String): TransferSession? {
        val ds = rustCoreDataSource ?: return null
        val transfers = ds.getActiveTransfers()
        val activeTransfer =
                transfers.firstOrNull {
                    it.status == FfiTransferStatus.IN_PROGRESS &&
                            it.role == FfiTransferRole.RECEIVER
                }
                        ?: transfers.firstOrNull { it.status == FfiTransferStatus.IN_PROGRESS }

        return if (activeTransfer != null) {
            val incomingPeer = activeTransfer.peerName?.trim()?.takeIf { it.isNotEmpty() }
            val current = _activeSessionFlow.value
            if (current == null || current.transferId != activeTransfer.transferId) {
                val resolvedPath = File(saveDir, activeTransfer.fileName).absolutePath
                val isOut = (activeTransfer.role == FfiTransferRole.SENDER)
                if (incomingPeer != null) {
                    setActivePeerName(incomingPeer)
                } else if (!isOut) {
                    setActivePeerName("Nearby PC")
                }
                val session =
                        TransferSession(
                                transferId = activeTransfer.transferId,
                                fileName = activeTransfer.fileName,
                                fileSize = activeTransfer.fileSize.toLong(),
                                formattedSize =
                                        UriUtils.formatFileSize(activeTransfer.fileSize.toLong()),
                                filePath = resolvedPath,
                                isOutgoing = isOut,
                                startTimeMs = System.currentTimeMillis(),
                                peerName = incomingPeer
                        )
                _activeSessionFlow.value = session
                if (context != null) {
                    TransferService.start(context, activeTransfer.transferId)
                }
                session
            } else if (current.peerName == null && incomingPeer != null) {
                val updated = current.copy(peerName = incomingPeer)
                _activeSessionFlow.value = updated
                updated
            } else {
                current
            }
        } else {
            null
        }
    }
}
