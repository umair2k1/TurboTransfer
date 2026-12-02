package com.turbotransfer.presentation.history

import com.turbotransfer.domain.model.HistoryItem
import uniffi.turbotransfer_core.FfiBottleneckReport
import uniffi.turbotransfer_core.FfiTransferSummary

data class HistoryUiState(
    val historyList: List<HistoryItem> = emptyList(),
    val pausedTransfers: List<FfiTransferSummary> = emptyList(),
    val selectedReport: FfiBottleneckReport? = null,
    val isLoadingReport: Boolean = false,
    val showClearDialog: Boolean = false,
    val userMessage: String? = null
)
