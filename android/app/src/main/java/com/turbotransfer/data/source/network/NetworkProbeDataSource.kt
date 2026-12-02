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
    private companion object {
        const val MAX_PROBE_CONCURRENCY = 16
        const val PRIORITY_PROBE_TIMEOUT_MS = 120
        const val FALLBACK_PROBE_TIMEOUT_MS = 100
        const val FULL_SWEEP_COOLDOWN_MS = 10_000L
    }

    @Volatile private var lastWifiReceiverIp: String? = null
    @Volatile private var lastUsbTetherIp: String? = null
    @Volatile private var lastWifiSweepMs: Long = 0L
    @Volatile private var lastUsbSweepMs: Long = 0L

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

        val priorityIps = linkedSetOf(
            "10.18.163.1",
            "10.18.163.2",
            "192.168.43.1",
            "192.168.43.2",
            "192.168.137.1"
        )
        val fallbackIps = linkedSetOf<String>()

        // 1. Check Wi-Fi DHCP gateway / server
        try {
            val wifiManager = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
            val dhcp = wifiManager?.dhcpInfo
            if (dhcp != null) {
                if (dhcp.gateway != 0) {
                    val gw = intToIp(dhcp.gateway)
                    if (gw.isNotBlank()) priorityIps.add(gw)
                }
                if (dhcp.serverAddress != 0) {
                    val srv = intToIp(dhcp.serverAddress)
                    if (srv.isNotBlank()) priorityIps.add(srv)
                }
            }
        } catch (_: Exception) {}

        // 2. Add subnet candidates from local active Wi-Fi interfaces (wlan*, p2p*, ap*, softap*, etc.)
        val wifiIps = getLocalWifiIpAddresses()
        for (localIp in wifiIps) {
            val parts = localIp.split(".")
            if (parts.size == 4) {
                val prefix = "${parts[0]}.${parts[1]}.${parts[2]}"
                val localHost = parts[3].toIntOrNull() ?: 1

                priorityIps.add("$prefix.1")
                priorityIps.add("$prefix.2")
                priorityIps.add("$prefix.254")

                for (h in listOf(50, 51, 52, 53, 54, 55, 100, 101, 102, 103, 104, 105, 150, 200, 225, 238, 19, 20, 21, 22)) {
                    if (h != localHost) priorityIps.add("$prefix.$h")
                }

                for (offset in 1..20) {
                    val h1 = localHost + offset
                    val h2 = localHost - offset
                    if (h1 in 1..254 && h1 != localHost) priorityIps.add("$prefix.$h1")
                    if (h2 in 1..254 && h2 != localHost) priorityIps.add("$prefix.$h2")
                }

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

        // 3. Scan ARP table entries if accessible (legacy Android / fallback)
        priorityIps.addAll(
            readArpIps { dev ->
                dev.startsWith("wlan") || dev.startsWith("p2p") || dev.startsWith("ap") || dev.startsWith("swlan")
            }
        )

        val found = probeTiered(
            priorityIps = priorityIps,
            fallbackIps = fallbackIps,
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
        for (localIp in tetherIps) {
            val parts = localIp.split(".")
            if (parts.size == 4) {
                val prefix = "${parts[0]}.${parts[1]}.${parts[2]}"
                val localHost = parts[3].toIntOrNull() ?: 1

                priorityIps.add("$prefix.1")
                priorityIps.add("$prefix.2")
                priorityIps.add("$prefix.30")
                priorityIps.add("$prefix.65")
                priorityIps.add("$prefix.100")
                priorityIps.add("$prefix.254")

                for (offset in 1..20) {
                    val h1 = localHost + offset
                    val h2 = localHost - offset
                    if (h1 in 1..254 && h1 != localHost) priorityIps.add("$prefix.$h1")
                    if (h2 in 1..254 && h2 != localHost) priorityIps.add("$prefix.$h2")
                }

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

        // 2. Scan ARP table entries for resolved neighbors on rndis/usb devices
        priorityIps.addAll(
            readArpIps { dev ->
                dev.startsWith("rndis") || dev.startsWith("usb") || dev.startsWith("ncm")
            }
        )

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
                    val dev = tokens[5].lowercase()
                    if (ip.matches(Regex("\\d+\\.\\d+\\.\\d+\\.\\d+")) && deviceFilter(dev)) {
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

    suspend fun getLocalWifiIpAddresses(): List<String> = withContext(dispatcherProvider.io) {
        getFilteredIpAddresses { name ->
            val lower = name.lowercase()
            lower.startsWith("wlan") || lower.startsWith("p2p") || lower.startsWith("ap") || lower.startsWith("softap") || lower.startsWith("swlan") || lower.startsWith("wigig") || lower.contains("wifi")
        }
    }

    suspend fun getLocalUsbTetherIpAddresses(): List<String> = withContext(dispatcherProvider.io) {
        getFilteredIpAddresses { name ->
            val lower = name.lowercase()
            lower.startsWith("rndis") || lower.startsWith("usb") || lower.startsWith("ncm")
        }
    }

    suspend fun getLocalIpAddresses(): List<String> = withContext(dispatcherProvider.io) {
        getFilteredIpAddresses { true }
    }

    private suspend fun getFilteredIpAddresses(filter: (String) -> Boolean): List<String> = withContext(dispatcherProvider.io) {
        try {
            NetworkInterface.getNetworkInterfaces()?.asSequence().orEmpty()
                .filter { !it.isLoopback && it.isUp && filter(it.name) }
                .flatMap { it.inetAddresses.asSequence() }
                .filterIsInstance<Inet4Address>()
                .mapNotNull { it.hostAddress }
                .filter { it.isNotBlank() && !it.startsWith("127.") }
                .distinct()
                .toList()
        } catch (_: Exception) {
            emptyList()
        }
    }
}
