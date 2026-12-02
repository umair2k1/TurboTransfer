package com.turbotransfer.presentation.components

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.widget.Toast
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.*
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material.icons.automirrored.filled.OpenInNew
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.turbotransfer.UriUtils
import com.turbotransfer.domain.model.*
import com.turbotransfer.presentation.theme.TurboShapes
import uniffi.turbotransfer_core.FfiBottleneckReport
import uniffi.turbotransfer_core.FfiTransportPreference
import java.util.Locale
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

fun tabularTextStyle(base: TextStyle = TextStyle.Default): TextStyle =
    base.copy(fontFeatureSettings = "tnum")

/**
 * Option A signature multipath gauge: a continuous 20dp rounded pill bar using pure M3
 * `primary` (dominant lane) and `primaryContainer` (secondary lane) touching edge-to-edge.
 * Collapses smoothly to one continuous solid fill on single-lane failover.
 */
@Composable
fun BondedProgressBar(
    percent: Double,
    usbShareFraction: Float,
    wifiShareFraction: Float,
    modifier: Modifier = Modifier
) {
    val progress = (percent / 100.0).toFloat().coerceIn(0f, 1f)
    val animatedProgress = animateFloatAsState(
        targetValue = progress,
        animationSpec = tween(durationMillis = 220, easing = FastOutSlowInEasing),
        label = "bondedProgress"
    )
    val animatedUsbShare = animateFloatAsState(
        targetValue = usbShareFraction.coerceIn(0f, 1f),
        animationSpec = tween(durationMillis = 360, easing = FastOutSlowInEasing),
        label = "usbShare"
    )
    val animatedWifiShare = animateFloatAsState(
        targetValue = wifiShareFraction.coerceIn(0f, 1f),
        animationSpec = tween(durationMillis = 360, easing = FastOutSlowInEasing),
        label = "wifiShare"
    )

    val trackColor = MaterialTheme.colorScheme.surfaceContainerHighest
    val primaryFill = MaterialTheme.colorScheme.primary
    val secondaryFill = MaterialTheme.colorScheme.primaryContainer
    val fillClipPath = remember { Path() }

    Canvas(
        modifier = modifier
            .fillMaxWidth()
            .height(20.dp)
    ) {
        val corner = CornerRadius(size.height / 2f, size.height / 2f)
        drawRoundRect(
            color = trackColor,
            cornerRadius = corner
        )

        val currentProgress = animatedProgress.value
        if (currentProgress <= 0.005f) return@Canvas

        val fillWidth = (size.width * currentProgress.coerceAtLeast(0.03f)).coerceAtMost(size.width)
        fillClipPath.reset()
        fillClipPath.addRoundRect(
            RoundRect(
                left = 0f,
                top = 0f,
                right = fillWidth,
                bottom = size.height,
                cornerRadius = corner
            )
        )
        clipPath(fillClipPath) {
            val wShare = animatedWifiShare.value
            val uShare = animatedUsbShare.value
            val totalShare = (wShare + uShare).coerceAtLeast(0.001f)
            val wRatio = (wShare / totalShare).coerceIn(0f, 1f)
            val uRatio = (uShare / totalShare).coerceIn(0f, 1f)
            val wWidth = if (wRatio > 0.02f) fillWidth * wRatio else 0f

            if (wWidth > 0f) {
                drawRect(
                    color = primaryFill,
                    topLeft = Offset.Zero,
                    size = Size(wWidth, size.height)
                )
            }
            if (uRatio > 0.02f) {
                val uColor = if (wRatio <= 0.02f) primaryFill else secondaryFill
                drawRect(
                    color = uColor,
                    topLeft = Offset(wWidth, 0f),
                    size = Size((fillWidth - wWidth).coerceAtLeast(0f), size.height)
                )
            }
        }
    }
}

/**
 * Google Recorder-inspired scalloped M3 Expressive emblem for active Receive Listening state.
 */
