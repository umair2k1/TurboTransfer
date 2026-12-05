package com.turbotransfer.data.source.network

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class NetworkProbeDataSourceTest {

    @Test
    fun orderWifiInterfacesHotspotFirst_prefersNonStaSubnetAheadOfWlan0() {
        val orderedWithDhcp = NetworkProbeDataSource.orderWifiInterfacesHotspotFirst(
            interfaceIps = listOf(
                "wlan0" to "192.168.1.13",
                "wlan2" to "10.128.127.130"
            ),
            staGatewayIp = "192.168.1.1",
            staServerIp = "192.168.1.1"
        )
        assertEquals(listOf("10.128.127.130", "192.168.1.13"), orderedWithDhcp)

        val orderedWithoutDhcp = NetworkProbeDataSource.orderWifiInterfacesHotspotFirst(
            interfaceIps = listOf(
                "wlan0" to "192.168.1.13",
                "wlan2" to "10.128.127.130"
            ),
            staGatewayIp = null,
            staServerIp = null
        )
        assertEquals(listOf("10.128.127.130", "192.168.1.13"), orderedWithoutDhcp)

        val orderedApFirst = NetworkProbeDataSource.orderWifiInterfacesHotspotFirst(
            interfaceIps = listOf(
                "wlan0" to "192.168.1.13",
                "ap0" to "192.168.43.1"
            ),
            staGatewayIp = "192.168.1.1",
            staServerIp = null
        )
        assertEquals(listOf("192.168.43.1", "192.168.1.13"), orderedApFirst)
    }

    @Test
    fun buildWifiProbePlan_scansEntireHotspotSubnetBeforeStaSubnet() {
        val plan = NetworkProbeDataSource.buildWifiProbePlan(
            interfaceIps = listOf(
                "wlan0" to "192.168.1.13",
                "wlan2" to "10.128.127.130"
            ),
            staGatewayIp = "192.168.1.1",
            staServerIp = "192.168.1.1"
        )

        val hotspotAliasIdx = plan.priorityIps.indexOf("10.128.127.2")
        val staAliasIdx = plan.priorityIps.indexOf("192.168.1.2")
        assertTrue(hotspotAliasIdx in 0 until staAliasIdx)

        val hotspotFallbackIdx = plan.fallbackIps.indexOf("10.128.127.60")
        val firstStaFallbackIdx = plan.fallbackIps.indexOfFirst { it.startsWith("192.168.1.") }
        assertTrue("10.128.127.60 must be in fallbackIps", hotspotFallbackIdx >= 0)
        assertTrue(
            "Hotspot fallback IP must run before STA 192.168.1.* fallback IPs",
            firstStaFallbackIdx == -1 || hotspotFallbackIdx < firstStaFallbackIdx
        )

        assertTrue(plan.priorityIps.intersect(plan.fallbackIps.toSet()).isEmpty())
    }

    @Test
    fun buildWifiProbePlan_excludesLocalSelfIpsIncludingSoftApDefaults() {
        val plan = NetworkProbeDataSource.buildWifiProbePlan(
            interfaceIps = listOf(
                "ap0" to "192.168.43.1",
                "wlan2" to "10.128.127.130"
            ),
            staGatewayIp = "192.168.1.1",
            staServerIp = null
        )

        val allCandidates = plan.priorityIps + plan.fallbackIps
        assertTrue("Self IP 192.168.43.1 must never be probed", "192.168.43.1" !in allCandidates)
        assertTrue("Self IP 10.128.127.130 must never be probed", "10.128.127.130" !in allCandidates)
        assertTrue("192.168.43.2" in plan.priorityIps)
        assertTrue("10.128.127.2" in plan.priorityIps)
    }

    @Test
    fun probeTimeoutsAllowPowerSaveWifiHandshake() {
        assertTrue(NetworkProbeDataSource.PRIORITY_PROBE_TIMEOUT_MS >= 200)
        assertTrue(NetworkProbeDataSource.FALLBACK_PROBE_TIMEOUT_MS >= 220)
        assertTrue(NetworkProbeDataSource.MAX_PROBE_CONCURRENCY >= 24)
    }
}
