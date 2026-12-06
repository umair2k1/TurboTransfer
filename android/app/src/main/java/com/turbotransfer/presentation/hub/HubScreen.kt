package com.turbotransfer.presentation.hub

import android.os.Environment
import android.provider.DocumentsContract
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.OpenInNew
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.turbotransfer.UriUtils
import com.turbotransfer.domain.model.BottleneckFormatter
import com.turbotransfer.domain.model.DiscoveredReceiverInfo
import com.turbotransfer.domain.model.FileCategory
import com.turbotransfer.domain.model.HistoryItem
import com.turbotransfer.domain.model.SelectedFileInfo
import com.turbotransfer.domain.model.TransferProgressInfo
import com.turbotransfer.domain.model.TransferSession
import com.turbotransfer.domain.model.TransferStatus
import com.turbotransfer.domain.model.toPlaceholderProgress
import com.turbotransfer.presentation.components.*
import com.turbotransfer.presentation.receive.ReceiveUiState
import com.turbotransfer.presentation.receive.ReceiveViewModel
import com.turbotransfer.presentation.send.SendUiState
import com.turbotransfer.presentation.send.SendViewModel
import com.turbotransfer.presentation.send.resolveEffectiveTarget
import com.turbotransfer.presentation.theme.TurboShapes
import com.turbotransfer.presentation.theme.TurboTransferTheme
import com.turbotransfer.presentation.transfer.TransferUiState
import com.turbotransfer.presentation.transfer.TransferViewModel
import uniffi.turbotransfer_core.FfiTransportPreference
import java.io.File
import java.util.Locale

private enum class HubVisualState {
    VERDICT,
    ACTIVE_TRANSFER,
    RECEIVE_LISTENING,
    QUEUED,
    IDLE
}

