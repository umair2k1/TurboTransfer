package com.turbotransfer.domain.model

import uniffi.turbotransfer_core.FfiBottleneckReport
import java.util.Locale

data class PipelineStageUi(
    val key: String,
    val label: String,
    val speedMBps: Double,
    val fraction: Float,
    val isBottleneck: Boolean
)

data class BottleneckInsightUi(
    val headline: String,
    val detail: String,
    val isHealthy: Boolean,
    val suggestTune: Boolean,
    val stages: List<PipelineStageUi>,
    val recommendations: List<String>
)

/**
 * Translates raw Rust telemetry bottleneck classifications into plain-English insights
 * and normalized 4-stage pipeline bars shared across the Verdict card and Activity breakdown.
 */
object BottleneckFormatter {

    fun summarize(report: FfiBottleneckReport?, peerName: String): BottleneckInsightUi {
        val cleanPeer = peerName.ifBlank { "peer" }
        if (report == null) {
            return BottleneckInsightUi(
                headline = "Transfer completed",
                detail = "Verified end-to-end with hardware checksums.",
                isHealthy = true,
                suggestTune = false,
                stages = emptyList(),
                recommendations = emptyList()
            )
        }

        val code = report.primaryBottleneck
        val isHealthy = code == "BALANCED_WIRE_SPEED" ||
            (code == "NETWORK_BANDWIDTH_LIMIT" && report.avgThroughputMbps >= 45.0)
        val suggestTune = code == "NETWORK_BANDWIDTH_LIMIT" ||
            code == "NETWORK_LATENCY_JITTER" ||
            code == "RECEIVER_FLOW_CONTROL_BACKPRESSURE" ||
            code == "NETWORK_PACKET_CORRUPTION_OR_DROP"

        val headline = when (code) {
            "RECEIVER_DISK_WRITE_BOTTLENECK" -> "Storage-limited on $cleanPeer"
            "SENDER_DISK_READ_BOTTLENECK" -> "Reading from this device slowed the link"
            "NETWORK_PACKET_CORRUPTION_OR_DROP" -> "Link drops trimmed peak speed"
            "RECEIVER_FLOW_CONTROL_BACKPRESSURE" -> "$cleanPeer couldn't drain packets fast enough"
            "NETWORK_LATENCY_JITTER" -> "Signal jitter held back the link"
            "CPU_CHECKSUM_BOTTLENECK" -> "Checksum verification saturated CPU"
            "BALANCED_WIRE_SPEED" -> "Both links ran cleanly at full speed"
            "NETWORK_BANDWIDTH_LIMIT" -> if (report.channels.size > 1) {
                "Link capacity set the pace · Storage had headroom"
            } else {
                "Single-link bandwidth set the pace"
            }
            else -> "Transfer completed at ${String.format(Locale.US, "%.1f", report.avgThroughputMbps)} MB/s"
        }

        val detail = when (code) {
            "RECEIVER_DISK_WRITE_BOTTLENECK" ->
                "Network links had headroom, while disk writes on $cleanPeer set the pace."
            "SENDER_DISK_READ_BOTTLENECK" ->
                "Network links waited for source storage reads on this device."
            "NETWORK_PACKET_CORRUPTION_OR_DROP" ->
                "Some chunks were retried after a link drop. Check USB cable seating or 5 GHz proximity."
            "RECEIVER_FLOW_CONTROL_BACKPRESSURE" ->
                "Tune can test larger chunks or calmer window presets for this device pair."
            "NETWORK_LATENCY_JITTER" ->
                "Round-trip latency varied over wireless. Running Tune may recover throughput."
            "CPU_CHECKSUM_BOTTLENECK" ->
                "Hardware hashing reached CPU ceiling during high-throughput streaming."
            "BALANCED_WIRE_SPEED" ->
                "Disk I/O, verification, and network links stayed balanced with zero stalls."
            else ->
                report.recommendations.firstOrNull()
                    ?: "Disk I/O stayed ahead of the active transport links."
        }

        val rawStages = listOf(
            Triple("read", "Read", report.senderDiskReadMbps),
            Triple("verify", "Verify", report.senderChecksumMbps),
            Triple("links", "Links", report.avgThroughputMbps),
            Triple("write", "Write", report.receiverDiskWriteMbps)
        )
        val maxSpeed = rawStages.maxOfOrNull { it.third }?.coerceAtLeast(1.0) ?: 1.0

        val bottleneckKey = when (code) {
            "SENDER_DISK_READ_BOTTLENECK" -> "read"
            "CPU_CHECKSUM_BOTTLENECK" -> "verify"
            "RECEIVER_DISK_WRITE_BOTTLENECK" -> "write"
            "BALANCED_WIRE_SPEED" -> ""
            else -> "links"
        }

        val stages = rawStages.map { (key, label, speed) ->
            val fraction = if (speed <= 0.01) 0.12f else (speed / maxSpeed).toFloat().coerceIn(0.08f, 1f)
            PipelineStageUi(
                key = key,
                label = label,
                speedMBps = speed,
                fraction = fraction,
                isBottleneck = key == bottleneckKey
            )
        }

        return BottleneckInsightUi(
            headline = headline,
            detail = detail,
            isHealthy = isHealthy,
            suggestTune = suggestTune,
            stages = stages,
            recommendations = report.recommendations
        )
    }
}
