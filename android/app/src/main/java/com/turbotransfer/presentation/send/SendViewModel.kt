package com.turbotransfer.presentation.send

import android.content.Context
import android.net.Uri
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.turbotransfer.UriUtils
import com.turbotransfer.core.common.Resource
import com.turbotransfer.data.repository.DiscoveryRepositoryImpl
import com.turbotransfer.data.repository.HotspotRepositoryImpl
import com.turbotransfer.data.repository.TransferRepositoryImpl
import com.turbotransfer.domain.model.SelectedFileInfo
import com.turbotransfer.domain.model.TransferStatus
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.*
import kotlinx.coroutines.launch
import uniffi.turbotransfer_core.FfiTransportPreference
import uniffi.turbotransfer_core.getSavedCalibration

internal fun resolveEffectiveTarget(sendState: SendUiState): String {
    val discovered = sendState.discoveredReceiver?.address.orEmpty()
    return when {
        sendState.isCustomAddressManual && sendState.customAddress.isNotBlank() ->
                sendState.customAddress
        discovered.isNotBlank() -> discovered
        else -> sendState.customAddress.ifBlank { "127.0.0.1:9876" }
    }
}

@HiltViewModel
class SendViewModel
@Inject
constructor(
        private val discoveryRepository: DiscoveryRepositoryImpl,
        private val hotspotRepository: HotspotRepositoryImpl,
        private val transferRepository: TransferRepositoryImpl
) : ViewModel() {

    private val _uiState = MutableStateFlow(SendUiState())
    val uiState: StateFlow<SendUiState> = _uiState.asStateFlow()

    private var batchTransferJob: Job? = null
    private var calibrationJob: Job? = null
    private var lastCalibrationAddress: String? = null

    init {
        // Observe receiver discovery
        viewModelScope.launch {
            discoveryRepository.observeReceiverDiscovery().collect { receiver ->
                calibrationJob?.cancel()
                if (receiver != null) {
                    val isIncomingActive = transferRepository.activeSessionFlow.value?.isOutgoing == false
                    if (!isIncomingActive && !transferRepository.isListeningFlow.value) {
                        transferRepository.setActivePeerName(receiver.displayName)
                    }
                }
                _uiState.update { current ->
                    val updatedAddress =
                            if (receiver != null && !current.isCustomAddressManual) {
                                receiver.address
                            } else {
                                current.customAddress
                            }
                    current.copy(
                            discoveredReceiver = receiver,
                            customAddress = updatedAddress,
                            savedCalibration = if (receiver == null) null else current.savedCalibration
                    )
                }
                if (receiver != null) {
                    val primaryKey = receiver.address.split(",").firstOrNull()?.substringBefore("#")?.trim().orEmpty()
                    if (primaryKey != lastCalibrationAddress || _uiState.value.savedCalibration == null) {
                        lastCalibrationAddress = primaryKey
                        calibrationJob = viewModelScope.launch(Dispatchers.IO) {
                            val cal = try {
                                getSavedCalibration(primaryKey)
                                    ?: getSavedCalibration(receiver.address)
                                    ?: getSavedCalibration("")
                            } catch (_: Throwable) {
                                null
                            }
                            _uiState.update { current ->
                                if (current.discoveredReceiver?.address == receiver.address) {
                                    current.copy(savedCalibration = cal)
                                } else {
                                    current
                                }
                            }
                        }
                    }
                }
            }
        }

        // Observe transport preference
        viewModelScope.launch {
            transferRepository.transportPrefFlow.collect { pref ->
                _uiState.update { it.copy(transportPref = pref) }
            }
        }

        // Observe hotspot state
        viewModelScope.launch {
            hotspotRepository.hotspotStateFlow.collect { hotspotState ->
                _uiState.update { it.copy(hotspotState = hotspotState) }
            }
        }
    }

    fun addFilesToQueue(files: List<SelectedFileInfo>) {
        _uiState.update { current ->
            val updated = current.transferQueue.toMutableList()
            for (f in files) {
                if (updated.none { it.path == f.path }) {
                    updated.add(f)
                }
            }
            current.copy(transferQueue = updated)
        }
    }

    fun removeFileFromQueue(file: SelectedFileInfo) {
        _uiState.update { current ->
            val updated = current.transferQueue.toMutableList()
            updated.remove(file)
            current.copy(transferQueue = updated)
        }
    }

    fun processSelectedUris(context: Context, uris: List<Uri>) {
        if (uris.isEmpty()) return
        viewModelScope.launch(Dispatchers.IO) {
            _uiState.update { it.copy(isResolvingFiles = true) }
            try {
                val items = UriUtils.resolveSelectedUris(context, uris)
                if (items.isNotEmpty()) {
                    addFilesToQueue(items)
                } else {
                    _uiState.update {
                        it.copy(userMessage = "No files could be resolved. Check storage access.")
                    }
                }
            } catch (e: Exception) {
                _uiState.update { it.copy(userMessage = e.message ?: "Failed to resolve files") }
            } finally {
                _uiState.update { it.copy(isResolvingFiles = false) }
            }
        }
    }

    fun processSelectedFolder(context: Context, treeUri: Uri) {
        viewModelScope.launch(Dispatchers.IO) {
            _uiState.update { it.copy(isResolvingFiles = true) }
            try {
                val items = UriUtils.resolveDirectoryUri(context, treeUri)
                if (items.isNotEmpty()) {
                    addFilesToQueue(items)
                    _uiState.update {
                        it.copy(userMessage = "Added ${items.size} file(s) from folder")
                    }
                } else {
                    _uiState.update {
                        it.copy(userMessage = "No readable files in selected folder")
                    }
                }
            } catch (e: Exception) {
                _uiState.update { it.copy(userMessage = e.message ?: "Failed to resolve folder") }
            } finally {
                _uiState.update { it.copy(isResolvingFiles = false) }
            }
        }
    }

    fun clearQueue() {
        batchTransferJob?.cancel()
        _uiState.update {
            it.copy(transferQueue = emptyList(), isQueueRunning = false, currentQueueIndex = 0)
        }
    }

    fun setCustomAddress(address: String) {
        _uiState.update { it.copy(customAddress = address, isCustomAddressManual = true) }
    }

    fun toggleCustomAddressField() {
        _uiState.update { it.copy(showCustomAddressField = !it.showCustomAddressField) }
    }

    fun setShowQrDialog(show: Boolean) {
        _uiState.update { it.copy(showQrDialog = show) }
    }

    fun setShowConnectionSheet(show: Boolean) {
        _uiState.update { it.copy(showConnectionSheet = show) }
    }

    fun setHubReceiveFlippedToSend(flipped: Boolean) {
        _uiState.update { it.copy(hubReceiveFlippedToSend = flipped) }
    }

    fun setTransportPreference(pref: FfiTransportPreference) {
        transferRepository.setTransportPreference(pref)
    }

    fun toggleHotspot() {
        val active = _uiState.value.hotspotState.isActive
        if (!active) {
            hotspotRepository.startHotspot(9876) { res ->
                when (res) {
                    is Resource.Success -> _uiState.update { it.copy(userMessage = res.data) }
                    is Resource.Error -> _uiState.update { it.copy(userMessage = res.message) }
                    is Resource.Loading -> {}
                }
            }
        } else {
            hotspotRepository.stopHotspot()
        }
    }

    fun startBatchTransfer(targetAddress: String, onTransferStarted: () -> Unit) {
        val queue = _uiState.value.transferQueue
        if (queue.isEmpty()) {
            _uiState.update { it.copy(userMessage = "Please select at least one file to send") }
            return
        }
        if (_uiState.value.isQueueRunning || batchTransferJob?.isActive == true) {
            return
        }

        val fullBatch = queue.toList()
        transferRepository.setBatchQueue(fullBatch)
        _uiState.update { it.copy(isQueueRunning = true, currentQueueIndex = 0) }
        onTransferStarted()

        batchTransferJob =
                viewModelScope.launch {
                    try {
                        while (_uiState.value.transferQueue.isNotEmpty()) {
                            val item = _uiState.value.transferQueue.first()
                            val currentIndex =
                                    fullBatch.indexOfFirst { it.path == item.path }.coerceAtLeast(0)
                            _uiState.update { it.copy(currentQueueIndex = currentIndex) }
                            transferRepository.updateCurrentQueueIndex(currentIndex)
                            val res =
                                    transferRepository.startTransfer(
                                            item.path,
                                            targetAddress,
                                            item.displayName
                                    )
                            when (res) {
                                is Resource.Success -> {
                                    val transferId = res.data
                                    // Await terminal status for this specific item before proceeding to
                                    // the next
                                    val terminalProgress =
                                            transferRepository.observeTransferProgress(transferId)
                                                    .firstOrNull { progress ->
                                                        progress != null &&
                                                                (progress.status ==
                                                                        TransferStatus.COMPLETED ||
                                                                        progress.status ==
                                                                                TransferStatus.FAILED ||
                                                                        progress.status ==
                                                                                TransferStatus
                                                                                        .CANCELLED)
                                                    }

                                    if (terminalProgress == null ||
                                                    terminalProgress.status != TransferStatus.COMPLETED
                                    ) {
                                        _uiState.update {
                                            it.copy(
                                                    isQueueRunning = false,
                                                    userMessage =
                                                            "Transfer stopped or failed for ${item.displayName}"
                                            )
                                        }
                                        return@launch
                                    }

                                    removeFileFromQueue(item)
                                    // If stopped or cancelled, exit loop
                                    if (!_uiState.value.isQueueRunning) {
                                        return@launch
                                    }
                                }
                                is Resource.Error -> {
                                    _uiState.update {
                                        it.copy(
                                                userMessage =
                                                        "Error sending ${item.displayName}: ${res.message}",
                                                isQueueRunning = false
                                        )
                                    }
                                    return@launch
                                }
                                is Resource.Loading -> {}
                            }
                        }
                    } finally {
                        _uiState.update { it.copy(isQueueRunning = false, currentQueueIndex = 0) }
                        transferRepository.resumeArmedReceiveIfNeeded(
                                transferRepository.receiveDestDirFlow.value
                        )
                    }
                }
    }

    fun clearUserMessage() {
        _uiState.update { it.copy(userMessage = null) }
    }
}