@Composable
fun HubScreen(
    sendViewModel: SendViewModel = hiltViewModel(),
    receiveViewModel: ReceiveViewModel = hiltViewModel(),
    transferViewModel: TransferViewModel = hiltViewModel(),
    onNavigateToTune: () -> Unit = {}
) {
    val sendState by sendViewModel.uiState.collectAsStateWithLifecycle()
    val receiveState by receiveViewModel.uiState.collectAsStateWithLifecycle()
    val transferState by transferViewModel.uiState.collectAsStateWithLifecycle()
    val context = LocalContext.current

    var showVerdictBreakdownSheet by remember { mutableStateOf(false) }

    LaunchedEffect(sendState.userMessage) {
        sendState.userMessage?.let { msg ->
            Toast.makeText(context, msg, Toast.LENGTH_SHORT).show()
            sendViewModel.clearUserMessage()
        }
    }
    LaunchedEffect(receiveState.userMessage) {
        receiveState.userMessage?.let { msg ->
            Toast.makeText(context, msg, Toast.LENGTH_SHORT).show()
            receiveViewModel.clearUserMessage()
        }
    }
    LaunchedEffect(transferState.userMessage) {
        transferState.userMessage?.let { msg ->
            Toast.makeText(context, msg, Toast.LENGTH_SHORT).show()
            transferViewModel.clearUserMessage()
        }
    }

    val multiDocLauncher =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
            if (uris.isNotEmpty()) {
                sendViewModel.processSelectedUris(context, uris)
            }
        }

    val sendFolderLauncher =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { treeUri ->
            treeUri?.let { sendViewModel.processSelectedFolder(context, it) }
        }

    val receiveDestLauncher =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
            uri?.let {
                val docId = DocumentsContract.getTreeDocumentId(it)
                val path = if (docId.startsWith("primary:")) {
                    "/sdcard/" + docId.substringAfter("primary:")
                } else {
                    Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).absolutePath
                }
                receiveViewModel.setDestinationDir(path)
                Toast.makeText(context, "Save location updated", Toast.LENGTH_SHORT).show()
            }
        }

    if (sendState.isResolvingFiles) {
        AlertDialog(
            onDismissRequest = {},
            title = {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    CircularProgressIndicator(modifier = Modifier.size(22.dp), strokeWidth = 2.5.dp)
                    Text("Preparing files")
                }
            },
            text = {
                Text(
                    "Indexing selected items for high-speed streaming.",
                    style = MaterialTheme.typography.bodyMedium
                )
            },
            confirmButton = {}
        )
    }

    val progress = transferState.progress ?: transferState.activeSession?.toPlaceholderProgress()
    val isLiveOrPaused = progress != null &&
        (progress.status == TransferStatus.IN_PROGRESS || progress.status == TransferStatus.PAUSED)

    val visualState = when {
        isLiveOrPaused -> HubVisualState.ACTIVE_TRANSFER
        transferState.lastCompletedItem != null -> HubVisualState.VERDICT
        (receiveState.isReceiveArmed || receiveState.isListening) && !sendState.hubReceiveFlippedToSend ->
            HubVisualState.RECEIVE_LISTENING
        sendState.transferQueue.isNotEmpty() -> HubVisualState.QUEUED
        else -> HubVisualState.IDLE
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 20.dp)
            .padding(top = 14.dp, bottom = 12.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        // Row 1: Calm single-line tappable topology sentence
        if (visualState != HubVisualState.ACTIVE_TRANSFER && visualState != HubVisualState.VERDICT) {
            TopologySentenceRow(
                receiver = sendState.discoveredReceiver,
                transportPref = sendState.transportPref,
                onClick = { sendViewModel.setShowConnectionSheet(true) }
            )
        }

        // Optional Storage Access notice — strictly hidden once granted
        if (!StoragePermissionUtils.hasAllFilesAccess() &&
            visualState != HubVisualState.ACTIVE_TRANSFER &&
            visualState != HubVisualState.VERDICT
        ) {
            Surface(
                onClick = { StoragePermissionUtils.openAllFilesAccessSettings(context) },
                shape = TurboShapes.TileMedium,
                color = MaterialTheme.colorScheme.errorContainer,
                modifier = Modifier.fillMaxWidth()
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 18.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(
                        text = "Allow full storage access for fast direct streaming",
                        style = MaterialTheme.typography.bodyMedium,
                        fontWeight = FontWeight.Medium,
                        color = MaterialTheme.colorScheme.onErrorContainer,
                        modifier = Modifier.weight(1f)
                    )
                    Spacer(Modifier.width(12.dp))
                    Text(
                        text = "Allow",
                        style = MaterialTheme.typography.labelLarge,
                        fontWeight = FontWeight.Bold,
                        color = MaterialTheme.colorScheme.onErrorContainer
                    )
                }
            }
        }

        // Row 2: Google Recorder-style morphing primary canvas
        AnimatedContent(
            targetState = visualState,
            transitionSpec = { fadeIn() togetherWith fadeOut() },
            label = "hubCanvas",
            modifier = Modifier.weight(1f)
        ) { state ->
            when (state) {
                HubVisualState.VERDICT -> {
                    val item = transferState.lastCompletedItem
                    if (item != null) {
                        VerdictCanvas(
                            item = item,
                            report = transferState.lastBottleneckReport,
                            peerName = transferState.peerName,
                            onDismiss = { transferViewModel.dismissCompleted() },
                            onOpen = if (!item.isOutgoing && item.filePath.isNotBlank()) {
                                { UriUtils.openFile(context, item.filePath) }
                            } else null,
                            onShare = if (!item.isOutgoing && item.filePath.isNotBlank()) {
                                { UriUtils.shareFile(context, item.filePath) }
                            } else null,
                            onViewBreakdown = { showVerdictBreakdownSheet = true }
                        )
                    }
                }

                HubVisualState.ACTIVE_TRANSFER -> {
                    if (progress != null) {
                        ActiveTransferCanvas(
                            progress = progress,
                            transferState = transferState,
                            isReceiveYieldedOrArmed = receiveState.isReceiveArmed || receiveState.isReceiveYielded,
                            isUsbPeerConnected = sendState.discoveredReceiver?.isUsbAvailable == true,
                            onPause = { transferViewModel.pauseTransfer(progress.transferId) },
                            onResume = { transferViewModel.resumeTransfer(progress.transferId) },
                            onCancel = { transferViewModel.cancelTransfer(progress.transferId) }
                        )
                    }
                }

                HubVisualState.RECEIVE_LISTENING -> {
                    ReceiveListeningCanvas(
                        receiveState = receiveState,
                        onChangeFolder = { receiveDestLauncher.launch(null) },
                        onShowQr = { receiveViewModel.setShowQrDialog(true) },
                        onStop = {
                            sendViewModel.setHubReceiveFlippedToSend(false)
                            receiveViewModel.stopReceiveMode()
                        },
                        onSendInstead = { sendViewModel.setHubReceiveFlippedToSend(true) }
                    )
                }

                HubVisualState.QUEUED -> {
                    val effectiveAddress = resolveEffectiveTarget(sendState)
                    QueuedSendCanvas(
                        sendState = sendState,
                        receiveState = receiveState,
                        onAddFiles = { multiDocLauncher.launch(arrayOf("*/*")) },
                        onAddFolder = { sendFolderLauncher.launch(null) },
                        onClear = { sendViewModel.clearQueue() },
                        onRemoveFile = { sendViewModel.removeFileFromQueue(it) },
                        onSend = { sendViewModel.startBatchTransfer(effectiveAddress) {} },
                        onReadyToReceive = {
                            sendViewModel.setHubReceiveFlippedToSend(false)
                            receiveViewModel.startReceiveMode()
                        },
                        onReturnToListening = { sendViewModel.setHubReceiveFlippedToSend(false) },
                        onShowQr = { receiveViewModel.setShowQrDialog(true) }
                    )
                }

                HubVisualState.IDLE -> {
                    IdleSendCanvas(
                        sendState = sendState,
                        receiveState = receiveState,
                        onSelectFiles = { multiDocLauncher.launch(arrayOf("*/*")) },
                        onSelectFolder = { sendFolderLauncher.launch(null) },
                        onReadyToReceive = {
                            sendViewModel.setHubReceiveFlippedToSend(false)
                            receiveViewModel.startReceiveMode()
                        },
                        onReturnToListening = { sendViewModel.setHubReceiveFlippedToSend(false) },
                        onShowQr = { receiveViewModel.setShowQrDialog(true) }
                    )
                }
            }
        }
    }

    if (sendState.showConnectionSheet) {
        ConnectionSheet(
            discoveredReceiver = sendState.discoveredReceiver,
            transportPref = sendState.transportPref,
            customAddress = sendState.customAddress,
            hotspotState = sendState.hotspotState,
            isCalibrated = sendState.savedCalibration != null,
            onSelectTransport = { sendViewModel.setTransportPreference(it) },
            onCustomAddressChange = { sendViewModel.setCustomAddress(it) },
            onToggleHotspot = { sendViewModel.toggleHotspot() },
            onShowQr = { sendViewModel.setShowQrDialog(true) },
            onDismiss = { sendViewModel.setShowConnectionSheet(false) }
        )
    }

    val activeCreds = receiveState.hotspotState.credentials ?: sendState.hotspotState.credentials
    if ((receiveState.showQrDialog || sendState.showQrDialog) && activeCreds != null) {
        QrCodeDialog(
            credentials = activeCreds,
            onDismiss = {
                receiveViewModel.setShowQrDialog(false)
                sendViewModel.setShowQrDialog(false)
            }
        )
    }

    val completedItem = transferState.lastCompletedItem
    if (showVerdictBreakdownSheet && completedItem != null) {
        VerdictBreakdownSheet(
            item = completedItem,
            report = transferState.lastBottleneckReport,
            isLoadingReport = false,
            onDismiss = { showVerdictBreakdownSheet = false },
            onOpen = if (!completedItem.isOutgoing && completedItem.filePath.isNotBlank()) {
                { UriUtils.openFile(context, completedItem.filePath) }
            } else null,
            onShare = if (!completedItem.isOutgoing && completedItem.filePath.isNotBlank()) {
                { UriUtils.shareFile(context, completedItem.filePath) }
            } else null,
            onNavigateToTune = onNavigateToTune,
            onDelete = null
        )
    }
}

