package com.turbotransfer.presentation.history

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.turbotransfer.core.common.Resource
import com.turbotransfer.data.repository.HistoryRepositoryImpl
import com.turbotransfer.data.repository.TransferRepositoryImpl
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.*
import kotlinx.coroutines.launch
import javax.inject.Inject

@HiltViewModel
class HistoryViewModel @Inject constructor(
    private val historyRepository: HistoryRepositoryImpl,
    private val transferRepository: TransferRepositoryImpl
) : ViewModel() {

    private val _uiState = MutableStateFlow(HistoryUiState())
    val uiState: StateFlow<HistoryUiState> = _uiState.asStateFlow()

    init {
        viewModelScope.launch {
            historyRepository.historyFlow.collect { list ->
                _uiState.update { it.copy(historyList = list) }
            }
        }
        refreshPausedTransfers()
    }

    fun refreshPausedTransfers() {
        viewModelScope.launch {
            val paused = transferRepository.getResumableTransfers()
            _uiState.update { it.copy(pausedTransfers = paused) }
        }
    }

    fun resumePausedTransfer(transferId: String, onNavigateToHub: () -> Unit) {
        viewModelScope.launch {
            when (val res = transferRepository.resumeTransfer(transferId)) {
                is Resource.Success -> {
                    refreshPausedTransfers()
                    onNavigateToHub()
                }
                is Resource.Error -> {
                    _uiState.update { it.copy(userMessage = res.message ?: "Unable to resume transfer") }
                }
                is Resource.Loading -> {}
            }
        }
    }

    fun discardPausedTransfer(transferId: String) {
        viewModelScope.launch {
            transferRepository.discardPausedTransfer(transferId)
            refreshPausedTransfers()
        }
    }

    fun loadBottleneckReport(transferId: String) {
        viewModelScope.launch {
            _uiState.update { it.copy(isLoadingReport = true, selectedReport = null) }
            val report = transferRepository.getBottleneckReport(transferId)
            _uiState.update { it.copy(isLoadingReport = false, selectedReport = report) }
        }
    }

    fun clearSelectedReport() {
        _uiState.update { it.copy(selectedReport = null, isLoadingReport = false) }
    }

    fun setShowClearDialog(show: Boolean) {
        _uiState.update { it.copy(showClearDialog = show) }
    }

    fun deleteRecord(id: String) {
        historyRepository.deleteRecord(id)
    }

    fun clearHistory() {
        historyRepository.clearHistory()
        _uiState.update { it.copy(showClearDialog = false) }
    }

    fun clearUserMessage() {
        _uiState.update { it.copy(userMessage = null) }
    }
}