@Composable
fun UndulatingListeningEmblem(
    modifier: Modifier = Modifier.size(104.dp)
) {
    val infiniteTransition = rememberInfiniteTransition(label = "listenEmblem")
    val rotationDeg = infiniteTransition.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 16000, easing = LinearEasing),
            repeatMode = RepeatMode.Restart
        ),
        label = "rotation"
    )
    val pulse = infiniteTransition.animateFloat(
        initialValue = 0.94f,
        targetValue = 1.05f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 2200, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "pulse"
    )

    val fillColor = MaterialTheme.colorScheme.primary
    val iconTint = MaterialTheme.colorScheme.onPrimary

    Box(modifier = modifier, contentAlignment = Alignment.Center) {
        Spacer(
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer {
                    rotationZ = rotationDeg.value
                    val scale = pulse.value
                    scaleX = scale
                    scaleY = scale
                }
                .drawWithCache {
                    val cx = size.width / 2f
                    val cy = size.height / 2f
                    val baseR = (size.minDimension / 2f) * 0.86f
                    val amp = 0.095f
                    val lobes = 9
                    val steps = 96
                    val path = Path()

                    for (i in 0..steps) {
                        val theta = (2f * PI.toFloat() * i) / steps
                        val r = baseR * (1f + amp * cos(lobes * theta))
                        val x = cx + r * cos(theta)
                        val y = cy + r * sin(theta)
                        if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
                    }
                    path.close()
                    onDrawBehind {
                        drawPath(path = path, color = fillColor)
                    }
                }
        )
        Icon(
            imageVector = Icons.Default.WifiTethering,
            contentDescription = "Listening",
            tint = iconTint,
            modifier = Modifier.size(34.dp)
        )
    }
}

/**
 * Shared 4-stage pipeline diagnostic bars (`Read`, `Verify`, `Links`, `Write`) used across
 * Verdict Breakdown Sheet and Activity Row Details.
 */
@Composable
fun PipelineBreakdownRows(
    stages: List<PipelineStageUi>,
    modifier: Modifier = Modifier
) {
    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        stages.forEach { stage ->
            val fillColor = if (stage.isBottleneck) {
                MaterialTheme.colorScheme.error
            } else {
                MaterialTheme.colorScheme.tertiary
            }
            val labelColor = if (stage.isBottleneck) {
                MaterialTheme.colorScheme.error
            } else {
                MaterialTheme.colorScheme.onSurface
            }

            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = if (stage.isBottleneck) "${stage.label} · Bottleneck" else stage.label,
                        style = MaterialTheme.typography.bodyMedium,
                        fontWeight = if (stage.isBottleneck) FontWeight.Bold else FontWeight.Medium,
                        color = labelColor
                    )
                    Text(
                        text = if (stage.speedMBps > 0.05) {
                            String.format(Locale.US, "%.0f MB/s", stage.speedMBps)
                        } else {
                            "—"
                        },
                        style = tabularTextStyle(MaterialTheme.typography.bodyMedium),
                        fontWeight = FontWeight.Bold,
                        color = labelColor
                    )
                }

                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(12.dp)
                        .clip(CircleShape)
                        .background(MaterialTheme.colorScheme.surfaceContainerHighest)
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxHeight()
                            .fillMaxWidth(stage.fraction.coerceIn(0.08f, 1f))
                            .clip(CircleShape)
                            .background(fillColor)
                    )
                }
            }
        }
    }
}