@Composable
private fun TopologySentenceRow(
    receiver: DiscoveredReceiverInfo?,
    transportPref: FfiTransportPreference,
    onClick: () -> Unit
) {
    val modeSuffix = when (transportPref) {
        FfiTransportPreference.USB_ONLY -> "USB only"
        FfiTransportPreference.WIFI_DIRECT_ONLY -> "5 GHz only"
        FfiTransportPreference.COMBINED -> "USB + 5 GHz"
        FfiTransportPreference.AUTOMATIC -> receiver?.transport ?: ""
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(CircleShape)
            .clickable(onClick = onClick)
            .padding(horizontal = 4.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        val label = buildAnnotatedString {
            if (receiver != null) {
                append("Linked to ")
                withStyle(SpanStyle(fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface)) {
                    append(receiver.displayName)
                }
                if (modeSuffix.isNotBlank()) {
                    append(" · ")
                    append(modeSuffix)
                }
            } else {
                append("Looking for a device")
                if (transportPref != FfiTransportPreference.AUTOMATIC) {
                    append(" · ")
                    append(modeSuffix)
                }
            }
        }
        Text(
            text = label,
            style = MaterialTheme.typography.bodyLarge,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f)
        )
        Icon(
            imageVector = Icons.Default.ChevronRight,
            contentDescription = "Connection options",
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.size(20.dp)
        )
    }
}

@Composable
private fun IdleSendCanvas(
    sendState: SendUiState,
    receiveState: ReceiveUiState,
    onSelectFiles: () -> Unit,
    onSelectFolder: () -> Unit,
    onReadyToReceive: () -> Unit,
    onReturnToListening: () -> Unit,
    onShowQr: () -> Unit
) {
    Column(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.SpaceBetween
    ) {
        Surface(
            shape = TurboShapes.HeroSculpted,
            color = MaterialTheme.colorScheme.primaryContainer,
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(26.dp),
                verticalArrangement = Arrangement.SpaceBetween
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    val peer = sendState.discoveredReceiver
                    if (sendState.savedCalibration != null && peer != null) {
                        Text(
                            text = "Tuned for ${peer.displayName}",
                            style = MaterialTheme.typography.labelLarge,
                            fontWeight = FontWeight.Medium,
                            color = MaterialTheme.colorScheme.onPrimaryContainer.copy(alpha = 0.78f)
                        )
                    }
                    Text(
                        text = "Send",
                        fontSize = 46.sp,
                        lineHeight = 50.sp,
                        letterSpacing = (-1).sp,
                        fontWeight = FontWeight.ExtraBold,
                        color = MaterialTheme.colorScheme.onPrimaryContainer
                    )
                    Text(
                        text = "Pick files or folders to move at full dual-link speed.",
                        style = MaterialTheme.typography.bodyLarge,
                        color = MaterialTheme.colorScheme.onPrimaryContainer.copy(alpha = 0.85f)
                    )
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    Button(
                        onClick = onSelectFiles,
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = MaterialTheme.colorScheme.primary,
                            contentColor = MaterialTheme.colorScheme.onPrimary
                        ),
                        modifier = Modifier
                            .weight(1f)
                            .height(56.dp)
                    ) {
                        Text("Select files", fontWeight = FontWeight.Bold, fontSize = 15.sp)
                    }

                    FilledTonalButton(
                        onClick = onSelectFolder,
                        shape = CircleShape,
                        colors = ButtonDefaults.filledTonalButtonColors(
                            containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
                            contentColor = MaterialTheme.colorScheme.onSurface
                        ),
                        modifier = Modifier.height(56.dp),
                        contentPadding = PaddingValues(horizontal = 24.dp)
                    ) {
                        Text("Folder", fontWeight = FontWeight.SemiBold, fontSize = 15.sp)
                    }
                }
            }
        }

        Spacer(Modifier.height(16.dp))

        ReceiveCompanionRow(
            isArmed = receiveState.isReceiveArmed || receiveState.isListening,
            hasHotspotQr = receiveState.hotspotState.isActive && receiveState.hotspotState.credentials != null,
            onReadyToReceive = onReadyToReceive,
            onReturnToListening = onReturnToListening,
            onShowQr = onShowQr
        )
    }
}

