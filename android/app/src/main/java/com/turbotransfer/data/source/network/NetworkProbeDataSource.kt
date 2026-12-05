package com.turbotransfer.data.source.network

import android.content.Context
import android.net.wifi.WifiManager
import com.turbotransfer.core.common.DispatcherProvider
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import java.io.File
import java.net.Inet4Address
import java.net.InetSocketAddress
import java.net.NetworkInterface
import java.net.Socket
import java.util.concurrent.atomic.AtomicInteger
import javax.inject.Inject
import javax.inject.Singleton

@Singleton
class NetworkProbeDataSource @Inject constructor(
    @ApplicationContext private val context: Context,
    private val dispatcherProvider: DispatcherProvider
) {
    internal companion object {
        const val MAX_PROBE_CONCURRENCY = 24
        const val PRIORITY_PROBE_TIMEOUT_MS = 220
        const val FALLBACK_PROBE_TIMEOUT_MS = 250
        private const val FULL_SWEEP_COOLDOWN_MS = 10_000L

        internal data class WifiProbePlan(
            val priorityIps: List<String>,
            val fallbackIps: List<String>
        )

        private fun isWifiInterfaceName(name: String): Boolean {
            val lower = name.lowercase()
            return lower.startsWith("wlan") ||
                lower.startsWith("p2p") ||
                lower.startsWith("ap") ||
                lower.startsWith("softap") ||
                lower.startsWith("swlan") ||
                lower.startsWith("wigig") ||
                lower.contains("wifi")
        }

        private fun isUsbTetherInterfaceName(name: String): Boolean {
            val lower = name.lowercase()
            return lower.startsWith("rndis") || lower.startsWith("usb") || lower.startsWith("ncm")
        }

        private fun ipv4Prefix24(ip: String?): String? {
            if (ip.isNullOrBlank() || ip == "0.0.0.0") return null
            val parts = ip.split(".")
            if (parts.size != 4) return null
            return "${parts[0]}.${parts[1]}.${parts[2]}"
        }

        internal fun orderWifiInterfacesHotspotFirst(
            interfaceIps: List<Pair<String, String>>,
            staGatewayIp: String?,
            staServerIp: String?
        ): List<String> {
            val staPrefixes = setOfNotNull(ipv4Prefix24(staGatewayIp), ipv4Prefix24(staServerIp))
            return interfaceIps
                .withIndex()
                .sortedWith(
                    compareBy<IndexedValue<Pair<String, String>>> { (_, pair) ->
                        val lowerName = pair.first.lowercase()
                        val prefix = ipv4Prefix24(pair.second)
                        when {
                            lowerName.startsWith("ap") ||
                                lowerName.startsWith("softap") ||
                                lowerName.startsWith("swlan") ||
                                lowerName.startsWith("p2p") -> 0
                            staPrefixes.isNotEmpty() && prefix != null && prefix !in staPrefixes -> 1
                            staPrefixes.isEmpty() && lowerName != "wlan0" -> 2
                            else -> 3
                        }
                    }.thenBy { it.index }
                )
                .map { it.value.second }
                .distinct()
        }

        private fun appendSubnetCandidates(
            localIps: List<String>,
            commonHostOctets: List<Int>,
            priorityIps: MutableSet<String>,
            fallbackIps: MutableSet<String>
        ) {
            val parsed = localIps.mapNotNull { ip ->
                val parts = ip.split(".")
                if (parts.size == 4) {
                    "${parts[0]}.${parts[1]}.${parts[2]}" to (parts[3].toIntOrNull() ?: 1)
                } else {
                    null
                }
            }

            // Pass 1: priority IPs for all subnets (in subnet preference order) before any fallback sweep.
            for ((prefix, localHost) in parsed) {
                for (h in listOf(1, 2, 254) + commonHostOctets) {
                    if (h != localHost) priorityIps.add("$prefix.$h")
                }
                for (offset in 1..20) {
                    val h1 = localHost + offset
                    val h2 = localHost - offset
                    if (h1 in 1..254 && h1 != localHost) priorityIps.add("$prefix.$h1")
                    if (h2 in 1..254 && h2 != localHost) priorityIps.add("$prefix.$h2")
                }
            }

            // Pass 2: remaining hosts per subnet so hotspot subnets finish sweeping before STA subnets.
            for ((prefix, localHost) in parsed) {
                for (host in 1..254) {
                    if (host != localHost) {
                        val candidate = "$prefix.$host"
                        if (candidate !in priorityIps) {
                            fallbackIps.add(candidate)
                        }
                    }
                }
            }
        }

        internal fun buildWifiProbePlan(
            interfaceIps: List<Pair<String, String>>,
            staGatewayIp: String?,
            staServerIp: String?,
            arpIps: List<String> = emptyList()
        ): WifiProbePlan {
            val priorityIps = linkedSetOf<String>()
            val fallbackIps = linkedSetOf<String>()

            val orderedWifiIps = orderWifiInterfacesHotspotFirst(interfaceIps, staGatewayIp, staServerIp)
            val localWifiSet = orderedWifiIps.toSet()
            appendSubnetCandidates(
                localIps = orderedWifiIps,
                commonHostOctets = listOf(50, 51, 52, 53, 54, 55, 100, 101, 102, 103, 104, 105, 150, 200, 225, 238, 19, 20, 21, 22),
                priorityIps = priorityIps,
                fallbackIps = fallbackIps
            )

            staGatewayIp?.takeIf { it.isNotBlank() && it != "0.0.0.0" && it !in localWifiSet }?.let { priorityIps.add(it) }
            staServerIp?.takeIf { it.isNotBlank() && it != "0.0.0.0" && it !in localWifiSet }?.let { priorityIps.add(it) }
            priorityIps.addAll(arpIps.filter { it !in localWifiSet })
            priorityIps.addAll(
                listOf(
                    "10.18.163.1",
                    "10.18.163.2",
                    "192.168.43.1",
                    "192.168.43.2",
                    "192.168.137.1"
                ).filter { it !in localWifiSet }
            )
            fallbackIps.removeAll(priorityIps)
            fallbackIps.removeAll(localWifiSet)

            return WifiProbePlan(
                priorityIps = priorityIps.toList(),
                fallbackIps = fallbackIps.toList()
            )
        }
    }

    @Volatile private var lastWifiReceiverIp: String? = null
    @Volatile private var lastUsbTetherIp: String? = null
    @Volatile private var lastWifiSweepMs: Long = 0L
    @Volatile private var lastWifiInterfacesKey: String = ""
    @Volatile private var lastUsbSweepMs: Long = 0L
    @Volatile private var lastUsbInterfacesKey: String = ""

    private fun probeSingleIp(targetIp: String, port: Int, timeoutMs: Int): Boolean {
        return try {
            Socket().use { socket ->
                socket.connect(InetSocketAddress(targetIp, port), timeoutMs)
                true
            }
        } catch (_: Exception) {
            false
        }
    }

    suspend fun probeUsbTunnel(port: Int = 9876, timeoutMs: Int = 200): Boolean = withContext(dispatcherProvider.io) {
        probeSingleIp("127.0.0.1", port, timeoutMs)
    }

    suspend fun probePeerHello(address: String, timeoutMs: Int = 280): String? = withContext(dispatcherProvider.io) {
        try {
            uniffi.turbotransfer_core.probePeerHello(address, timeoutMs.coerceAtLeast(80).toUInt())
                ?.trim()
                ?.takeIf { it.isNotEmpty() }
        } catch (_: Throwable) {
            null
        }
    }

    suspend fun probeCandidateWifiReceivers(port: Int = 9876): String? = withContext(dispatcherProvider.io) {
        // Fast path: re-verify the last known peer with a single socket before scanning subnets.
        lastWifiReceiverIp?.let { cached ->
            if (probeSingleIp(cached, port, PRIORITY_PROBE_TIMEOUT_MS)) {
                return@withContext cached
            }
            lastWifiReceiverIp = null
        }

        // 1. Read STA DHCP gateway/server so hotspot interfaces can be prioritized ahead of STA wlan0.
        var staGatewayIp: String? = null
        var staServerIp: String? = null
        try {
            val wifiManager = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
            val dhcp = wifiManager?.dhcpInfo
            if (dhcp != null) {
                if (dhcp.gateway != 0) {
                    staGatewayIp = intToIp(dhcp.gateway).takeIf { it.isNotBlank() }
                }
                if (dhcp.serverAddress != 0) {
                    staServerIp = intToIp(dhcp.serverAddress).takeIf { it.isNotBlank() }
                }
            }
        } catch (_: Exception) {}

        // 2. Gather active Wi-Fi interface pairs; reset sweep cooldown if interfaces/IPs changed.
        val wifiInterfaceIps = getLocalWifiInterfaceIpAddresses()
        val interfacesKey = wifiInterfaceIps.map { "${it.first}:${it.second}" }.sorted().joinToString(",")
        if (interfacesKey != lastWifiInterfacesKey) {
            lastWifiInterfacesKey = interfacesKey
            lastWifiSweepMs = 0L
        }

        // 3. Scan ARP table entries if accessible (legacy Android / fallback).
        val arpIps = readArpIps(::isWifiInterfaceName)

        val plan = buildWifiProbePlan(
            interfaceIps = wifiInterfaceIps,
            staGatewayIp = staGatewayIp,
            staServerIp = staServerIp,
            arpIps = arpIps
        )

        val found = probeTiered(
            priorityIps = plan.priorityIps,
            fallbackIps = plan.fallbackIps,
            lastSweepMs = lastWifiSweepMs,
            onFullSweepStarted = { lastWifiSweepMs = it },
            port = port
        )
        if (found != null) {
            lastWifiReceiverIp = found
        }
        found
    }

    suspend fun probeCandidateUsbTetherReceivers(port: Int = 9876): String? = withContext(dispatcherProvider.io) {
        lastUsbTetherIp?.let { cached ->
            if (probeSingleIp(cached, port, PRIORITY_PROBE_TIMEOUT_MS)) {
                return@withContext cached
            }
            lastUsbTetherIp = null
        }

        val priorityIps = linkedSetOf<String>()
        val fallbackIps = linkedSetOf<String>()

        // 1. Add subnet candidates from USB tether / RNDIS interfaces (rndis*, usb*, ncm*)
        val tetherIps = getLocalUsbTetherIpAddresses()
        val usbKey = tetherIps.sorted().joinToString(",")
        if (usbKey != lastUsbInterfacesKey) {
            lastUsbInterfacesKey = usbKey
            lastUsbSweepMs = 0L
        }
        appendSubnetCandidates(
            localIps = tetherIps,
            commonHostOctets = listOf(30, 65, 100),
            priorityIps = priorityIps,
            fallbackIps = fallbackIps
        )

        // 2. Scan ARP table entries for resolved neighbors on rndis/usb devices
        priorityIps.addAll(readArpIps(::isUsbTetherInterfaceName))
        fallbackIps.removeAll(priorityIps)
        fallbackIps.removeAll(tetherIps.toSet())

        val found = probeTiered(
            priorityIps = priorityIps,
            fallbackIps = fallbackIps,
            lastSweepMs = lastUsbSweepMs,
            onFullSweepStarted = { lastUsbSweepMs = it },
            port = port
        )
        if (found != null) {
            lastUsbTetherIp = found
        }
        found
    }

    private fun readArpIps(deviceFilter: (String) -> Boolean): List<String> {
        return try {
            val result = mutableListOf<String>()
            val arpLines = File("/proc/net/arp").readLines()
            for (line in arpLines.drop(1)) {
                val tokens = line.trim().split(Regex("\\s+"))
                if (tokens.size >= 6) {
                    val ip = tokens[0]
                    val flags = tokens[2]
                    val mac = tokens[3]
                    val dev = tokens[5].lowercase()
                    if (ip.matches(Regex("\\d+\\.\\d+\\.\\d+\\.\\d+")) &&
                        flags != "0x0" &&
                        mac != "00:00:00:00:00:00" &&
                        deviceFilter(dev)
                    ) {
                        result.add(ip)
                    }
                }
            }
            result
        } catch (_: Exception) {
            emptyList()
        }
    }

    private suspend fun probeTiered(
        priorityIps: Collection<String>,
        fallbackIps: Collection<String>,
        lastSweepMs: Long,
        onFullSweepStarted: (Long) -> Unit,
        port: Int
    ): String? {
        probeIpSet(priorityIps, port, timeoutMs = PRIORITY_PROBE_TIMEOUT_MS)?.let { return it }

        val now = System.currentTimeMillis()
        if (fallbackIps.isEmpty() || (now - lastSweepMs) < FULL_SWEEP_COOLDOWN_MS) {
            return null
        }
        onFullSweepStarted(now)
        return probeIpSet(fallbackIps, port, timeoutMs = FALLBACK_PROBE_TIMEOUT_MS)
    }

    private suspend fun probeIpSet(
        candidateIps: Collection<String>,
        port: Int,
        timeoutMs: Int = PRIORITY_PROBE_TIMEOUT_MS,
        maxConcurrency: Int = MAX_PROBE_CONCURRENCY
    ): String? = withContext(dispatcherProvider.io) {
        if (candidateIps.isEmpty()) return@withContext null
        val ips = candidateIps.distinct()
        val result = CompletableDeferred<String>()
        val parentJob = Job(coroutineContext[Job])
        val scope = CoroutineScope(coroutineContext + parentJob)
        val semaphore = Semaphore(maxConcurrency.coerceAtLeast(1))
        val remaining = AtomicInteger(ips.size)

        for (targetIp in ips) {
            scope.launch {
                try {
                    semaphore.withPermit {
                        if (result.isCompleted || !isActive) return@withPermit
                        if (probeSingleIp(targetIp, port, timeoutMs)) {
                            if (result.complete(targetIp)) {
                                parentJob.cancel()
                            }
                        }
                    }
                } catch (_: CancellationException) {
                    // Cancelled once a reachable peer responded or caller cancelled.
                } finally {
                    if (!result.isCompleted && remaining.decrementAndGet() == 0) {
                        result.completeExceptionally(NoSuchElementException())
                    }
                }
            }
        }

        try {
            result.await()
        } catch (_: Exception) {
            null
        } finally {
            parentJob.cancel()
        }
    }

    private fun intToIp(i: Int): String {
        return "${i and 0xFF}.${i shr 8 and 0xFF}.${i shr 16 and 0xFF}.${i shr 24 and 0xFF}"
    }

    suspend fun getLocalWifiInterfaceIpAddresses(): List<Pair<String, String>> = withContext(dispatcherProvider.io) {
        getFilteredInterfaceIpAddresses(::isWifiInterfaceName)
    }

    suspend fun getLocalWifiIpAddresses(): List<String> = withContext(dispatcherProvider.io) {
        getLocalWifiInterfaceIpAddresses().map { it.second }.distinct()
    }

    suspend fun getLocalUsbTetherIpAddresses(): List<String> = withContext(dispatcherProvider.io) {
        getFilteredInterfaceIpAddresses(::isUsbTetherInterfaceName).map { it.second }.distinct()
    }

    suspend fun getLocalIpAddresses(): List<String> = withContext(dispatcherProvider.io) {
        getFilteredInterfaceIpAddresses { true }.map { it.second }.distinct()
    }

    private suspend fun getFilteredInterfaceIpAddresses(filter: (String) -> Boolean): List<Pair<String, String>> = withContext(dispatcherProvider.io) {
        try {
            NetworkInterface.getNetworkInterfaces()?.asSequence().orEmpty()
                .filter { !it.isLoopback && it.isUp && filter(it.name) }
                .flatMap { iface ->
                    val name = iface.name
                    iface.inetAddresses.asSequence()
                        .filterIsInstance<Inet4Address>()
                        .mapNotNull { it.hostAddress }
                        .filter { it.isNotBlank() && !it.startsWith("127.") }
                        .map { name to it }
                }
                .distinctBy { it.second }
                .toList()
        } catch (_: Exception) {
            emptyList()
        }
    }
}
