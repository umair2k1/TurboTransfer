package com.turbotransfer.presentation.transfer

import com.turbotransfer.domain.model.HistoryItem
import com.turbotransfer.domain.model.SelectedFileInfo
import com.turbotransfer.domain.model.TransferProgressInfo
import com.turbotransfer.domain.model.TransferSession
import uniffi.turbotransfer_core.FfiBottleneckReport

data class TransferUiState(
    val activeSession: TransferSession? = null,
    val progress: TransferProgressInfo? = null,
    val lastCompletedItem: HistoryItem? = null,
    val lastBottleneckReport: FfiBottleneckReport? = null,
    val peerName: String = "Nearby PC",
    val transferQueue: List<SelectedFileInfo> = emptyList(),
    val currentQueueIndex: Int = 0,
    val peakTotalSpeed: Double = 0.0,
    val peakUsbSpeed: Double = 0.0,
    val peakWifiSpeed: Double = 0.0,
    val userMessage: String? = null
)
