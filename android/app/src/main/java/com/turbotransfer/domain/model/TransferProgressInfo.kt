package com.turbotransfer.domain.model

enum class TransferStatus {
    IDLE,
    IN_PROGRESS,
    PAUSED,
    COMPLETED,
    FAILED,
    CANCELLED
}

data class TransferProgressInfo(
    val transferId: String,
    val fileName: String,
    val bytesTransferred: Long,
    val fileSize: Long,
    val percent: Double,
    val aggregateSpeedMBps: Double,
    val usbSpeedMBps: Double,
    val wifiSpeedMBps: Double,
    val etaSeconds: Long?,
    val durationSeconds: Double = 0.0,
    val usbBytesTransferred: Long = 0L,
    val wifiBytesTransferred: Long = 0L,
    val totalChunks: Int = 0,
    val completedChunks: Int = 0,
    val retryCount: Long = 0L,
    val usbErrors: Long = 0L,
    val wifiErrors: Long = 0L,
    val status: TransferStatus,
    val peerName: String? = null
)

/**
 * Shown as soon as a transfer session exists, before the first core progress sample arrives.
 * Keeps the active-transfer UI visible during handshake instead of falling back to Listening.
 */
fun TransferSession.toPlaceholderProgress(): TransferProgressInfo = TransferProgressInfo(
    transferId = transferId,
    fileName = fileName,
    bytesTransferred = 0L,
    fileSize = fileSize,
    percent = 0.0,
    aggregateSpeedMBps = 0.0,
    usbSpeedMBps = 0.0,
    wifiSpeedMBps = 0.0,
    etaSeconds = null,
    status = TransferStatus.IN_PROGRESS,
    peerName = peerName
)