/**
 * Unified Connection Sheet opened by tapping the Hub's top topology sentence.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ConnectionSheet(
    discoveredReceiver: DiscoveredReceiverInfo?,
    transportPref: FfiTransportPreference,
    customAddress: String,
    hotspotState: HotspotStateInfo,
    isCalibrated: Boolean,
    onSelectTransport: (FfiTransportPreference) -> Unit,
    onCustomAddressChange: (String) -> Unit,
    onToggleHotspot: () -> Unit,
    onShowQr: () -> Unit,
    onDismiss: () -> Unit
) {
    val context = LocalContext.current
    var addressInput by remember(customAddress) { mutableStateOf(customAddress) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
        shape = RoundedCornerShape(topStart = 32.dp, topEnd = 32.dp),
        dragHandle = { BottomSheetDefaults.DragHandle() }
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 24.dp)
                .padding(bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(20.dp)
        ) {
            // Peer Hero Summary
            Surface(
                shape = TurboShapes.CardLarge,
                color = MaterialTheme.colorScheme.surfaceContainerHigh,
                modifier = Modifier.fillMaxWidth()
            ) {
                Row(
                    modifier = Modifier.padding(20.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(16.dp)
                ) {
                    Surface(
                        shape = CircleShape,
                        color = if (discoveredReceiver != null) {
                            MaterialTheme.colorScheme.primaryContainer
                        } else {
                            MaterialTheme.colorScheme.surfaceContainerHighest
                        },
                        modifier = Modifier.size(48.dp)
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                imageVector = if (discoveredReceiver != null) Icons.Default.Computer else Icons.Default.WifiFind,
                                contentDescription = null,
                                tint = if (discoveredReceiver != null) {
                                    MaterialTheme.colorScheme.onPrimaryContainer
                                } else {
                                    MaterialTheme.colorScheme.onSurfaceVariant
                                }
                            )
                        }
                    }

                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(
                            text = discoveredReceiver?.displayName ?: "Looking for a device",
                            style = MaterialTheme.typography.titleLarge,
                            fontWeight = FontWeight.Bold
                        )
                        val subtitle = when {
                            discoveredReceiver == null -> "Connect USB cable or join the same 5 GHz Wi-Fi"
                            isCalibrated -> "${discoveredReceiver.transport} · Tuned for ${discoveredReceiver.displayName}"
                            else -> discoveredReceiver.transport
                        }
                        Text(
                            text = subtitle,
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            }

            // Transport Mode Selector
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    text = "Connection mode",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold
                )
                val modes = listOf(
                    Triple(FfiTransportPreference.AUTOMATIC, "Automatic", "Uses every fast link available"),
                    Triple(FfiTransportPreference.COMBINED, "USB + 5 GHz", "Splits chunks across both paths"),
                    Triple(FfiTransportPreference.USB_ONLY, "USB only", "Wired ADB tunnel only"),
                    Triple(FfiTransportPreference.WIFI_DIRECT_ONLY, "5 GHz Wi-Fi only", "Wireless link only")
                )
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    modes.forEach { (pref, title, subtitle) ->
                        val selected = transportPref == pref
                        Surface(
                            onClick = { onSelectTransport(pref) },
                            shape = TurboShapes.RowPill,
                            color = if (selected) {
                                MaterialTheme.colorScheme.primaryContainer
                            } else {
                                MaterialTheme.colorScheme.surfaceContainerHigh
                            },
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 18.dp, vertical = 14.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = title,
                                        style = MaterialTheme.typography.titleSmall,
                                        fontWeight = FontWeight.Bold,
                                        color = if (selected) {
                                            MaterialTheme.colorScheme.onPrimaryContainer
                                        } else {
                                            MaterialTheme.colorScheme.onSurface
                                        }
                                    )
                                    Text(
                                        text = subtitle,
                                        style = MaterialTheme.typography.bodySmall,
                                        color = if (selected) {
                                            MaterialTheme.colorScheme.onPrimaryContainer.copy(alpha = 0.8f)
                                        } else {
                                            MaterialTheme.colorScheme.onSurfaceVariant
                                        }
                                    )
                                }
                                if (selected) {
                                    Icon(
                                        imageVector = Icons.Default.CheckCircle,
                                        contentDescription = "Selected",
                                        tint = MaterialTheme.colorScheme.onPrimaryContainer
                                    )
                                }
                            }
                        }
                    }
                }
            }

            // 5 GHz Hotspot Card
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    text = "5 GHz Hotspot",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold
                )
                Surface(
                    shape = TurboShapes.TileMedium,
                    color = MaterialTheme.colorScheme.surfaceContainerHigh,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.padding(18.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = if (hotspotState.isActive) "Hotspot active" else "Hotspot off",
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.Bold
                                )
                                Text(
                                    text = hotspotState.credentials?.let { "${it.ssid} · ${it.band}" }
                                        ?: "Starts automatically when listening, or toggle manually",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                            Switch(
                                checked = hotspotState.isActive,
                                onCheckedChange = { onToggleHotspot() }
                            )
                        }

                        val creds = hotspotState.credentials
                        if (hotspotState.isActive && creds != null) {
                            Surface(
                                shape = TurboShapes.RowPill,
                                color = MaterialTheme.colorScheme.surfaceContainerLow,
                                modifier = Modifier.fillMaxWidth()
                            ) {
                                Row(
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = "Passphrase: ${creds.passphrase}",
                                            style = tabularTextStyle(MaterialTheme.typography.bodyMedium),
                                            fontWeight = FontWeight.Medium
                                        )
                                    }
                                    FilledTonalButton(
                                        onClick = {
                                            onDismiss()
                                            onShowQr()
                                        },
                                        shape = CircleShape
                                    ) {
                                        Icon(Icons.Default.QrCode, contentDescription = null, modifier = Modifier.size(16.dp))
                                        Spacer(Modifier.width(6.dp))
                                        Text("Show QR")
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Manual IP Override & Desktop CLI Snippet
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    text = "Direct address & CLI",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold
                )
                Surface(
                    shape = TurboShapes.TileMedium,
                    color = MaterialTheme.colorScheme.surfaceContainerHigh,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.padding(18.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            TextField(
                                value = addressInput,
                                onValueChange = {
                                    addressInput = it
                                    onCustomAddressChange(it)
                                },
                                label = { Text("Target IP:Port") },
                                placeholder = { Text("192.168.43.1:9876") },
                                singleLine = true,
                                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                                modifier = Modifier.weight(1f),
                                shape = RoundedCornerShape(16.dp),
                                colors = TextFieldDefaults.colors(
                                    focusedContainerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                                    unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                                    focusedIndicatorColor = androidx.compose.ui.graphics.Color.Transparent,
                                    unfocusedIndicatorColor = androidx.compose.ui.graphics.Color.Transparent
                                )
                            )
                        }

                        val targetHint = addressInput.ifBlank { discoveredReceiver?.address ?: "127.0.0.1:9876" }
                        val cliCommand = "turbotransfer-cli send <file> --address $targetHint"
                        Surface(
                            onClick = {
                                val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                                clipboard.setPrimaryClip(ClipData.newPlainText("CLI command", cliCommand))
                                Toast.makeText(context, "CLI command copied", Toast.LENGTH_SHORT).show()
                            },
                            shape = TurboShapes.RowPill,
                            color = MaterialTheme.colorScheme.surfaceContainerLow,
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Text(
                                    text = cliCommand,
                                    style = MaterialTheme.typography.bodySmall,
                                    fontFamily = FontFamily.Monospace,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f)
                                )
                                Icon(
                                    imageVector = Icons.Default.ContentCopy,
                                    contentDescription = "Copy CLI command",
                                    modifier = Modifier.size(16.dp),
                                    tint = MaterialTheme.colorScheme.primary
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

/**
 * Pure M3 Expressive Bottom Sheet displaying full transfer verdict, 4-stage pipeline breakdown,
 * Tune deep-link, Engine logs viewer, Open/Share, and Delete actions.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun VerdictBreakdownSheet(
    item: HistoryItem,
    report: FfiBottleneckReport?,
    isLoadingReport: Boolean,
    onDismiss: () -> Unit,
    onOpen: (() -> Unit)?,
    onShare: (() -> Unit)?,
    onNavigateToTune: (() -> Unit)?,
    onDelete: (() -> Unit)?
) {
    val context = LocalContext.current
    var showLogs by remember { mutableStateOf(false) }
    var isFullScreenLogs by remember { mutableStateOf(false) }
    val logContent = remember(item.id, showLogs) {
        if (showLogs) loadTransferLogs(context, item.id, item) else ""
    }

    if (isFullScreenLogs) {
        TransferLogViewerFullScreenDialog(
            item = item,
            logContent = logContent,
            onDismiss = { isFullScreenLogs = false }
        )
    }

    val peerLabel = item.peerName.ifBlank { "peer" }
    val insight = remember(report, peerLabel) { BottleneckFormatter.summarize(report, peerLabel) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
        shape = RoundedCornerShape(topStart = 32.dp, topEnd = 32.dp),
        dragHandle = { BottomSheetDefaults.DragHandle() }
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 24.dp)
                .padding(bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(18.dp)
        ) {
            if (showLogs) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = "Engine logs",
                        style = MaterialTheme.typography.headlineSmall,
                        fontWeight = FontWeight.Bold
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        IconButton(onClick = { copyLogsToClipboard(context, logContent) }) {
                            Icon(Icons.Default.ContentCopy, contentDescription = "Copy logs")
                        }
                        IconButton(onClick = { isFullScreenLogs = true }) {
                            Icon(Icons.Default.Fullscreen, contentDescription = "Fullscreen logs")
                        }
                    }
                }

                Surface(
                    shape = TurboShapes.TileMedium,
                    color = MaterialTheme.colorScheme.surfaceContainerHighest,
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 240.dp, max = 380.dp)
                ) {
                    SelectionContainer {
                        Box(
                            modifier = Modifier
                                .fillMaxSize()
                                .verticalScroll(rememberScrollState())
                                .horizontalScroll(rememberScrollState())
                                .padding(16.dp)
                        ) {
                            Text(
                                text = logContent.ifBlank { "No logs recorded for this transfer." },
                                fontFamily = FontFamily.Monospace,
                                fontSize = 11.sp,
                                lineHeight = 16.sp,
                                color = MaterialTheme.colorScheme.onSurface
                            )
                        }
                    }
                }

                FilledTonalButton(
                    onClick = { showLogs = false },
                    shape = CircleShape,
                    modifier = Modifier.fillMaxWidth().height(50.dp)
                ) {
                    Text("Back to breakdown", fontWeight = FontWeight.SemiBold)
                }
            } else {
                // Header
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Surface(
                        shape = CircleShape,
                        color = MaterialTheme.colorScheme.tertiaryContainer
                    ) {
                        Text(
                            text = if (item.status == "Completed") "Verified" else item.status,
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = FontWeight.Bold,
                            color = MaterialTheme.colorScheme.onTertiaryContainer,
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 5.dp)
                        )
                    }
                    Text(
                        text = item.fileName,
                        style = MaterialTheme.typography.headlineSmall,
                        fontWeight = FontWeight.Bold,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis
                    )
                    val direction = if (item.isOutgoing) "Sent to $peerLabel" else "Received from $peerLabel"
                    val elapsedSec = String.format(Locale.US, "%.1fs", item.durationMs / 1000.0)
                    Text(
                        text = "$direction · ${item.formattedSize} · $elapsedSec",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                // Speed summary tiles
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    Surface(
                        shape = TurboShapes.TileMedium,
                        color = MaterialTheme.colorScheme.surfaceContainerHigh,
                        modifier = Modifier.weight(1f)
                    ) {
                        Column(modifier = Modifier.padding(16.dp)) {
                            Text(
                                text = "Average speed",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            Text(
                                text = String.format(Locale.US, "%.1f MB/s", item.avgSpeedMBps),
                                style = tabularTextStyle(MaterialTheme.typography.headlineSmall),
                                fontWeight = FontWeight.ExtraBold
                            )
                        }
                    }
                    Surface(
                        shape = TurboShapes.TileMedium,
                        color = MaterialTheme.colorScheme.surfaceContainerHigh,
                        modifier = Modifier.weight(1f)
                    ) {
                        Column(modifier = Modifier.padding(16.dp)) {
                            Text(
                                text = "Peak speed",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            Text(
                                text = String.format(Locale.US, "%.1f MB/s", item.peakSpeedMBps),
                                style = tabularTextStyle(MaterialTheme.typography.headlineSmall),
                                fontWeight = FontWeight.ExtraBold
                            )
                        }
                    }
                }

                if (item.usbSpeedMBps > 0.01 || item.wifiSpeedMBps > 0.01) {
                    Surface(
                        shape = TurboShapes.RowPill,
                        color = MaterialTheme.colorScheme.surfaceContainerHigh,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 18.dp, vertical = 14.dp),
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text(
                                text = "Link split",
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            Text(
                                text = "5 GHz ${String.format(Locale.US, "%.1f", item.wifiSpeedMBps)} · USB ${String.format(Locale.US, "%.1f", item.usbSpeedMBps)} MB/s",
                                style = tabularTextStyle(MaterialTheme.typography.bodyMedium),
                                fontWeight = FontWeight.SemiBold
                            )
                        }
                    }
                }

                // 4-Stage Pipeline Breakdown
                Surface(
                    shape = TurboShapes.CardLarge,
                    color = MaterialTheme.colorScheme.surfaceContainerHigh,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.padding(20.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp)
                    ) {
                        Text(
                            text = if (report != null) insight.headline else (item.bottleneckSummary.ifBlank { "Transfer insight" }),
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.Bold
                        )
                        if (isLoadingReport) {
                            LinearProgressIndicator(modifier = Modifier.fillMaxWidth().clip(CircleShape))
                        } else if (insight.stages.isNotEmpty()) {
                            Text(
                                text = insight.detail,
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            PipelineBreakdownRows(stages = insight.stages)
                        } else {
                            Text(
                                text = "Detailed pipeline metrics are recorded for active and recent sessions.",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }

                        if (insight.suggestTune && onNavigateToTune != null) {
                            FilledTonalButton(
                                onClick = {
                                    onDismiss()
                                    onNavigateToTune()
                                },
                                shape = CircleShape
                            ) {
                                Text("Tune for $peerLabel")
                                Spacer(Modifier.width(6.dp))
                                Icon(Icons.AutoMirrored.Filled.ArrowForward, contentDescription = null, modifier = Modifier.size(16.dp))
                            }
                        }
                    }
                }

                // Actions row
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    if (onOpen != null) {
                        Button(
                            onClick = onOpen,
                            shape = CircleShape,
                            modifier = Modifier.weight(1f).height(50.dp)
                        ) {
                            Text("Open", fontWeight = FontWeight.Bold)
                        }
                    }
                    if (onShare != null) {
                        FilledTonalButton(
                            onClick = onShare,
                            shape = CircleShape,
                            modifier = Modifier.weight(1f).height(50.dp)
                        ) {
                            Text("Share", fontWeight = FontWeight.SemiBold)
                        }
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    FilledTonalButton(
                        onClick = { showLogs = true },
                        shape = CircleShape,
                        modifier = Modifier.weight(1f).height(48.dp)
                    ) {
                        Icon(Icons.Default.Terminal, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Engine logs")
                    }
                    if (onDelete != null) {
                        FilledTonalButton(
                            onClick = onDelete,
                            shape = CircleShape,
                            colors = ButtonDefaults.filledTonalButtonColors(
                                containerColor = MaterialTheme.colorScheme.errorContainer,
                                contentColor = MaterialTheme.colorScheme.onErrorContainer
                            ),
                            modifier = Modifier.height(48.dp)
                        ) {
                            Icon(Icons.Default.DeleteOutline, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(6.dp))
                            Text("Delete")
                        }
                    }
                }
            }
        }
    }
}

/**
 * Calm floating `Listening · QR` pill rendered above the bottom bar on non-Hub tabs
 * whenever Receive mode is armed.
 */
