package com.turbotransfer.presentation.tune

import android.widget.Toast
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.turbotransfer.presentation.components.tabularTextStyle
import com.turbotransfer.presentation.settings.SettingsViewModel
import com.turbotransfer.presentation.theme.TurboShapes
import uniffi.turbotransfer_core.FfiWindowPreset
import java.util.Locale

@Composable
fun TuneScreen(
    viewModel: SettingsViewModel = hiltViewModel()
) {
    val uiState by viewModel.uiState.collectAsStateWithLifecycle()
    val context = LocalContext.current
    var showTargetEditor by remember { mutableStateOf(false) }

    LaunchedEffect(uiState.userMessage) {
        uiState.userMessage?.let { msg ->
            Toast.makeText(context, msg, Toast.LENGTH_SHORT).show()
            viewModel.clearUserMessage()
        }
    }

    val peerLabel = uiState.peerName.ifBlank { "Nearby PC" }
    val saved = uiState.savedCalibration

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
        contentPadding = PaddingValues(top = 18.dp, bottom = 104.dp)
    ) {
        // Editorial Header
        item {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(
                    text = "Tune",
                    fontSize = 34.sp,
                    letterSpacing = (-0.5).sp,
                    fontWeight = FontWeight.ExtraBold
                )
                Text(
                    text = "Find your fastest USB and 5 GHz balance",
                    style = MaterialTheme.typography.bodyLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }

        // Saved Link Profile Card
        item {
            Surface(
                shape = TurboShapes.CardLarge,
                color = MaterialTheme.colorScheme.surfaceContainerLow,
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(22.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = "Saved link profile",
                                style = MaterialTheme.typography.labelLarge,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            Text(
                                text = if (saved != null) "Tuned for $peerLabel" else "Not tuned yet for $peerLabel",
                                style = MaterialTheme.typography.titleLarge,
                                fontWeight = FontWeight.Bold
                            )
                        }

                        if (saved != null) {
                            TextButton(onClick = { viewModel.clearSavedCalibration() }) {
                                Text("Reset", fontWeight = FontWeight.SemiBold)
                            }
                        }
                    }

                    if (saved != null) {
                        Row(
                            verticalAlignment = Alignment.Bottom,
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            Text(
                                text = String.format(Locale.US, "%.1f", saved.expectedSpeedMbps),
                                fontSize = 52.sp,
                                lineHeight = 56.sp,
                                letterSpacing = (-1.5).sp,
                                fontWeight = FontWeight.ExtraBold,
                                style = tabularTextStyle()
                            )
                            Text(
                                text = "MB/s",
                                style = MaterialTheme.typography.titleMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.padding(bottom = 8.dp)
                            )
                        }

                        val chunkText = saved.config.chunkSizeBytes?.let { bytes ->
                            val b = bytes.toInt()
                            val mib = b / (1024 * 1024)
                            if (mib >= 1) "$mib MiB" else "${b / 1024} KiB"
                        } ?: "Auto"
                        val windowText = when (saved.config.wifiWindowPreset) {
                            FfiWindowPreset.CONSERVATIVE -> "Calm"
                            FfiWindowPreset.BALANCED -> "Balanced"
                            FfiWindowPreset.AGGRESSIVE -> "Fast"
                            FfiWindowPreset.MAX -> "Max"
                            null -> "Auto"
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            ProfileStatTile(
                                label = "Wi-Fi lanes",
                                value = saved.config.wifiStreamCount?.toString() ?: "Auto",
                                modifier = Modifier.weight(1f)
                            )
                            ProfileStatTile(
                                label = "Chunk",
                                value = chunkText,
                                modifier = Modifier.weight(1f)
                            )
                            ProfileStatTile(
                                label = "Window",
                                value = windowText,
                                modifier = Modifier.weight(1f)
                            )
                        }
                    } else {
                        Text(
                            text = "Run a short hardware calibration once to remember optimal stream count and chunk sizes for this device pair.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            }
        }

        // Calibration Action Card
        item {
            Surface(
                shape = TurboShapes.CardLarge,
                color = MaterialTheme.colorScheme.surfaceContainerLow,
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(22.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp)
                ) {
                    Text(
                        text = "Link calibration",
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.Bold
                    )
                    Text(
                        text = "Runs quick sweeps across USB and 5 GHz routes to find the fastest balance for $peerLabel.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )

                    if (uiState.isCalibrating) {
                        val prog = uiState.calibrationProgress
                        val stepFraction = if (prog != null && prog.totalSteps > 0u) {
                            prog.currentStep.toFloat() / prog.totalSteps.toFloat()
                        } else {
                            0f
                        }

                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(
                                    text = prog?.stage ?: "Preparing sweep...",
                                    style = MaterialTheme.typography.bodyMedium,
                                    fontWeight = FontWeight.Medium
                                )
                                prog?.lastResultMbps?.let { spd ->
                                    Text(
                                        text = String.format(Locale.US, "%.1f MB/s", spd),
                                        style = tabularTextStyle(MaterialTheme.typography.titleSmall),
                                        fontWeight = FontWeight.Bold
                                    )
                                }
                            }
                            if (stepFraction > 0f) {
                                LinearProgressIndicator(
                                    progress = { stepFraction.coerceIn(0f, 1f) },
                                    modifier = Modifier.fillMaxWidth().height(10.dp).clip(CircleShape)
                                )
                            } else {
                                LinearProgressIndicator(
                                    modifier = Modifier.fillMaxWidth().height(10.dp).clip(CircleShape)
                                )
                            }
                            FilledTonalButton(
                                onClick = { viewModel.cancelCalibration() },
                                shape = CircleShape,
                                colors = ButtonDefaults.filledTonalButtonColors(
                                    containerColor = MaterialTheme.colorScheme.errorContainer,
                                    contentColor = MaterialTheme.colorScheme.onErrorContainer
                                ),
                                modifier = Modifier.fillMaxWidth().height(50.dp)
                            ) {
                                Text("Cancel calibration", fontWeight = FontWeight.SemiBold)
                            }
                        }
                    } else {
                        Button(
                            onClick = { viewModel.runCalibration() },
                            enabled = !uiState.isBenchmarking,
                            shape = CircleShape,
                            modifier = Modifier.fillMaxWidth().height(56.dp)
                        ) {
                            Text("Calibrate $peerLabel", fontWeight = FontWeight.Bold, fontSize = 16.sp)
                        }
                    }
                }
            }
        }

        // Ephemeral Speed Test Card
        item {
            Surface(
                shape = TurboShapes.CardLarge,
                color = MaterialTheme.colorScheme.surfaceContainerLow,
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(22.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "Speed test",
                                style = MaterialTheme.typography.titleLarge,
                                fontWeight = FontWeight.Bold
                            )
                            Text(
                                text = "250 MB test transfer · auto-cleaned",
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }

                        FilledTonalButton(
                            onClick = { viewModel.runBenchmark() },
                            enabled = !uiState.isBenchmarking && !uiState.isCalibrating,
                            shape = CircleShape
                        ) {
                            if (uiState.isBenchmarking) {
                                CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
                            } else {
                                Text("Run", fontWeight = FontWeight.Bold)
                            }
                        }
                    }

                    uiState.benchmarkResult?.let { bench ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            ProfileStatTile(
                                label = "Average",
                                value = String.format(Locale.US, "%.1f MB/s", bench.avgSpeedMbps),
                                modifier = Modifier.weight(1f)
                            )
                            ProfileStatTile(
                                label = "5 GHz",
                                value = String.format(Locale.US, "%.1f MB/s", bench.wifiAvgMbps),
                                modifier = Modifier.weight(1f)
                            )
                            ProfileStatTile(
                                label = "USB",
                                value = String.format(Locale.US, "%.1f MB/s", bench.usbAvgMbps),
                                modifier = Modifier.weight(1f)
                            )
                        }
                    }
                }
            }
        }

        // Quiet target override toggle if user wants custom endpoint calibration
        item {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                TextButton(onClick = { showTargetEditor = !showTargetEditor }) {
                    Text(if (showTargetEditor) "Hide custom target" else "Custom target address")
                }
                if (showTargetEditor) {
                    TextField(
                        value = uiState.targetAddress,
                        onValueChange = { viewModel.setTargetAddress(it) },
                        label = { Text("Target endpoints") },
                        singleLine = true,
                        shape = TurboShapes.RowPill,
                        colors = TextFieldDefaults.colors(
                            focusedContainerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                            unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                            focusedIndicatorColor = Color.Transparent,
                            unfocusedIndicatorColor = Color.Transparent
                        ),
                        modifier = Modifier.fillMaxWidth()
                    )
                }
            }
        }
    }
}

@Composable
private fun ProfileStatTile(
    label: String,
    value: String,
    modifier: Modifier = Modifier
) {
    Surface(
        shape = TurboShapes.TileMedium,
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
        modifier = modifier
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            Text(
                text = label,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            Text(
                text = value,
                style = tabularTextStyle(MaterialTheme.typography.titleMedium),
                fontWeight = FontWeight.ExtraBold
            )
        }
    }
}
