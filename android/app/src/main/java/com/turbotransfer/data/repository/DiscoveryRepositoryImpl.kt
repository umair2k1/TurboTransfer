package com.turbotransfer.data.repository

import com.turbotransfer.core.common.DispatcherProvider
import com.turbotransfer.data.source.network.NetworkProbeDataSource
import com.turbotransfer.domain.model.DiscoveredReceiverInfo
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.shareIn
import javax.inject.Inject
import javax.inject.Singleton

@Singleton
open class DiscoveryRepositoryImpl(
    private val networkProbeDataSource: NetworkProbeDataSource?,
    private val dispatcherProvider: DispatcherProvider?,
    private val transferRepository: TransferRepositoryImpl?,
    @Suppress("UNUSED_PARAMETER") dummy: Unit?
) {
    private val peerNameCache = mutableMapOf<String, String>()
    private var lastHelloProbeMs = 0L

    private val discoveryScope: CoroutineScope by lazy {
        CoroutineScope(SupervisorJob() + (dispatcherProvider?.io ?: kotlinx.coroutines.Dispatchers.IO))
    }

    private val sharedDiscoveryFlow: SharedFlow<DiscoveredReceiverInfo?> by lazy {
        buildReceiverDiscoveryFlow().shareIn(
            scope = discoveryScope,
            started = SharingStarted.WhileSubscribed(
                stopTimeoutMillis = 5_000L,
                replayExpirationMillis = 10_000L
            ),
            replay = 1
        )
    }

    @Inject
    constructor(
        networkProbeDataSource: NetworkProbeDataSource,
        dispatcherProvider: DispatcherProvider,
        transferRepository: TransferRepositoryImpl
    ) : this(networkProbeDataSource, dispatcherProvider, transferRepository, null)

    constructor() : this(null, null, null, null)

    /**
     * Shares one background discovery loop across all ViewModels so UI screens never duplicate
     * concurrent TCP port scans.
     */
    open fun observeReceiverDiscovery(): Flow<DiscoveredReceiverInfo?> = sharedDiscoveryFlow

    private fun buildReceiverDiscoveryFlow(): Flow<DiscoveredReceiverInfo?> = flow {
        while (true) {
            val isLocalReceiving = transferRepository?.isListeningFlow?.value == true
            if (isLocalReceiving) {
                // Local receive server binds 0.0.0.0:9876, so loopback 9876 is this device itself.
                peerNameCache.remove("127.0.0.1:9876")
            }
            val usbTunnelFound = if (isLocalReceiving) {
                false
            } else {
                networkProbeDataSource?.probeUsbTunnel() ?: false
            }
            val usbTetherIp = networkProbeDataSource?.probeCandidateUsbTetherReceivers()
            val wifiReceiverIp = networkProbeDataSource?.probeCandidateWifiReceivers()

            val usbFound = usbTunnelFound || (usbTetherIp != null)
            val wifiFound = wifiReceiverIp != null
            val wifiAddr = if (wifiFound) "$wifiReceiverIp:9876" else ""

            val usbAddr = when {
                usbTunnelFound -> "127.0.0.1:9876"
                usbTetherIp != null -> "$usbTetherIp:9876"
                else -> ""
            }
            val primaryEndpoint = usbAddr.ifBlank { wifiAddr }
            val now = System.currentTimeMillis()
            if (primaryEndpoint.isNotEmpty()) {
                val cached = peerNameCache[primaryEndpoint]
                if (cached == null || (now - lastHelloProbeMs) >= 12_000L) {
                    val resolved = networkProbeDataSource?.probePeerHello(primaryEndpoint)
                    if (!resolved.isNullOrBlank()) {
                        peerNameCache[primaryEndpoint] = resolved
                        if (wifiAddr.isNotEmpty()) peerNameCache[wifiAddr] = resolved
                    } else {
                        peerNameCache.remove(primaryEndpoint)
                    }
                    lastHelloProbeMs = now
                }
            }
            val stillLocalReceiving = transferRepository?.isListeningFlow?.value == true
            val effectiveUsbTunnel = usbTunnelFound && !stillLocalReceiving
            val effectiveUsbFound = effectiveUsbTunnel || (usbTetherIp != null)
            if (stillLocalReceiving) {
                peerNameCache.remove("127.0.0.1:9876")
            }
            val effectivePrimaryEndpoint = when {
                effectiveUsbTunnel -> "127.0.0.1:9876"
                usbTetherIp != null -> "$usbTetherIp:9876"
                else -> wifiAddr
            }
            val resolvedName = peerNameCache[effectivePrimaryEndpoint]
                ?: peerNameCache[wifiAddr]
                ?: "Nearby PC"

            val receiver = if (effectiveUsbFound && wifiFound) {
                val usbTarget = if (effectiveUsbTunnel) "127.0.0.1:9876" else "$usbTetherIp:9876#usb"
                DiscoveredReceiverInfo(
                    address = "$usbTarget,$wifiAddr",
                    displayName = resolvedName,
                    transport = "USB + 5 GHz",
                    isReady = true,
                    isUsbAvailable = true,
                    isWifiAvailable = true
                )
            } else if (effectiveUsbFound) {
                val addr = listOfNotNull(
                    if (effectiveUsbTunnel) "127.0.0.1:9876" else null,
                    usbTetherIp?.let { "$it:9876#usb" }
                ).joinToString(",")
                DiscoveredReceiverInfo(
                    address = addr,
                    displayName = resolvedName,
                    transport = "USB",
                    isReady = true,
                    isUsbAvailable = true,
                    isWifiAvailable = false
                )
            } else if (wifiFound) {
                DiscoveredReceiverInfo(
                    address = wifiAddr,
                    displayName = resolvedName,
                    transport = "5 GHz",
                    isReady = true,
                    isUsbAvailable = false,
                    isWifiAvailable = true
                )
            } else {
                null
            }

            emit(receiver)
            delay(if (receiver != null) 2_500L else 1_500L)
        }
    }

    open suspend fun getNetworkInterfacesAndUsb(): Pair<Boolean, List<String>> {
        val usb = networkProbeDataSource?.probeUsbTunnel() ?: false
        val ips = networkProbeDataSource?.getLocalIpAddresses() ?: emptyList()
        return Pair(usb, ips)
    }

    suspend fun getLocalNetworkInterfaces(): List<String> =
        networkProbeDataSource?.getLocalIpAddresses() ?: emptyList()
}