@Composable
fun ListeningFloatingPill(
    visible: Boolean,
    hasHotspotQr: Boolean,
    isYieldedForTx: Boolean,
    onClickListening: () -> Unit,
    onClickQr: () -> Unit,
    modifier: Modifier = Modifier
) {
    AnimatedVisibility(
        visible = visible,
        enter = slideInVertically(initialOffsetY = { it }) + fadeIn(),
        exit = slideOutVertically(targetOffsetY = { it }) + fadeOut(),
        modifier = modifier
    ) {
        Surface(
            shape = CircleShape,
            color = MaterialTheme.colorScheme.surfaceContainerHigh,
            tonalElevation = 4.dp,
            modifier = Modifier.padding(bottom = 8.dp)
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 8.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Row(
                    modifier = Modifier
                        .clip(CircleShape)
                        .clickable(onClick = onClickListening)
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Icon(
                        imageVector = Icons.Default.WifiTethering,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.primary,
                        modifier = Modifier.size(16.dp)
                    )
                    Text(
                        text = if (isYieldedForTx) "Receive paused" else "Listening",
                        style = MaterialTheme.typography.labelLarge,
                        fontWeight = FontWeight.SemiBold,
                        color = MaterialTheme.colorScheme.onSurface
                    )
                }

                if (hasHotspotQr) {
                    Surface(
                        onClick = onClickQr,
                        shape = CircleShape,
                        color = MaterialTheme.colorScheme.primary,
                        contentColor = MaterialTheme.colorScheme.onPrimary
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Icon(Icons.Default.QrCode, contentDescription = null, modifier = Modifier.size(14.dp))
                            Text(
                                text = "QR",
                                style = MaterialTheme.typography.labelMedium,
                                fontWeight = FontWeight.Bold
                            )
                        }
                    }
                }
            }
        }
    }
}