@Composable
private fun QueuedSendCanvas(
    sendState: SendUiState,
    receiveState: ReceiveUiState,
    onAddFiles: () -> Unit,
    onAddFolder: () -> Unit,
    onClear: () -> Unit,
    onRemoveFile: (SelectedFileInfo) -> Unit,
    onSend: () -> Unit,
    onReadyToReceive: () -> Unit,
    onReturnToListening: () -> Unit,
    onShowQr: () -> Unit
) {
    val totalBytes = remember(sendState.transferQueue) { sendState.transferQueue.sumOf { it.sizeBytes } }

    Column(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.SpaceBetween
    ) {
        Surface(
            shape = TurboShapes.HeroSculpted,
            color = MaterialTheme.colorScheme.primaryContainer,
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(22.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = "${sendState.transferQueue.size} item${if (sendState.transferQueue.size == 1) "" else "s"} queued",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold,
                        color = MaterialTheme.colorScheme.onPrimaryContainer
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        IconButton(onClick = onAddFiles) {
                            Icon(
                                Icons.Default.Add,
                                contentDescription = "Add files",
                                tint = MaterialTheme.colorScheme.onPrimaryContainer
                            )
                        }
                        IconButton(onClick = onAddFolder) {
                            Icon(
                                Icons.Default.CreateNewFolder,
                                contentDescription = "Add folder",
                                tint = MaterialTheme.colorScheme.onPrimaryContainer
                            )
                        }
                        TextButton(onClick = onClear) {
                            Text(
                                "Clear",
                                fontWeight = FontWeight.SemiBold,
                                color = MaterialTheme.colorScheme.onPrimaryContainer
                            )
                        }
                    }
                }

                LazyColumn(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    items(sendState.transferQueue, key = { it.path }) { item ->
                        Surface(
                            shape = TurboShapes.RowPill,
                            color = MaterialTheme.colorScheme.surfaceContainerLowest,
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 16.dp, vertical = 14.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Text(
                                    text = item.displayName,
                                    style = MaterialTheme.typography.bodyMedium,
                                    fontWeight = FontWeight.Medium,
                                    color = MaterialTheme.colorScheme.onSurface,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f)
                                )
                                Spacer(Modifier.width(10.dp))
                                Text(
                                    text = item.formattedSize,
                                    style = tabularTextStyle(MaterialTheme.typography.bodyMedium),
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                                Spacer(Modifier.width(8.dp))
                                IconButton(
                                    onClick = { onRemoveFile(item) },
                                    modifier = Modifier.size(22.dp)
                                ) {
                                    Icon(
                                        Icons.Default.Close,
                                        contentDescription = "Remove",
                                        modifier = Modifier.size(16.dp),
                                        tint = MaterialTheme.colorScheme.onSurfaceVariant
                                    )
                                }
                            }
                        }
                    }
                }

                val isStarting = sendState.isQueueRunning
                Button(
                    onClick = onSend,
                    enabled = !isStarting,
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = MaterialTheme.colorScheme.primary,
                        contentColor = MaterialTheme.colorScheme.onPrimary
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(58.dp)
                ) {
                    if (isStarting) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(18.dp),
                            strokeWidth = 2.dp,
                            color = LocalContentColor.current
                        )
                        Spacer(Modifier.width(10.dp))
                        Text(
                            text = "Connecting…",
                            fontWeight = FontWeight.Bold,
                            fontSize = 17.sp
                        )
                    } else {
                        Text(
                            text = "Send ${UriUtils.formatFileSize(totalBytes)}",
                            fontWeight = FontWeight.Bold,
                            fontSize = 17.sp
                        )
                    }
                }
            }
        }

        Spacer(Modifier.height(16.dp))

        ReceiveCompanionRow(
            isArmed = receiveState.isReceiveArmed || receiveState.isListening,
            hasHotspotQr = receiveState.hotspotState.isActive && receiveState.hotspotState.credentials != null,
            onReadyToReceive = onReadyToReceive,
            onReturnToListening = onReturnToListening,
            onShowQr = onShowQr
        )
    }
}

@Composable
private fun ReceiveCompanionRow(
    isArmed: Boolean,
    hasHotspotQr: Boolean,
    onReadyToReceive: () -> Unit,
    onReturnToListening: () -> Unit,
    onShowQr: () -> Unit
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.End,
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (isArmed) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Surface(
                    onClick = onReturnToListening,
                    shape = CircleShape,
                    color = MaterialTheme.colorScheme.surfaceContainerHigh
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 18.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Icon(
                            Icons.Default.WifiTethering,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.size(18.dp)
                        )
                        Text(
                            text = "Listening",
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.SemiBold
                        )
                    }
                }
                if (hasHotspotQr) {
                    FilledTonalIconButton(
                        onClick = onShowQr,
                        modifier = Modifier.size(48.dp)
                    ) {
                        Icon(Icons.Default.QrCode, contentDescription = "Show QR")
                    }
                }
            }
        } else {
            Surface(
                onClick = onReadyToReceive,
                shape = CircleShape,
                color = MaterialTheme.colorScheme.surfaceContainerHigh
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 20.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Icon(
                        Icons.Default.Sensors,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onSurface,
                        modifier = Modifier.size(18.dp)
                    )
                    Text(
                        text = "Ready to receive",
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
        }
    }
}

