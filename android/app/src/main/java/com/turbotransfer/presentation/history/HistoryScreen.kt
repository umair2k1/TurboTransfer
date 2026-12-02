package com.turbotransfer.presentation.history

import android.widget.Toast
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.turbotransfer.UriUtils
import com.turbotransfer.domain.model.HistoryItem
import com.turbotransfer.presentation.components.VerdictBreakdownSheet
import com.turbotransfer.presentation.components.tabularTextStyle
import com.turbotransfer.presentation.theme.TurboShapes
import uniffi.turbotransfer_core.FfiTransferSummary
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

@Composable
fun HistoryScreen(
    viewModel: HistoryViewModel = hiltViewModel(),
    onNavigateToHub: () -> Unit = {},
    onNavigateToTune: () -> Unit = {}
) {
    val uiState by viewModel.uiState.collectAsStateWithLifecycle()
    val context = LocalContext.current

    var searchQuery by remember { mutableStateOf("") }
    var selectedFilterIndex by remember { mutableIntStateOf(0) }
    var selectedDetailItem by remember { mutableStateOf<HistoryItem?>(null) }

    LaunchedEffect(Unit) {
        viewModel.refreshPausedTransfers()
    }

    LaunchedEffect(uiState.userMessage) {
        uiState.userMessage?.let { msg ->
            Toast.makeText(context, msg, Toast.LENGTH_SHORT).show()
            viewModel.clearUserMessage()
        }
    }

    val totalTransferredBytes = remember(uiState.historyList) {
        uiState.historyList.sumOf { it.fileSize }
    }
    val allTimePeakSpeed = remember(uiState.historyList) {
        uiState.historyList.maxOfOrNull { maxOf(it.peakSpeedMBps, it.avgSpeedMBps) } ?: 0.0
    }

    val filteredList = remember(uiState.historyList, searchQuery, selectedFilterIndex) {
        uiState.historyList.filter { item ->
            val matchesFilter = when (selectedFilterIndex) {
                1 -> item.isOutgoing
                2 -> !item.isOutgoing
                else -> true
            }
            val matchesSearch = if (searchQuery.isBlank()) true else {
                item.fileName.contains(searchQuery.trim(), ignoreCase = true) ||
                    item.peerName.contains(searchQuery.trim(), ignoreCase = true)
            }
            matchesFilter && matchesSearch
        }
    }

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
        contentPadding = PaddingValues(top = 18.dp, bottom = 104.dp)
    ) {
        // Editorial Header
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "Activity",
                    fontSize = 34.sp,
                    letterSpacing = (-0.5).sp,
                    fontWeight = FontWeight.ExtraBold
                )
                if (uiState.historyList.isNotEmpty()) {
                    TextButton(onClick = { viewModel.setShowClearDialog(true) }) {
                        Text("Clear", fontWeight = FontWeight.SemiBold)
                    }
                }
            }
        }

        // Resumable Paused Transfers
        if (uiState.pausedTransfers.isNotEmpty()) {
            item {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text(
                        text = "Paused transfers",
                        style = MaterialTheme.typography.labelLarge,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    uiState.pausedTransfers.forEach { paused ->
                        PausedTransferCard(
                            summary = paused,
                            onResume = { viewModel.resumePausedTransfer(paused.transferId, onNavigateToHub) },
                            onDiscard = { viewModel.discardPausedTransfer(paused.transferId) }
                        )
                    }
                }
            }
        }

        // Totals Row
        if (uiState.historyList.isNotEmpty()) {
            item {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    Surface(
                        shape = TurboShapes.CardLarge,
                        color = MaterialTheme.colorScheme.surfaceContainerLow,
                        modifier = Modifier.weight(1f)
                    ) {
                        Column(
                            modifier = Modifier.padding(18.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Text(
                                text = "Total moved",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            Text(
                                text = UriUtils.formatFileSize(totalTransferredBytes),
                                style = tabularTextStyle(MaterialTheme.typography.headlineSmall),
                                fontWeight = FontWeight.ExtraBold
                            )
                        }
                    }

                    Surface(
                        shape = TurboShapes.CardLarge,
                        color = MaterialTheme.colorScheme.surfaceContainerLow,
                        modifier = Modifier.weight(1f)
                    ) {
                        Column(
                            modifier = Modifier.padding(18.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Text(
                                text = "Peak speed",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            Row(
                                verticalAlignment = Alignment.Bottom,
                                horizontalArrangement = Arrangement.spacedBy(4.dp)
                            ) {
                                Text(
                                    text = String.format(Locale.US, "%.1f", allTimePeakSpeed),
                                    style = tabularTextStyle(MaterialTheme.typography.headlineSmall),
                                    fontWeight = FontWeight.ExtraBold
                                )
                                Text(
                                    text = "MB/s",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.padding(bottom = 3.dp)
                                )
                            }
                        }
                    }
                }
            }

            // Borderless Search & Filter Pills
            item {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    TextField(
                        value = searchQuery,
                        onValueChange = { searchQuery = it },
                        placeholder = { Text("Search transfers") },
                        leadingIcon = {
                            Icon(Icons.Default.Search, contentDescription = null, modifier = Modifier.size(18.dp))
                        },
                        trailingIcon = if (searchQuery.isNotEmpty()) {
                            {
                                IconButton(onClick = { searchQuery = "" }) {
                                    Icon(Icons.Default.Close, contentDescription = "Clear search", modifier = Modifier.size(18.dp))
                                }
                            }
                        } else null,
                        singleLine = true,
                        shape = CircleShape,
                        colors = TextFieldDefaults.colors(
                            focusedContainerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                            unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                            focusedIndicatorColor = Color.Transparent,
                            unfocusedIndicatorColor = Color.Transparent
                        ),
                        modifier = Modifier.fillMaxWidth()
                    )

                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf("All", "Sent", "Received").forEachIndexed { idx, label ->
                            val selected = selectedFilterIndex == idx
                            Surface(
                                onClick = { selectedFilterIndex = idx },
                                shape = CircleShape,
                                color = if (selected) {
                                    MaterialTheme.colorScheme.primaryContainer
                                } else {
                                    MaterialTheme.colorScheme.surfaceContainerLow
                                }
                            ) {
                                Text(
                                    text = label,
                                    style = MaterialTheme.typography.labelLarge,
                                    fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                                    color = if (selected) {
                                        MaterialTheme.colorScheme.onPrimaryContainer
                                    } else {
                                        MaterialTheme.colorScheme.onSurfaceVariant
                                    },
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)
                                )
                            }
                        }
                    }
                }
            }
        }

        if (filteredList.isEmpty()) {
            item {
                Surface(
                    shape = TurboShapes.CardLarge,
                    color = MaterialTheme.colorScheme.surfaceContainerLow,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.padding(28.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Icon(
                            imageVector = Icons.Default.History,
                            contentDescription = null,
                            modifier = Modifier.size(32.dp),
                            tint = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                        Text(
                            text = if (uiState.historyList.isEmpty()) "No transfers yet" else "No matching transfers",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.Bold
                        )
                        Text(
                            text = "Completed files and hardware diagnostics appear here.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            }
        } else {
            items(filteredList, key = { it.id }) { item ->
                ActivityRowCard(
                    item = item,
                    onClick = {
                        selectedDetailItem = item
                        viewModel.loadBottleneckReport(item.id)
                    }
                )
            }
        }
    }

    val activeDetail = selectedDetailItem
    if (activeDetail != null) {
        val localFileExists = remember(activeDetail.filePath) {
            activeDetail.filePath.isNotBlank() && File(activeDetail.filePath).exists()
        }
        VerdictBreakdownSheet(
            item = activeDetail,
            report = uiState.selectedReport,
            isLoadingReport = uiState.isLoadingReport,
            onDismiss = {
                selectedDetailItem = null
                viewModel.clearSelectedReport()
            },
            onOpen = if (localFileExists) {
                { UriUtils.openFile(context, activeDetail.filePath) }
            } else null,
            onShare = if (localFileExists) {
                { UriUtils.shareFile(context, activeDetail.filePath) }
            } else null,
            onNavigateToTune = onNavigateToTune,
            onDelete = {
                viewModel.deleteRecord(activeDetail.id)
                selectedDetailItem = null
                viewModel.clearSelectedReport()
            }
        )
    }

    if (uiState.showClearDialog) {
        AlertDialog(
            onDismissRequest = { viewModel.setShowClearDialog(false) },
            title = { Text("Clear activity") },
            text = { Text("Remove all saved transfer records from history?") },
            confirmButton = {
                Button(
                    onClick = { viewModel.clearHistory() },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = MaterialTheme.colorScheme.errorContainer,
                        contentColor = MaterialTheme.colorScheme.onErrorContainer
                    )
                ) { Text("Clear") }
            },
            dismissButton = {
                TextButton(onClick = { viewModel.setShowClearDialog(false) }) { Text("Cancel") }
            }
        )
    }
}

@Composable
private fun PausedTransferCard(
    summary: FfiTransferSummary,
    onResume: () -> Unit,
    onDiscard: () -> Unit
) {
    Surface(
        shape = TurboShapes.CardLarge,
        color = MaterialTheme.colorScheme.primaryContainer,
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
                        text = summary.fileName,
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold,
                        color = MaterialTheme.colorScheme.onPrimaryContainer,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        text = UriUtils.formatFileSize(summary.fileSize.toLong()),
                        style = tabularTextStyle(MaterialTheme.typography.bodySmall),
                        color = MaterialTheme.colorScheme.onPrimaryContainer.copy(alpha = 0.8f)
                    )
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Button(
                    onClick = onResume,
                    shape = CircleShape,
                    modifier = Modifier.weight(1f)
                ) {
                    Text("Resume", fontWeight = FontWeight.Bold)
                }
                FilledTonalButton(
                    onClick = onDiscard,
                    shape = CircleShape,
                    colors = ButtonDefaults.filledTonalButtonColors(
                        containerColor = MaterialTheme.colorScheme.surfaceContainerHigh
                    )
                ) {
                    Text("Discard")
                }
            }
        }
    }
}

