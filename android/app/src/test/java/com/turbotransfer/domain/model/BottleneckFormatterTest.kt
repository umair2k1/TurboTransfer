package com.turbotransfer.domain.model

import org.junit.Assert.*
import org.junit.Test
import uniffi.turbotransfer_core.FfiBottleneckReport

class BottleneckFormatterTest {

    private fun sampleReport(
        bottleneck: String,
        avg: Double = 51.2,
        read: Double = 310.0,
        verify: Double = 490.0,
        write: Double = 240.0
    ): FfiBottleneckReport {
        return FfiBottleneckReport(
            transferId = "tx-1",
            fileName = "Cinema_Raw.mov",
            fileSize = 1_800_000_000UL,
            role = "Sender",
            totalDurationMs = 35_000UL,
            avgThroughputMbps = avg,
            peakThroughputMbps = 56.4,
            senderDiskReadMbps = read,
            senderDiskReadAvgUs = 5000.0,
            senderDiskReadP95Us = 7000.0,
            senderChecksumMbps = verify,
            senderChecksumAvgUs = 2500.0,
            receiverDiskWriteMbps = write,
            receiverDiskWriteAvgUs = 6000.0,
            receiverDiskWriteP95Us = 9000.0,
            receiverMaxQueueDepth = 32U,
            receiverFinalizeMs = 12UL,
            channels = emptyList(),
            primaryBottleneck = bottleneck,
            recommendations = listOf("Tune recommendation")
        )
    }

    @Test
    fun receiverDiskBottleneckHighlightsWriteStageAndNamesPeer() {
        val insight = BottleneckFormatter.summarize(
            report = sampleReport("RECEIVER_DISK_WRITE_BOTTLENECK", write = 38.0),
            peerName = "Nitro5"
        )
        assertEquals("Storage-limited on Nitro5", insight.headline)
        assertFalse(insight.isHealthy)
        assertEquals(4, insight.stages.size)
        val writeStage = insight.stages.first { it.key == "write" }
        assertTrue(writeStage.isBottleneck)
        assertFalse(insight.stages.first { it.key == "links" }.isBottleneck)
    }

    @Test
    fun balancedWireSpeedMarksHealthyAndNoBottleneckStage() {
        val insight = BottleneckFormatter.summarize(
            report = sampleReport("BALANCED_WIRE_SPEED", avg = 82.5),
            peerName = "Nitro5"
        )
        assertEquals("Both links ran cleanly at full speed", insight.headline)
        assertTrue(insight.isHealthy)
        assertFalse(insight.suggestTune)
        assertTrue(insight.stages.none { it.isBottleneck })
    }

    @Test
    fun networkLatencyJitterSuggestsTuneAndMarksLinksBottleneck() {
        val insight = BottleneckFormatter.summarize(
            report = sampleReport("NETWORK_LATENCY_JITTER", avg = 32.0),
            peerName = "Nitro5"
        )
        assertTrue(insight.suggestTune)
        assertFalse(insight.isHealthy)
        assertTrue(insight.stages.first { it.key == "links" }.isBottleneck)
    }
}
