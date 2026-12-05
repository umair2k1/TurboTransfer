package com.turbotransfer.presentation.send

import com.turbotransfer.domain.model.DiscoveredReceiverInfo
import com.turbotransfer.domain.model.HotspotStateInfo
import com.turbotransfer.domain.model.SelectedFileInfo
import uniffi.turbotransfer_core.FfiSavedCalibrationConfig
import uniffi.turbotransfer_core.FfiTransportPreference

data class SendUiState(
        val transferQueue: List<SelectedFileInfo> = emptyList(),
        val currentQueueIndex: Int = 0,
        val isQueueRunning: Boolean = false,
        val discoveredReceiver: DiscoveredReceiverInfo? = null,
        val customAddress: String = "127.0.0.1:9876",
        val isCustomAddressManual: Boolean = false,
        val showCustomAddressField: Boolean = false,
        val showQrDialog: Boolean = false,
        val showConnectionSheet: Boolean = false,
        val hubReceiveFlippedToSend: Boolean = false,
        val transportPref: FfiTransportPreference = FfiTransportPreference.AUTOMATIC,
        val savedCalibration: FfiSavedCalibrationConfig? = null,
        val hotspotState: HotspotStateInfo = HotspotStateInfo(),
        val userMessage: String? = null,
        val isResolvingFiles: Boolean = false
)