@Composable
private fun ActivityRowCard(
    item: HistoryItem,
    onClick: () -> Unit
) {
    val peer = item.peerName.ifBlank { "Nearby PC" }
    val dirLabel = if (item.isOutgoing) "Sent · $peer" else "Received · $peer"
    val timeLabel = remember(item.timestamp, item.formattedDate) {
        if (item.formattedDate.isNotBlank() && item.formattedDate != "Just now") {
            item.formattedDate
        } else {
            SimpleDateFormat("MMM d · h:mm a", Locale.getDefault()).format(Date(item.timestamp))
        }
    }
    val subtitleInsight = remember(item.bottleneckSummary, item.usbSpeedMBps, item.wifiSpeedMBps, item.status) {
        when {
            item.bottleneckSummary.isNotBlank() -> item.bottleneckSummary
            item.status != "Completed" -> "${item.status} · ${item.formattedSize}"
            item.usbSpeedMBps > 0.05 && item.wifiSpeedMBps > 0.05 -> "USB + 5 GHz · ${item.formattedSize}"
            item.wifiSpeedMBps > 0.05 -> "Transferred over 5 GHz only · ${item.formattedSize}"
            else -> item.formattedSize
        }
    }

    Surface(
        onClick = onClick,
        shape = TurboShapes.TileMedium,
        color = MaterialTheme.colorScheme.surfaceContainerLow,
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(
            modifier = Modifier.padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp)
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
                        imageVector = if (item.isOutgoing) Icons.Default.NorthEast else Icons.Default.SouthWest,
                        contentDescription = null,
                        modifier = Modifier.size(14.dp),
                        tint = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Text(
                        text = dirLabel,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
                Text(
                    text = timeLabel,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }

            Text(
                text = item.fileName,
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = subtitleInsight,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f)
                )
                Spacer(Modifier.width(12.dp))
                Text(
                    text = if (item.avgSpeedMBps > 0.05) {
                        String.format(Locale.US, "%.1f MB/s", item.avgSpeedMBps)
                    } else {
                        item.status
                    },
                    style = tabularTextStyle(MaterialTheme.typography.titleSmall),
                    fontWeight = FontWeight.Bold,
                    color = if (item.status == "Completed") MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.error
                )
            }
        }
    }
}
