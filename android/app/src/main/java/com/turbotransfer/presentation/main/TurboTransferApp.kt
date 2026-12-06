package com.turbotransfer.presentation.main

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.turbotransfer.domain.model.TransferStatus
import com.turbotransfer.domain.model.toPlaceholderProgress
import com.turbotransfer.presentation.components.ListeningFloatingPill
import com.turbotransfer.presentation.components.OptionATransferMiniBar
import com.turbotransfer.presentation.components.QrCodeDialog
import com.turbotransfer.presentation.components.StoragePermissionDialog
import com.turbotransfer.presentation.components.StoragePermissionUtils
import com.turbotransfer.presentation.history.HistoryScreen
import com.turbotransfer.presentation.hub.HubScreen
import com.turbotransfer.presentation.settings.SettingsScreen
import com.turbotransfer.presentation.tune.TuneScreen

@Composable
fun TurboTransferApp(viewModel: MainViewModel = hiltViewModel()) {
    val selectedTab by viewModel.selectedTab.collectAsStateWithLifecycle()
    val showStoragePermissionDialog by viewModel.showStoragePermissionDialog.collectAsStateWithLifecycle()

    val lifecycleOwner = LocalLifecycleOwner.current
    val context = LocalContext.current

    val permissionsLauncher =
        rememberLauncherForActivityResult(
            contract = ActivityResultContracts.RequestMultiplePermissions()
        ) { permissions ->
            val allGranted = permissions.values.all { it }
            if (!allGranted) {
                Toast.makeText(
                    context,
                    "Permissions needed for full functionality",
                    Toast.LENGTH_SHORT
                ).show()
            }
        }

    LaunchedEffect(Unit) {
        val permissions = mutableListOf(
            Manifest.permission.ACCESS_FINE_LOCATION,
            Manifest.permission.ACCESS_COARSE_LOCATION,
            Manifest.permission.WAKE_LOCK
        )
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            permissions.add(Manifest.permission.NEARBY_WIFI_DEVICES)
            permissions.add(Manifest.permission.READ_MEDIA_IMAGES)
            permissions.add(Manifest.permission.READ_MEDIA_VIDEO)
            permissions.add(Manifest.permission.READ_MEDIA_AUDIO)
        }
        val needed = permissions.filter {
            ContextCompat.checkSelfPermission(context, it) != PackageManager.PERMISSION_GRANTED
        }
        if (needed.isNotEmpty()) {
            permissionsLauncher.launch(needed.toTypedArray())
        }
    }

    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                viewModel.checkStoragePermission()
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    if (showStoragePermissionDialog) {
        StoragePermissionDialog(
            onGrant = {
                StoragePermissionUtils.openAllFilesAccessSettings(context)
                viewModel.dismissStoragePermissionDialog(dontAskAgain = false)
            },
            onLater = { viewModel.dismissStoragePermissionDialog(dontAskAgain = false) },
            onDontAskAgain = {
                viewModel.dismissStoragePermissionDialog(dontAskAgain = true)
                Toast.makeText(
                    context,
                    "You can grant access anytime from Settings",
                    Toast.LENGTH_LONG
                ).show()
            }
        )
    }

    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        bottomBar = {
            Column(modifier = Modifier.fillMaxWidth()) {
                if (selectedTab != 0) {
                    TurboBottomOverlay(viewModel = viewModel)
                }

                NavigationBar(
                    containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                    tonalElevation = 0.dp
                ) {
                    val items = listOf(
                        "Hub" to Icons.Default.Bolt,
                        "Activity" to Icons.Default.History,
                        "Tune" to Icons.Default.Tune,
                        "Settings" to Icons.Default.Settings
                    )
                    items.forEachIndexed { idx, (label, icon) ->
                        val selected = selectedTab == idx
                        NavigationBarItem(
                            selected = selected,
                            onClick = { viewModel.selectTab(idx) },
                            icon = { Icon(imageVector = icon, contentDescription = label) },
                            label = {
                                Text(
                                    text = label,
                                    fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium
                                )
                            },
                            colors = NavigationBarItemDefaults.colors(
                                selectedIconColor = MaterialTheme.colorScheme.onPrimaryContainer,
                                selectedTextColor = MaterialTheme.colorScheme.onSurface,
                                indicatorColor = MaterialTheme.colorScheme.primaryContainer,
                                unselectedIconColor = MaterialTheme.colorScheme.onSurfaceVariant,
                                unselectedTextColor = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        )
                    }
                }
            }
        }
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
        ) {
            AnimatedContent(
                targetState = selectedTab,
                transitionSpec = { fadeIn(tween(180)) togetherWith fadeOut(tween(180)) },
                label = "mainTabTransition"
            ) { tab ->
                when (tab) {
                    0 -> HubScreen(onNavigateToTune = { viewModel.selectTab(2) })
                    1 -> HistoryScreen(
                        onNavigateToHub = { viewModel.selectTab(0) },
                        onNavigateToTune = { viewModel.selectTab(2) }
                    )
                    2 -> TuneScreen()
                    3 -> SettingsScreen()
                }
            }
        }
    }
}

/**
 * Isolates high-frequency transfer progress and hotspot status observation from the root
 * [Scaffold] and tab navigation tree so progress ticks only recompose this overlay.
 */
@Composable
private fun TurboBottomOverlay(viewModel: MainViewModel) {
    val activeSession by viewModel.activeSession.collectAsStateWithLifecycle()
    val currentProgress by viewModel.currentProgress.collectAsStateWithLifecycle()
    val isListening by viewModel.isListening.collectAsStateWithLifecycle()
    val isReceiveArmed by viewModel.isReceiveArmed.collectAsStateWithLifecycle()
    val isReceiveYielded by viewModel.isReceiveYieldedForTx.collectAsStateWithLifecycle()
    val activePeerName by viewModel.activePeerName.collectAsStateWithLifecycle()
    val hotspotState by viewModel.hotspotState.collectAsStateWithLifecycle()
    var showFloatingQrDialog by remember { mutableStateOf(false) }

    val creds = hotspotState.credentials
    if (showFloatingQrDialog && creds != null) {
        QrCodeDialog(
            credentials = creds,
            onDismiss = { showFloatingQrDialog = false }
        )
    }

    val shownProgress = currentProgress ?: activeSession?.toPlaceholderProgress()
    val showTransferBar = activeSession != null &&
        shownProgress != null &&
        (shownProgress.status == TransferStatus.IN_PROGRESS ||
            shownProgress.status == TransferStatus.PAUSED)

    val showListeningPill = !showTransferBar && (isReceiveArmed || isListening)

    Box(
        modifier = Modifier.fillMaxWidth(),
        contentAlignment = Alignment.Center
    ) {
        ListeningFloatingPill(
            visible = showListeningPill,
            hasHotspotQr = hotspotState.isActive && creds != null,
            isYieldedForTx = isReceiveYielded,
            onClickListening = { viewModel.selectTab(0) },
            onClickQr = { showFloatingQrDialog = true }
        )
    }

    val miniBarPeerName = shownProgress?.peerName?.trim()?.takeIf { it.isNotEmpty() }
        ?: activeSession?.peerName?.trim()?.takeIf { it.isNotEmpty() }
        ?: activePeerName

    OptionATransferMiniBar(
        progress = shownProgress,
        peerName = miniBarPeerName,
        isOutgoing = activeSession?.isOutgoing ?: true,
        visible = showTransferBar,
        onExpand = { viewModel.selectTab(0) }
    )
}
