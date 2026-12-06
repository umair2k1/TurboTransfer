package com.turbotransfer.domain.model

import org.junit.Assert.assertEquals
import org.junit.Test

class TransferProgressInfoTest {

    @Test
    fun sessionProvidesActivePlaceholderBeforeCoreProgress() {
        val session = TransferSession(
            transferId = "transfer-1",
            fileName = "report.pdf",
            fileSize = 4096L,
            formattedSize = "4.0 KB",
            filePath = "/sdcard/Download/report.pdf",
            isOutgoing = false,
            startTimeMs = 1000L,
            peerName = "DesktopHost"
        )

        val progress = session.toPlaceholderProgress()

        assertEquals(session.transferId, progress.transferId)
        assertEquals(session.fileName, progress.fileName)
        assertEquals(session.fileSize, progress.fileSize)
        assertEquals(TransferStatus.IN_PROGRESS, progress.status)
        assertEquals("DesktopHost", progress.peerName)
    }
}
