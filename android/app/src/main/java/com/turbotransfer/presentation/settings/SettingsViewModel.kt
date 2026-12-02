package com.turbotransfer.presentation.settings

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.turbotransfer.data.repository.DiscoveryRepositoryImpl
import com.turbotransfer.data.repository.SettingsRepositoryImpl
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.*
import kotlinx.coroutines.launch
import uniffi.turbotransfer_core.*

@HiltViewModel
class SettingsViewModel
@Inject
constructor(
        private val settingsRepository: SettingsRepositoryImpl,
        private val discoveryRepository: DiscoveryRepositoryImpl
) : ViewModel() {

    private val _uiState = MutableStateFlow(SettingsUiState())
    val uiState: StateFlow<SettingsUiState> = _uiState.asStateFlow()

    init {
        _uiState.update {
            it.copy(
                    deviceName = settingsRepository.getDeviceName(),
                    prefer5Ghz = settingsRepository.is5GhzPreferred(),
                    autoWakeLock = settingsRepository.isAutoWakeLockEnabled(),
                    themeMode = settingsRepository.getThemeMode(),
                    autoStopReceiveMinutes = settingsRepository.getAutoStopReceiveMinutes(),
                    isManageStorageDontAskAgain = settingsRepository.isManageStorageDontAskAgain()
            )
        }
        loadSavedCalibration("")

        viewModelScope.launch {
            discoveryRepository.observeReceiverDiscovery().collect { receiver ->
                if (receiver != null) {
                    _uiState.update { current ->
                        val nextTarget = if (current.targetAddress.isBlank() ||
                                        current.targetAddress == "127.0.0.1:9876" ||
                                        !current.targetAddress.contains(",")
                        ) {
                            if (receiver.address != "127.0.0.1:9876" &&
                                            !receiver.address.contains("127.0.0.1")
                            ) {
                                "127.0.0.1:9876, ${receiver.address}"
                            } else {
                                receiver.address
                            }
                        } else {
                            current.targetAddress
                        }
                        current.copy(
                                targetAddress = nextTarget,
                                peerName = receiver.displayName
                        )
                    }
                }
            }
        }
    }

    fun setDeviceName(name: String) {
        settingsRepository.setDeviceName(name)
        _uiState.update { it.copy(deviceName = name) }
    }

    fun setPrefer5Ghz(enabled: Boolean) {
        settingsRepository.set5GhzPreferred(enabled)
        _uiState.update { it.copy(prefer5Ghz = enabled) }
    }

    fun setAutoWakeLock(enabled: Boolean) {
        settingsRepository.setAutoWakeLockEnabled(enabled)
        _uiState.update { it.copy(autoWakeLock = enabled) }
    }

    fun setThemeMode(mode: String) {
        settingsRepository.setThemeMode(mode)
        _uiState.update { it.copy(themeMode = mode) }
    }

    fun setAutoStopReceiveMinutes(minutes: Int) {
        settingsRepository.setAutoStopReceiveMinutes(minutes)
        _uiState.update { it.copy(autoStopReceiveMinutes = minutes) }
    }

    fun refreshStoragePermission(hasAccess: Boolean) {
        _uiState.update {
            it.copy(
                    isAllFilesAccessGranted = hasAccess,
                    isManageStorageDontAskAgain = settingsRepository.isManageStorageDontAskAgain()
            )
        }
    }

    fun setManageStorageDontAskAgain(dontAsk: Boolean) {
        settingsRepository.setManageStorageDontAskAgain(dontAsk)
        _uiState.update { it.copy(isManageStorageDontAskAgain = dontAsk) }
    }

    fun setTargetAddress(address: String) {
        _uiState.update { it.copy(targetAddress = address) }
        loadSavedCalibration(address)
    }

    fun runBenchmark(targetAddress: String? = null) {
        val addr = targetAddress ?: _uiState.value.targetAddress
        viewModelScope.launch(Dispatchers.IO) {
            _uiState.update { it.copy(isBenchmarking = true) }
            try {
                val res =
                        runBenchmark(
                                targetDeviceId = null,
                                address = addr.takeIf { it.isNotBlank() },
                                transportPref = FfiTransportPreference.COMBINED,
                                sizeMb = 250u
                        )
                _uiState.update {
                    it.copy(
                            isBenchmarking = false,
                            benchmarkResult = res,
                            userMessage =
                                    "Benchmark complete: ${String.format("%.1f", res.avgSpeedMbps)} MB/s"
                    )
                }
            } catch (e: Exception) {
                _uiState.update {
                    it.copy(isBenchmarking = false, userMessage = "Benchmark error: ${e.message}")
                }
            }
        }
    }

    fun runCalibration(targetAddress: String? = null) {
        val addr = targetAddress ?: _uiState.value.targetAddress
        viewModelScope.launch(Dispatchers.IO) {
            _uiState.update { it.copy(isCalibrating = true, calibrationProgress = null) }
            try {
                val callback =
                        object : FfiCalibrationProgressCallback {
                            override fun onProgress(update: FfiCalibrationProgressUpdate) {
                                _uiState.update { it.copy(calibrationProgress = update) }
                            }
                        }
                val res =
                        runCalibration(
                                targetDeviceId = null,
                                address = addr.takeIf { it.isNotBlank() },
                                callback = callback
                        )
                val saved = getSavedCalibration(addr.takeIf { it.isNotBlank() } ?: "")
                _uiState.update {
                    it.copy(
                            isCalibrating = false,
                            calibrationResult = res,
                            savedCalibration = saved,
                            userMessage =
                                    "Calibration complete! Optimal speed: ${String.format("%.1f", res.bestSpeedMbps)} MB/s"
                    )
                }
            } catch (e: Exception) {
                _uiState.update {
                    it.copy(isCalibrating = false, userMessage = "Calibration error: ${e.message}")
                }
            }
        }
    }

    fun cancelCalibration() {
        val addr = _uiState.value.targetAddress.takeIf { it.isNotBlank() } ?: ""
        cancelCalibration(addr)
        _uiState.update { it.copy(isCalibrating = false, userMessage = "Calibration cancelled") }
    }

    fun loadSavedCalibration(targetKey: String) {
        val lookupKey = targetKey.takeIf { it.isNotBlank() } ?: ""
        viewModelScope.launch(Dispatchers.IO) {
            try {
                val saved = getSavedCalibration(lookupKey)
                _uiState.update { it.copy(savedCalibration = saved) }
            } catch (_: Throwable) {
                // Ignore missing calibration
            }
        }
    }

    fun clearSavedCalibration(targetKey: String? = null) {
        val key = (targetKey ?: _uiState.value.targetAddress).takeIf { it.isNotBlank() } ?: ""
        viewModelScope.launch(Dispatchers.IO) {
            try {
                clearSavedCalibration(key)
            } catch (_: Throwable) {
                // Ignore in unit tests without native library loaded
            }
            _uiState.update {
                it.copy(savedCalibration = null, userMessage = "Saved calibration cleared")
            }
        }
    }

    fun clearUserMessage() {
        _uiState.update { it.copy(userMessage = null) }
    }
}