/**
 * Option A borderless tonal transfer bar floating cleanly above the nav bar when on Activity/Tune/Settings.
 */
@Composable
fun OptionATransferMiniBar(
    progress: TransferProgressInfo?,
    peerName: String,
    isOutgoing: Boolean,
    visible: Boolean,
    onExpand: () -> Unit,
    modifier: Modifier = Modifier
) {
    AnimatedVisibility(
        visible = visible && progress != null &&
            (progress.status == TransferStatus.IN_PROGRESS || progress.status == TransferStatus.PAUSED),
        enter = slideInVertically(initialOffsetY = { it }) + fadeIn(),
        exit = slideOutVertically(targetOffsetY = { it }) + fadeOut(),
        modifier = modifier
    ) {
        if (progress != null) {
            val pct = progress.percent.toInt().coerceIn(0, 100)
            val prefix = if (isOutgoing) "Sending to" else "Receiving from"
            val label = if (progress.status == TransferStatus.PAUSED) "Paused · $pct%" else "$prefix $peerName · $pct%"

            Surface(
                onClick = onExpand,
                shape = CircleShape,
                color = MaterialTheme.colorScheme.primaryContainer,
                contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 20.dp, vertical = 6.dp)
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp, vertical = 14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = label,
                        style = tabularTextStyle(MaterialTheme.typography.bodyMedium),
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f)
                    )
                    Spacer(Modifier.width(12.dp))
                    Text(
                        text = String.format(Locale.US, "%.1f MB/s", progress.aggregateSpeedMBps),
                        style = tabularTextStyle(MaterialTheme.typography.bodyMedium),
                        fontWeight = FontWeight.Bold
                    )
                }
            }
        }
    }
}
