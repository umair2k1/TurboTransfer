package com.turbotransfer.presentation.main

import android.util.Log
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.turbotransfer.core.common.Resource
import com.turbotransfer.data.repository.HotspotRepositoryImpl
import com.turbotransfer.data.repository.SettingsRepositoryImpl
import com.turbotransfer.data.repository.TransferRepositoryImpl
import com.turbotransfer.domain.model.HotspotStateInfo
import com.turbotransfer.domain.model.TransferProgressInfo
import com.turbotransfer.domain.model.TransferSession
import com.turbotransfer.domain.model.TransferStatus
import com.turbotransfer.domain.model.toPlaceholderProgress
import com.turbotransfer.presentation.components.StoragePermissionUtils
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.*
import kotlinx.coroutines.launch
import uniffi.turbotransfer_core.*

@HiltViewModel
class MainViewModel
@Inject
constructor(
        private val transferRepository: TransferRepositoryImpl,
        private val hotspotRepository: HotspotRepositoryImpl,
        private val settingsRepository: SettingsRepositoryImpl
) : ViewModel() {

    private val _selectedTab = MutableStateFlow(0)
    val selectedTab: StateFlow<Int> = _selectedTab.asStateFlow()

    val themeMode: StateFlow<String> = settingsRepository.themeModeFlow
    val activeSession: StateFlow<TransferSession?> = transferRepository.activeSessionFlow
    val isListening: StateFlow<Boolean> = transferRepository.isListeningFlow
    val isReceiveArmed: StateFlow<Boolean> = transferRepository.isReceiveArmedFlow
    val isReceiveYieldedForTx: StateFlow<Boolean> = transferRepository.isReceiveYieldedForTxFlow
    val activePeerName: StateFlow<String> = transferRepository.activePeerNameFlow
    val hotspotState: StateFlow<HotspotStateInfo> = hotspotRepository.hotspotStateFlow

    private val _currentProgress = MutableStateFlow<TransferProgressInfo?>(null)
    val currentProgress: StateFlow<TransferProgressInfo?> = _currentProgress.asStateFlow()

    private val _showStoragePermissionDialog = MutableStateFlow(false)
    val showStoragePermissionDialog: StateFlow<Boolean> = _showStoragePermissionDialog.asStateFlow()

    private var armedSinceMs = 0L
    private var lastActivityMs = System.currentTimeMillis()

    init {
        // Observe progress of active transfer
        viewModelScope.launch {
            activeSession.collectLatest { session ->
                if (session != null) {
                    lastActivityMs = System.currentTimeMillis()
                    // Show the active transfer canvas immediately, even before core progress.
                    _currentProgress.value = session.toPlaceholderProgress()
                    transferRepository.observeTransferProgress(session.transferId).collect {
                            progress ->
                        if (progress == null) return@collect
                        _currentProgress.value = progress
                        lastActivityMs = System.currentTimeMillis()
                        if ((progress.status == TransferStatus.COMPLETED ||
                                        progress.status == TransferStatus.FAILED ||
                                        progress.status == TransferStatus.CANCELLED) &&
                            transferRepository.isReceiveArmedFlow.value &&
                            transferRepository.batchQueueFlow.value.isEmpty()
                        ) {
                            transferRepository.resumeArmedReceiveIfNeeded(
                                    settingsRepository.getReceiveDestDir()
                            )
                        }
                    }
                } else {
                    _currentProgress.value = null
                }
            }
        }

        // Background detector for incoming external transfers
        viewModelScope.launch {
            while (true) {
                try {
                    val currentStatus = _currentProgress.value?.status
                    val isIdleOrDone =
                            activeSession.value == null ||
                                    currentStatus == TransferStatus.COMPLETED ||
                                    currentStatus == TransferStatus.FAILED ||
                                    currentStatus == TransferStatus.CANCELLED

                    if (isIdleOrDone) {
                        val prevSessionId = activeSession.value?.transferId
                        val saveDir = settingsRepository.getReceiveDestDir()
                        // Record receives that completed before a poll could observe them.
                        transferRepository.syncCompletedIncomingTransfers()
                        val incoming = transferRepository.pollPendingIncomingTransfer(saveDir)
                        if (incoming != null && incoming.transferId != prevSessionId) {
                            lastActivityMs = System.currentTimeMillis()
                            _selectedTab.value = 0 // Auto-switch to unified Hub
                        }
                    }
                } catch (e: Exception) {
                    Log.e("TurboTransfer", "Incoming transfer detector error", e)
                }
                val pollIntervalMs =
                        if (isListening.value || isReceiveArmed.value) 400L else 1500L
                delay(pollIntervalMs)
            }
        }

        // Track idle timer for Auto-stop receive (Off | 15m | 30m)
        viewModelScope.launch {
            isReceiveArmed.collect { armed ->
                if (armed) {
                    armedSinceMs = System.currentTimeMillis()
                    lastActivityMs = armedSinceMs
                }
            }
        }

        viewModelScope.launch {
            while (true) {
                delay(5000)
                val timeoutMin = settingsRepository.autoStopReceiveMinutesFlow.value
                val armed = isReceiveArmed.value
                val status = _currentProgress.value?.status
                val busy = status == TransferStatus.IN_PROGRESS || status == TransferStatus.PAUSED
                if (timeoutMin > 0 && armed && !busy) {
                    val idleMs = System.currentTimeMillis() - maxOf(armedSinceMs, lastActivityMs)
                    if (idleMs >= timeoutMin * 60_000L) {
                        transferRepository.disarmReceiveMode()
                        hotspotRepository.stopHotspot()
                    }
                }
            }
        }
    }

    fun selectTab(index: Int) {
        // Leaving Hub intentionally keeps Receive & 5 GHz SoftAP armed across all tabs.
        _selectedTab.value = index
    }

    fun checkStoragePermission() {
        if (!StoragePermissionUtils.hasAllFilesAccess()) {
            if (!settingsRepository.isManageStorageDontAskAgain()) {
                _showStoragePermissionDialog.value = true
            }
        } else {
            _showStoragePermissionDialog.value = false
        }
    }

    fun dismissStoragePermissionDialog(dontAskAgain: Boolean) {
        if (dontAskAgain) {
            settingsRepository.setManageStorageDontAskAgain(true)
        }
        _showStoragePermissionDialog.value = false
    }

    fun isManageStorageDontAskAgain(): Boolean {
        return settingsRepository.isManageStorageDontAskAgain()
    }

    fun handleStartTransferBroadcast(filePath: String, address: String) {
        viewModelScope.launch {
            transferRepository.startTransfer(filePath, address, null)
            _selectedTab.value = 0
        }
    }

    fun handleStartHotspotBroadcast() {
        viewModelScope.launch {
            transferRepository.disarmReceiveMode()
            hotspotRepository.startHotspot(9876) {}
            _selectedTab.value = 0
        }
    }

    fun handleStopHotspotBroadcast() {
        hotspotRepository.stopHotspot()
    }

    fun handleEnterReceiveBroadcast(destDir: String?) {
        viewModelScope.launch {
            val dir = destDir ?: settingsRepository.getReceiveDestDir()
            val res = transferRepository.enterReceiveMode(dir, null)
            if (res is Resource.Success) {
                hotspotRepository.startHotspot(9876) {}
            }
            _selectedTab.value = 0
        }
    }

    fun handleStopReceiveBroadcast() {
        viewModelScope.launch {
            transferRepository.disarmReceiveMode()
            hotspotRepository.stopHotspot()
        }
    }

    fun handleRunBenchmarkBroadcast(address: String, sizeMb: UInt) {
        viewModelScope.launch(Dispatchers.IO) {
            _selectedTab.value = 2
            try {
                runBenchmark(
                        targetDeviceId = null,
                        address = address,
                        transportPref = FfiTransportPreference.COMBINED,
                        sizeMb = sizeMb
                )
            } catch (e: Exception) {
                Log.e("TurboTransfer", "Benchmark error: ${e.message}", e)
            }
        }
    }
}