@Composable
private fun ReceiveListeningCanvas(
    receiveState: ReceiveUiState,
    onChangeFolder: () -> Unit,
    onShowQr: () -> Unit,
    onStop: () -> Unit,
    onSendInstead: () -> Unit
) {
    val folderDisplay = remember(receiveState.destDir) {
        val clean = receiveState.destDir.trimEnd('/')
        clean.substringAfterLast('/').ifBlank { "Downloads" }
    }

    Column(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.SpaceBetween
    ) {
        Surface(
            shape = TurboShapes.HeroSculpted,
            color = MaterialTheme.colorScheme.secondaryContainer,
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(24.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center
            ) {
                UndulatingListeningEmblem(modifier = Modifier.size(104.dp))
                Spacer(Modifier.height(22.dp))

                Text(
                    text = "Listening",
                    fontSize = 36.sp,
                    lineHeight = 40.sp,
                    letterSpacing = (-0.5).sp,
                    fontWeight = FontWeight.ExtraBold,
                    color = MaterialTheme.colorScheme.onSecondaryContainer
                )
                Spacer(Modifier.height(6.dp))

                Text(
                    text = "Saving to $folderDisplay",
                    style = MaterialTheme.typography.bodyLarge,
                    color = MaterialTheme.colorScheme.onSecondaryContainer.copy(alpha = 0.8f),
                    modifier = Modifier
                        .clip(CircleShape)
                        .clickable(onClick = onChangeFolder)
                        .padding(horizontal = 12.dp, vertical = 4.dp)
                )

                val warning = receiveState.hotspotWarning
                if (!warning.isNullOrBlank()) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = warning,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSecondaryContainer.copy(alpha = 0.72f)
                    )
                }

                Spacer(Modifier.height(26.dp))

                Row(
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    if (receiveState.hotspotState.isActive && receiveState.hotspotState.credentials != null) {
                        Button(
                            onClick = onShowQr,
                            shape = CircleShape,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = MaterialTheme.colorScheme.primary,
                                contentColor = MaterialTheme.colorScheme.onPrimary
                            ),
                            modifier = Modifier.height(52.dp),
                            contentPadding = PaddingValues(horizontal = 24.dp)
                        ) {
                            Icon(Icons.Default.QrCode, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(8.dp))
                            Text("Show QR", fontWeight = FontWeight.Bold)
                        }
                    }

                    FilledTonalButton(
                        onClick = onStop,
                        shape = CircleShape,
                        colors = ButtonDefaults.filledTonalButtonColors(
                            containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
                            contentColor = MaterialTheme.colorScheme.onSurface
                        ),
                        modifier = Modifier.height(52.dp),
                        contentPadding = PaddingValues(horizontal = 24.dp)
                    ) {
                        Text("Stop", fontWeight = FontWeight.SemiBold)
                    }
                }
            }
        }

        Spacer(Modifier.height(16.dp))

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.End
        ) {
            Surface(
                onClick = onSendInstead,
                shape = CircleShape,
                color = MaterialTheme.colorScheme.surfaceContainerHigh
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 20.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Icon(
                        Icons.Default.UploadFile,
                        contentDescription = null,
                        modifier = Modifier.size(18.dp),
                        tint = MaterialTheme.colorScheme.onSurface
                    )
                    Text(
                        text = "Send instead",
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
        }
    }
}

