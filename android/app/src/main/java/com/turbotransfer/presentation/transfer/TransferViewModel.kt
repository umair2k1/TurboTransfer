package com.turbotransfer.presentation.transfer

import android.content.Context
import android.media.MediaScannerConnection
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.turbotransfer.UriUtils
import com.turbotransfer.core.common.Resource
import com.turbotransfer.domain.model.BottleneckFormatter
import com.turbotransfer.domain.model.HistoryItem
import com.turbotransfer.domain.model.TransferProgressInfo
import com.turbotransfer.domain.model.TransferStatus
import com.turbotransfer.domain.model.toPlaceholderProgress
import com.turbotransfer.data.repository.HistoryRepositoryImpl
import com.turbotransfer.data.repository.SettingsRepositoryImpl
import com.turbotransfer.data.repository.TransferRepositoryImpl
import dagger.hilt.android.lifecycle.HiltViewModel
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.flow.*
import kotlinx.coroutines.launch
import java.io.File
import javax.inject.Inject

@HiltViewModel
class TransferViewModel @Inject constructor(
    @ApplicationContext private val context: Context,
    private val transferRepository: TransferRepositoryImpl,
    private val historyRepository: HistoryRepositoryImpl,
    private val settingsRepository: SettingsRepositoryImpl
) : ViewModel() {

    private val _uiState = MutableStateFlow(TransferUiState())
    val uiState: StateFlow<TransferUiState> = _uiState.asStateFlow()

    private var speedSum = 0.0
    private var speedSampleCount = 0

    init {
        viewModelScope.launch {
            transferRepository.batchQueueFlow.collect { queue ->
                _uiState.update { it.copy(transferQueue = queue) }
            }
        }

        viewModelScope.launch {
            transferRepository.currentQueueIndexFlow.collect { index ->
                _uiState.update { it.copy(currentQueueIndex = index) }
            }
        }

        viewModelScope.launch {
            transferRepository.activePeerNameFlow.collect { name ->
                _uiState.update { it.copy(peerName = name) }
            }
        }

        viewModelScope.launch {
            transferRepository.activeSessionFlow.collectLatest { session ->
                _uiState.update { it.copy(activeSession = session) }
                if (session != null) {
                    speedSum = 0.0
                    speedSampleCount = 0
                    _uiState.update { current ->
                        val sessionPeer = session.peerName?.trim()?.takeIf { it.isNotEmpty() }
                            ?: if (session.isOutgoing) current.peerName else "Nearby PC"
                        current.copy(
                            peerName = sessionPeer,
                            progress = current.progress?.takeIf { it.transferId == session.transferId }
                                ?: session.toPlaceholderProgress(),
                            peakTotalSpeed = 0.0,
                            peakUsbSpeed = 0.0,
                            peakWifiSpeed = 0.0,
                            lastBottleneckReport = null
                        )
                    }

                    transferRepository.observeTransferProgress(session.transferId).collect { progress ->
                        if (progress != null) handleProgressUpdate(progress, session)
                    }
                } else {
                    _uiState.update { it.copy(progress = null) }
                }
            }
        }
    }

    private fun handleProgressUpdate(progress: TransferProgressInfo?, session: com.turbotransfer.domain.model.TransferSession) {
        if (progress == null) {
            _uiState.update { it.copy(progress = null) }
            return
        }

        val resolvedPeer = progress.peerName?.trim()?.takeIf { it.isNotEmpty() }
            ?: session.peerName?.trim()?.takeIf { it.isNotEmpty() }
            ?: _uiState.value.peerName

        val speed = progress.aggregateSpeedMBps
        val usbSpeed = progress.usbSpeedMBps
        val wifiSpeed = progress.wifiSpeedMBps

        _uiState.update { current ->
            current.copy(
                progress = progress,
                peerName = resolvedPeer.ifBlank { current.peerName },
                peakTotalSpeed = maxOf(current.peakTotalSpeed, speed),
                peakUsbSpeed = maxOf(current.peakUsbSpeed, usbSpeed),
                peakWifiSpeed = maxOf(current.peakWifiSpeed, wifiSpeed)
            )
        }

        if (speed > 0.1) {
            speedSum += speed
            speedSampleCount++
        }

        if (progress.status == TransferStatus.COMPLETED) {
            val durationMs = if (progress.durationSeconds > 0.05) {
                (progress.durationSeconds * 1000.0).toLong()
            } else {
                System.currentTimeMillis() - session.startTimeMs
            }
            val avgSpeed = if (progress.aggregateSpeedMBps > 0.01) {
                progress.aggregateSpeedMBps
            } else if (speedSampleCount > 0) {
                speedSum / speedSampleCount
            } else {
                _uiState.value.peakTotalSpeed
            }

            val avgUsbSpeed = if (progress.usbSpeedMBps > 0.01) {
                progress.usbSpeedMBps
            } else if (_uiState.value.peakUsbSpeed > 0.0) {
                avgSpeed * (_uiState.value.peakUsbSpeed / maxOf(0.01, _uiState.value.peakTotalSpeed))
            } else {
                0.0
            }

            val avgWifiSpeed = if (progress.wifiSpeedMBps > 0.01) {
                progress.wifiSpeedMBps
            } else if (_uiState.value.peakWifiSpeed > 0.0) {
                avgSpeed * (_uiState.value.peakWifiSpeed / maxOf(0.01, _uiState.value.peakTotalSpeed))
            } else {
                0.0
            }

            val saveDir = settingsRepository.getReceiveDestDir()
            val finalPath = session.filePath.ifBlank { File(saveDir, progress.fileName).absolutePath }

            val peerName = resolvedPeer
            val item = HistoryItem(
                id = session.transferId,
                fileName = session.fileName.ifBlank { progress.fileName },
                fileSize = if (session.fileSize > 0) session.fileSize else progress.fileSize,
                formattedSize = UriUtils.formatFileSize(if (session.fileSize > 0) session.fileSize else progress.fileSize),
                filePath = finalPath,
                isOutgoing = session.isOutgoing,
                timestamp = System.currentTimeMillis(),
                formattedDate = "Just now",
                durationMs = durationMs,
                avgSpeedMBps = avgSpeed,
                peakSpeedMBps = _uiState.value.peakTotalSpeed,
                usbSpeedMBps = avgUsbSpeed,
                wifiSpeedMBps = avgWifiSpeed,
                peakUsbSpeedMBps = _uiState.value.peakUsbSpeed,
                peakWifiSpeedMBps = _uiState.value.peakWifiSpeed,
                peerName = peerName,
                status = "Completed"
            )

            _uiState.update { it.copy(lastCompletedItem = item) }

            if (!session.isOutgoing && finalPath.isNotBlank()) {
                try {
                    MediaScannerConnection.scanFile(context, arrayOf(finalPath), null, null)
                } catch (_: Exception) {}
            }

            val verb = if (session.isOutgoing) "Sent" else "Received"
            historyRepository.addTransferRecord(item)
            _uiState.update { it.copy(userMessage = "$verb ${item.fileName} successfully!") }

            // Fetch real L3 bottleneck diagnosis from Rust telemetry for Verdict & Activity
            viewModelScope.launch {
                val report = transferRepository.getBottleneckReport(session.transferId)
                if (report != null) {
                    val insight = BottleneckFormatter.summarize(report, peerName)
                    val updatedItem = item.copy(bottleneckSummary = insight.headline)
                    historyRepository.addTransferRecord(updatedItem)
                    _uiState.update { cur ->
                        if (cur.lastCompletedItem?.id == item.id) {
                            cur.copy(lastCompletedItem = updatedItem, lastBottleneckReport = report)
                        } else {
                            cur
                        }
                    }
                }
            }
        } else if (progress.status == TransferStatus.FAILED || progress.status == TransferStatus.CANCELLED) {
            val saveDir = settingsRepository.getReceiveDestDir()
            val finalPath = session.filePath.ifBlank { File(saveDir, progress.fileName).absolutePath }
            val item = HistoryItem(
                id = session.transferId,
                fileName = session.fileName.ifBlank { progress.fileName },
                fileSize = if (session.fileSize > 0) session.fileSize else progress.fileSize,
                formattedSize = UriUtils.formatFileSize(if (session.fileSize > 0) session.fileSize else progress.fileSize),
                filePath = finalPath,
                isOutgoing = session.isOutgoing,
                timestamp = System.currentTimeMillis(),
                formattedDate = "Just now",
                durationMs = 0L,
                avgSpeedMBps = 0.0,
                peakSpeedMBps = 0.0,
                usbSpeedMBps = 0.0,
                wifiSpeedMBps = 0.0,
                peerName = resolvedPeer,
                status = if (progress.status == TransferStatus.FAILED) "Failed" else "Cancelled"
            )
            historyRepository.addTransferRecord(item)
        }
    }

    fun pauseTransfer(transferId: String) {
        viewModelScope.launch {
            val res = transferRepository.pauseTransfer(transferId)
            if (res is Resource.Error) {
                _uiState.update { it.copy(userMessage = "Error: ${res.message}") }
            }
        }
    }

    fun resumeTransfer(transferId: String) {
        viewModelScope.launch {
            val res = transferRepository.resumeTransfer(transferId)
            if (res is Resource.Error) {
                _uiState.update { it.copy(userMessage = "Error: ${res.message}") }
            }
        }
    }

    fun cancelTransfer(transferId: String) {
        viewModelScope.launch {
            transferRepository.cancelTransfer(transferId)
            _uiState.update { it.copy(progress = null, activeSession = null) }
        }
    }

    fun dismissCompleted() {
        _uiState.update { it.copy(lastCompletedItem = null) }
    }

    fun clearUserMessage() {
        _uiState.update { it.copy(userMessage = null) }
    }
}
