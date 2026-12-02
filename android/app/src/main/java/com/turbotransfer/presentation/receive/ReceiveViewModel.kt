package com.turbotransfer.presentation.receive

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.turbotransfer.core.common.Resource
import com.turbotransfer.data.repository.DiscoveryRepositoryImpl
import com.turbotransfer.data.repository.HotspotRepositoryImpl
import com.turbotransfer.data.repository.SettingsRepositoryImpl
import com.turbotransfer.data.repository.TransferRepositoryImpl
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.*
import kotlinx.coroutines.launch

@HiltViewModel
class ReceiveViewModel
@Inject
constructor(
        private val transferRepository: TransferRepositoryImpl,
        private val hotspotRepository: HotspotRepositoryImpl,
        private val discoveryRepository: DiscoveryRepositoryImpl,
        private val settingsRepository: SettingsRepositoryImpl
) : ViewModel() {

    private val _uiState = MutableStateFlow(ReceiveUiState())
    val uiState: StateFlow<ReceiveUiState> = _uiState.asStateFlow()

    init {
        _uiState.update { it.copy(destDir = settingsRepository.getReceiveDestDir()) }

        viewModelScope.launch {
            transferRepository.isListeningFlow.collect { isListening ->
                _uiState.update { it.copy(isListening = isListening) }
            }
        }
        viewModelScope.launch {
            transferRepository.isReceiveArmedFlow.collect { armed ->
                _uiState.update { it.copy(isReceiveArmed = armed) }
            }
        }
        viewModelScope.launch {
            transferRepository.isReceiveYieldedForTxFlow.collect { yielded ->
                _uiState.update { it.copy(isReceiveYielded = yielded) }
            }
        }
        viewModelScope.launch {
            transferRepository.receiveStatusFlow.collect { status ->
                _uiState.update { it.copy(statusText = status) }
            }
        }
        // Observe hotspot state
        viewModelScope.launch {
            hotspotRepository.hotspotStateFlow.collect { hotspotState ->
                _uiState.update { it.copy(hotspotState = hotspotState) }
            }
        }

        // Observe active incoming transfer
        viewModelScope.launch {
            transferRepository.activeSessionFlow.collect { session ->
                _uiState.update {
                    it.copy(
                            activeIncomingSession =
                                    if (session?.isOutgoing == false) session else null
                    )
                }
            }
        }

        // Cold-launch rule: Receive & 5 GHz SoftAP remain OFF until explicitly armed.
        // Network & USB probe loop only refreshes link readiness.
        viewModelScope.launch {
            while (true) {
                val (usb, ips) = discoveryRepository.getNetworkInterfacesAndUsb()
                _uiState.update { current ->
                    if (current.usbAvailable == usb && current.detectedIps == ips) {
                        current
                    } else {
                        current.copy(usbAvailable = usb, detectedIps = ips)
                    }
                }
                val probeIntervalMs =
                        if (_uiState.value.isReceiveArmed || _uiState.value.isListening) {
                            1500L
                        } else {
                            5000L
                        }
                delay(probeIntervalMs)
            }
        }
    }

    fun setDestinationDir(path: String) {
        settingsRepository.setReceiveDestDir(path)
        _uiState.update { it.copy(destDir = path) }
    }

    fun setShowQrDialog(show: Boolean) {
        _uiState.update { it.copy(showQrDialog = show) }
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

    fun startReceiveMode(address: String = "0.0.0.0:9876") {
        viewModelScope.launch {
            if (_uiState.value.isListening) return@launch
            val dest = _uiState.value.destDir
            _uiState.update { it.copy(hotspotWarning = null) }
            val res = transferRepository.enterReceiveMode(dest, address)
            when (res) {
                is Resource.Success -> {
                    _uiState.update { it.copy(isListening = true, isReceiveArmed = true, statusText = res.data) }
                    if (!_uiState.value.hotspotState.isActive) {
                        hotspotRepository.startHotspot(9876) { hsRes ->
                            if (hsRes is Resource.Error) {
                                _uiState.update {
                                    it.copy(hotspotWarning = "Listening via USB & LAN · Hotspot unavailable")
                                }
                            }
                        }
                    }
                }
                is Resource.Error -> {
                    _uiState.update {
                        it.copy(
                                isListening = false,
                                isReceiveArmed = false,
                                statusText = "Error: ${res.message}",
                                userMessage = res.message
                        )
                    }
                }
                is Resource.Loading -> {}
            }
        }
    }

    fun stopReceiveMode() {
        viewModelScope.launch {
            transferRepository.disarmReceiveMode()
            hotspotRepository.stopHotspot()
            _uiState.update {
                it.copy(
                        isListening = false,
                        isReceiveArmed = false,
                        isReceiveYielded = false,
                        hotspotWarning = null,
                        statusText = "Idle"
                )
            }
        }
    }

    fun toggleReceiveMode(address: String = "0.0.0.0:9876") {
        if (_uiState.value.isListening) {
            stopReceiveMode()
        } else {
            startReceiveMode(address)
        }
    }

    fun clearUserMessage() {
        _uiState.update { it.copy(userMessage = null) }
    }
}