@Composable
private fun ActiveTransferCanvas(
    progress: TransferProgressInfo,
    transferState: TransferUiState,
    isReceiveYieldedOrArmed: Boolean,
    isUsbPeerConnected: Boolean,
    onPause: () -> Unit,
    onResume: () -> Unit,
    onCancel: () -> Unit
) {
    var showEngineDetails by remember { mutableStateOf(false) }

    val isOutgoing = transferState.activeSession?.isOutgoing ?: true
    val isPaused = progress.status == TransferStatus.PAUSED
    val directionWord = if (isOutgoing) "Sending to" else "Receiving from"

    val totalSpeed = progress.aggregateSpeedMBps
    val isPreparing = !isPaused && progress.bytesTransferred == 0L && totalSpeed < 0.05
    val usbSpeed = progress.usbSpeedMBps
    val wifiSpeed = progress.wifiSpeedMBps
    val sumChannels = (usbSpeed + wifiSpeed).coerceAtLeast(0.0)
    val (wifiPct, usbPct) = if (sumChannels > 0.01) {
        val w = ((wifiSpeed / sumChannels) * 100.0).toInt().coerceIn(0, 100)
        w to (100 - w)
    } else if (wifiSpeed > 0.01) {
        100 to 0
    } else if (usbSpeed > 0.01) {
        0 to 100
    } else {
        50 to 50
    }

    val usbFailoverActive = (progress.usbErrors > 0L || (isUsbPeerConnected && progress.wifiBytesTransferred > 0L && progress.usbBytesTransferred > 0L)) &&
        usbSpeed < 0.05 && wifiSpeed > 0.1

    val queueCount = transferState.transferQueue.size
    val queueIdx = transferState.currentQueueIndex

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(18.dp)
    ) {
        // Header: Direction + Peer + ETA
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                val activePeer = progress.peerName?.trim()?.takeIf { it.isNotEmpty() }
                    ?: transferState.activeSession?.peerName?.trim()?.takeIf { it.isNotEmpty() }
                    ?: transferState.peerName
                Text(
                    text = buildAnnotatedString {
                        append("$directionWord ")
                        withStyle(SpanStyle(fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface)) {
                            append(activePeer)
                        }
                    },
                    style = MaterialTheme.typography.titleMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Text(
                    text = when {
                        isPaused -> "Paused"
                        isPreparing -> "Handshaking"
                        else -> "${UriUtils.formatEta(progress.etaSeconds)} left"
                    },
                    style = tabularTextStyle(MaterialTheme.typography.titleMedium),
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }

            Text(
                text = progress.fileName,
                style = MaterialTheme.typography.titleLarge,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )

            if (queueCount > 1) {
                Text(
                    text = "File ${(queueIdx + 1).coerceAtMost(queueCount)} of $queueCount",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }

        // Monumental Google Recorder-scale readout
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = if (isPreparing) "--.-" else String.format(Locale.US, "%.1f", totalSpeed),
                    fontSize = 64.sp,
                    lineHeight = 68.sp,
                    letterSpacing = (-2).sp,
                    fontWeight = FontWeight.ExtraBold,
                    style = tabularTextStyle(),
                    color = if (isPreparing) {
                        MaterialTheme.colorScheme.onSurfaceVariant
                    } else {
                        MaterialTheme.colorScheme.onSurface
                    }
                )
                Text(
                    text = "MB/s",
                    style = MaterialTheme.typography.titleLarge,
                    fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(bottom = 12.dp)
                )
            }
            Text(
                text = if (isPreparing) {
                    "Preparing peer · ${UriUtils.formatFileSize(progress.fileSize)}"
                } else {
                    "${UriUtils.formatFileSize(progress.bytesTransferred)} of ${UriUtils.formatFileSize(progress.fileSize)} · ${String.format(Locale.US, "%.0f%%", progress.percent)}"
                },
                style = tabularTextStyle(MaterialTheme.typography.bodyLarge),
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }

        // Option A single continuous segmented bar
        BondedProgressBar(
            percent = progress.percent,
            usbShareFraction = if (sumChannels > 0.01) (usbSpeed / sumChannels).toFloat() else 0f,
            wifiShareFraction = if (sumChannels > 0.01) (wifiSpeed / sumChannels).toFloat() else 1f
        )

        if (usbFailoverActive) {
            Surface(
                shape = CircleShape,
                color = MaterialTheme.colorScheme.errorContainer
            ) {
                Text(
                    text = "USB disconnected",
                    style = MaterialTheme.typography.labelLarge,
                    fontWeight = FontWeight.Bold,
                    color = MaterialTheme.colorScheme.onErrorContainer,
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)
                )
            }
        }

        // Two chunky sculpted Nothing X lane modules
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            LaneHardwareBlock(
                icon = Icons.Default.Wifi,
                label = "5 GHz",
                percent = wifiPct,
                speedMBps = wifiSpeed,
                subtitle = if (wifiSpeed > 0.05) "Wi-Fi Direct" else "Standby",
                modifier = Modifier.weight(1f)
            )
            LaneHardwareBlock(
                icon = Icons.Default.Usb,
                label = "USB",
                percent = usbPct,
                speedMBps = usbSpeed,
                subtitle = if (usbSpeed > 0.05) "ADB tunnel" else "Waiting",
                modifier = Modifier.weight(1f)
            )
        }

        if (isOutgoing && isReceiveYieldedOrArmed) {
            Surface(
                shape = TurboShapes.TileMedium,
                color = MaterialTheme.colorScheme.surfaceContainerHigh,
                modifier = Modifier.fillMaxWidth()
            ) {
                Text(
                    text = "Receive paused while sending · 5 GHz hotspot stays on",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(horizontal = 18.dp, vertical = 14.dp)
                )
            }
        }

        // Primary Pause / Resume + Cancel pills
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            FilledTonalButton(
                onClick = { if (isPaused) onResume() else onPause() },
                shape = CircleShape,
                colors = ButtonDefaults.filledTonalButtonColors(
                    containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
                    contentColor = MaterialTheme.colorScheme.onSurface
                ),
                modifier = Modifier
                    .weight(1f)
                    .height(54.dp)
            ) {
                Icon(
                    imageVector = if (isPaused) Icons.Default.PlayArrow else Icons.Default.Pause,
                    contentDescription = null,
                    modifier = Modifier.size(18.dp)
                )
                Spacer(Modifier.width(8.dp))
                Text(if (isPaused) "Resume" else "Pause", fontWeight = FontWeight.SemiBold)
            }

            FilledTonalButton(
                onClick = onCancel,
                shape = CircleShape,
                colors = ButtonDefaults.filledTonalButtonColors(
                    containerColor = MaterialTheme.colorScheme.errorContainer,
                    contentColor = MaterialTheme.colorScheme.onErrorContainer
                ),
                modifier = Modifier
                    .weight(1f)
                    .height(54.dp)
            ) {
                Icon(Icons.Default.Close, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(8.dp))
                Text("Cancel", fontWeight = FontWeight.Bold)
            }
        }

        // Expandable L2 Engine Details drawer
        Surface(
            onClick = { showEngineDetails = !showEngineDetails },
            shape = TurboShapes.TileMedium,
            color = MaterialTheme.colorScheme.surfaceContainerLow,
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(
                modifier = Modifier.padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = "Engine details",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold
                    )
                    Icon(
                        imageVector = if (showEngineDetails) Icons.Default.KeyboardArrowUp else Icons.Default.KeyboardArrowDown,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                AnimatedVisibility(visible = showEngineDetails) {
                    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(16.dp)
                        ) {
                            DetailMetricItem(
                                label = "Chunks completed",
                                value = if (progress.totalChunks > 0) "${progress.completedChunks} / ${progress.totalChunks}" else "—",
                                modifier = Modifier.weight(1f)
                            )
                            DetailMetricItem(
                                label = "Channel split",
                                value = "${UriUtils.formatFileSize(progress.usbBytesTransferred)} / ${UriUtils.formatFileSize(progress.wifiBytesTransferred)}",
                                modifier = Modifier.weight(1f)
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(16.dp)
                        ) {
                            DetailMetricItem(
                                label = "Retries",
                                value = "${progress.retryCount} retried",
                                modifier = Modifier.weight(1f)
                            )
                            DetailMetricItem(
                                label = "Link drops",
                                value = "${progress.usbErrors} USB · ${progress.wifiErrors} Wi-Fi",
                                modifier = Modifier.weight(1f)
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun LaneHardwareBlock(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    label: String,
    percent: Int,
    speedMBps: Double,
    subtitle: String,
    modifier: Modifier = Modifier
) {
    Surface(
        shape = TurboShapes.CardLarge,
        color = MaterialTheme.colorScheme.surfaceContainerLow,
        modifier = modifier
    ) {
        Column(
            modifier = Modifier.padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Icon(
                        imageVector = icon,
                        contentDescription = null,
                        modifier = Modifier.size(16.dp),
                        tint = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Text(
                        text = label,
                        style = MaterialTheme.typography.titleSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
                Text(
                    text = "$percent%",
                    style = tabularTextStyle(MaterialTheme.typography.titleSmall),
                    fontWeight = FontWeight.Bold,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }

            Row(
                verticalAlignment = Alignment.Bottom,
                horizontalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                Text(
                    text = String.format(Locale.US, "%.1f", speedMBps),
                    style = tabularTextStyle(MaterialTheme.typography.headlineMedium),
                    fontWeight = FontWeight.ExtraBold,
                    color = if (speedMBps > 0.05) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant
                )
                Text(
                    text = "MB/s",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(bottom = 4.dp)
                )
            }

            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
    }
}

@Composable
private fun DetailMetricItem(
    label: String,
    value: String,
    modifier: Modifier = Modifier
) {
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(
            text = label,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant
        )
        Text(
            text = value,
            style = tabularTextStyle(MaterialTheme.typography.titleSmall),
            fontWeight = FontWeight.Bold
        )
    }
}

@Composable
private fun VerdictCanvas(
    item: HistoryItem,
    report: uniffi.turbotransfer_core.FfiBottleneckReport?,
    peerName: String,
    onDismiss: () -> Unit,
    onOpen: (() -> Unit)?,
    onShare: (() -> Unit)?,
    onViewBreakdown: () -> Unit
) {
    val cleanPeer = item.peerName.ifBlank { peerName }
    val insight = remember(report, cleanPeer) { BottleneckFormatter.summarize(report, cleanPeer) }
    val directionHeadline = if (item.isOutgoing) "Sent to $cleanPeer" else "Received from $cleanPeer"
    val elapsedSec = String.format(Locale.US, "%.0fs", item.durationMs / 1000.0)

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(18.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Surface(
                shape = CircleShape,
                color = MaterialTheme.colorScheme.tertiaryContainer
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Icon(
                        imageVector = Icons.Default.Check,
                        contentDescription = null,
                        modifier = Modifier.size(16.dp),
                        tint = MaterialTheme.colorScheme.onTertiaryContainer
                    )
                    Text(
                        text = "Verified",
                        style = MaterialTheme.typography.labelLarge,
                        fontWeight = FontWeight.Bold,
                        color = MaterialTheme.colorScheme.onTertiaryContainer
                    )
                }
            }

            Surface(
                onClick = onDismiss,
                shape = CircleShape,
                color = MaterialTheme.colorScheme.surfaceContainerHigh,
                modifier = Modifier.size(40.dp)
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Icon(
                        imageVector = Icons.Default.Close,
                        contentDescription = "Dismiss",
                        modifier = Modifier.size(20.dp),
                        tint = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
        }

        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(
                text = directionHeadline,
                fontSize = 34.sp,
                lineHeight = 38.sp,
                letterSpacing = (-0.5).sp,
                fontWeight = FontWeight.ExtraBold
            )
            Text(
                text = "${item.fileName} · ${item.formattedSize} in $elapsedSec",
                style = MaterialTheme.typography.bodyLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis
            )
        }

        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = String.format(Locale.US, "%.1f", item.avgSpeedMBps),
                    fontSize = 60.sp,
                    lineHeight = 64.sp,
                    letterSpacing = (-1.5).sp,
                    fontWeight = FontWeight.ExtraBold,
                    style = tabularTextStyle()
                )
                Text(
                    text = "MB/s avg",
                    style = MaterialTheme.typography.titleLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(bottom = 10.dp)
                )
            }
            if (item.wifiSpeedMBps > 0.01 || item.usbSpeedMBps > 0.01) {
                Text(
                    text = "5 GHz ${String.format(Locale.US, "%.1f", item.wifiSpeedMBps)} MB/s · USB ${String.format(Locale.US, "%.1f", item.usbSpeedMBps)} MB/s",
                    style = tabularTextStyle(MaterialTheme.typography.bodyLarge),
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }

        // Plain-English Transfer insight card (no borders)
        Surface(
            shape = TurboShapes.CardLarge,
            color = MaterialTheme.colorScheme.surfaceContainerLow,
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(
                modifier = Modifier.padding(22.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Text(
                    text = "Transfer insight",
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Text(
                    text = insight.headline,
                    style = MaterialTheme.typography.titleLarge,
                    fontWeight = FontWeight.Bold
                )
                Text(
                    text = insight.detail,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }

        // Actions
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            if (onOpen != null || onShare != null) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    if (onOpen != null) {
                        Button(
                            onClick = onOpen,
                            shape = CircleShape,
                            modifier = Modifier.weight(1f).height(52.dp)
                        ) {
                            Icon(Icons.AutoMirrored.Filled.OpenInNew, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(8.dp))
                            Text("Open file", fontWeight = FontWeight.Bold)
                        }
                    }
                    if (onShare != null) {
                        FilledTonalButton(
                            onClick = onShare,
                            shape = CircleShape,
                            modifier = Modifier.weight(1f).height(52.dp)
                        ) {
                            Icon(Icons.Default.Share, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(8.dp))
                            Text("Share", fontWeight = FontWeight.SemiBold)
                        }
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                FilledTonalButton(
                    onClick = onViewBreakdown,
                    shape = CircleShape,
                    modifier = Modifier.weight(1f).height(52.dp)
                ) {
                    Text("View breakdown", fontWeight = FontWeight.SemiBold)
                }
                FilledTonalButton(
                    onClick = onDismiss,
                    shape = CircleShape,
                    colors = ButtonDefaults.filledTonalButtonColors(
                        containerColor = MaterialTheme.colorScheme.surfaceContainerHigh
                    ),
                    modifier = Modifier.height(52.dp),
                    contentPadding = PaddingValues(horizontal = 24.dp)
                ) {
                    Text("Done", fontWeight = FontWeight.SemiBold)
                }
            }
        }
    }
}

@Preview(name = "Hub Idle", showBackground = true, widthDp = 390, heightDp = 760)
@Composable
private fun HubIdlePreview() {
    TurboTransferTheme(darkTheme = false) {
        Surface(modifier = Modifier.fillMaxSize().padding(16.dp)) {
            IdleSendCanvas(
                sendState = SendUiState(),
                receiveState = ReceiveUiState(),
                onSelectFiles = {},
                onSelectFolder = {},
                onReadyToReceive = {},
                onReturnToListening = {},
                onShowQr = {}
            )
        }
    }
}

@Preview(name = "Hub Queued", showBackground = true, widthDp = 390, heightDp = 760)
@Composable
private fun HubQueuedPreview() {
    TurboTransferTheme(darkTheme = false) {
        Surface(modifier = Modifier.fillMaxSize().padding(16.dp)) {
            QueuedSendCanvas(
                sendState = SendUiState(
                    transferQueue = listOf(
                        SelectedFileInfo(
                            path = "/sdcard/Download/demo_video.mp4",
                            displayName = "demo_video.mp4",
                            sizeBytes = 420_000_000L,
                            formattedSize = "400.5 MB",
                            category = FileCategory.VIDEO
                        ),
                        SelectedFileInfo(
                            path = "/sdcard/Download/archive.zip",
                            displayName = "archive.zip",
                            sizeBytes = 128_000_000L,
                            formattedSize = "122.1 MB",
                            category = FileCategory.ARCHIVE
                        )
                    )
                ),
                receiveState = ReceiveUiState(),
                onAddFiles = {},
                onAddFolder = {},
                onClear = {},
                onRemoveFile = {},
                onSend = {},
                onReadyToReceive = {},
                onReturnToListening = {},
                onShowQr = {}
            )
        }
    }
}

@Preview(name = "Hub Receive Listening", showBackground = true, widthDp = 390, heightDp = 760)
@Composable
private fun HubReceiveListeningPreview() {
    TurboTransferTheme(darkTheme = false) {
        Surface(modifier = Modifier.fillMaxSize().padding(16.dp)) {
            ReceiveListeningCanvas(
                receiveState = ReceiveUiState(
                    isListening = true,
                    destDir = "/storage/emulated/0/Download/TurboTransfer",
                    usbAvailable = true,
                    detectedIps = listOf("192.168.1.42")
                ),
                onChangeFolder = {},
                onShowQr = {},
                onStop = {},
                onSendInstead = {}
            )
        }
    }
}

@Preview(name = "Hub Active Transfer", showBackground = true, widthDp = 390, heightDp = 760)
@Composable
private fun HubActiveTransferPreview() {
    TurboTransferTheme(darkTheme = false) {
        Surface(modifier = Modifier.fillMaxSize().padding(16.dp)) {
            ActiveTransferCanvas(
                progress = TransferProgressInfo(
                    transferId = "preview-1",
                    fileName = "demo_video.mp4",
                    bytesTransferred = 240_000_000L,
                    fileSize = 420_000_000L,
                    percent = 57.1,
                    aggregateSpeedMBps = 186.4,
                    usbSpeedMBps = 112.2,
                    wifiSpeedMBps = 74.2,
                    etaSeconds = 1L,
                    usbBytesTransferred = 144_000_000L,
                    wifiBytesTransferred = 96_000_000L,
                    status = TransferStatus.IN_PROGRESS
                ),
                transferState = TransferUiState(
                    activeSession = TransferSession(
                        transferId = "preview-1",
                        fileName = "demo_video.mp4",
                        fileSize = 420_000_000L,
                        formattedSize = "400.5 MB",
                        filePath = "/sdcard/Download/demo_video.mp4",
                        isOutgoing = true
                    ),
                    peerName = "Linux Laptop"
                ),
                isReceiveYieldedOrArmed = false,
                isUsbPeerConnected = true,
                onPause = {},
                onResume = {},
                onCancel = {}
            )
        }
    }
}

@Preview(name = "Hub Verdict", showBackground = true, widthDp = 390, heightDp = 760)
@Composable
private fun HubVerdictPreview() {
    TurboTransferTheme(darkTheme = false) {
        Surface(modifier = Modifier.fillMaxSize().padding(16.dp)) {
            VerdictCanvas(
                item = HistoryItem(
                    id = "hist-1",
                    fileName = "demo_video.mp4",
                    fileSize = 420_000_000L,
                    formattedSize = "400.5 MB",
                    filePath = "/sdcard/Download/demo_video.mp4",
                    isOutgoing = false,
                    timestamp = 1_700_000_000_000L,
                    formattedDate = "Just now",
                    durationMs = 2300L,
                    avgSpeedMBps = 182.6,
                    peakSpeedMBps = 204.0,
                    usbSpeedMBps = 110.4,
                    wifiSpeedMBps = 72.2,
                    peerName = "Linux Laptop",
                    status = "Completed"
                ),
                report = null,
                peerName = "Linux Laptop",
                onDismiss = {},
                onOpen = {},
                onShare = {},
                onViewBreakdown = {}
            )
        }
    }
}
