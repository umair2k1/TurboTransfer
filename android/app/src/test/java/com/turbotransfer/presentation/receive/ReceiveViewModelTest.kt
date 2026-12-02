package com.turbotransfer.presentation.receive

import com.turbotransfer.core.common.Resource
import com.turbotransfer.data.repository.DiscoveryRepositoryImpl
import com.turbotransfer.data.repository.HotspotRepositoryImpl
import com.turbotransfer.data.repository.SettingsRepositoryImpl
import com.turbotransfer.data.repository.TransferRepositoryImpl
import com.turbotransfer.domain.model.DiscoveredReceiverInfo
import com.turbotransfer.domain.model.HotspotStateInfo
import com.turbotransfer.domain.model.TransferProgressInfo
import com.turbotransfer.domain.model.TransferSession
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.cancel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class ReceiveViewModelTest {

    private val testDispatcher = StandardTestDispatcher()

    private class FakeTransferRepository : TransferRepositoryImpl() {
        override val activeSessionFlow = MutableStateFlow<TransferSession?>(null)
        override val isListeningFlow = MutableStateFlow(false)
        override val isReceiveArmedFlow = MutableStateFlow(false)
        override val isReceiveYieldedForTxFlow = MutableStateFlow(false)
        override val receiveStatusFlow = MutableStateFlow("Idle")
        override val receiveDestDirFlow = MutableStateFlow("/sdcard/Download")

        var enterReceiveCalls = 0
        var disarmCalls = 0

        override suspend fun enterReceiveMode(destDir: String, address: String?): Resource<String> {
            enterReceiveCalls++
            isReceiveArmedFlow.value = true
            isListeningFlow.value = true
            receiveStatusFlow.value = "Listening"
            return Resource.Success("Listening")
        }

        override suspend fun disarmReceiveMode(): Boolean {
            disarmCalls++
            isReceiveArmedFlow.value = false
            isListeningFlow.value = false
            receiveStatusFlow.value = "Idle"
            return true
        }

        override fun observeTransferProgress(transferId: String): Flow<TransferProgressInfo?> =
            MutableStateFlow(null)
    }

    private class FakeHotspotRepository : HotspotRepositoryImpl() {
        override val hotspotStateFlow: StateFlow<HotspotStateInfo> =
            MutableStateFlow(HotspotStateInfo()).asStateFlow()

        var failHotspotStart = false
        var startCalls = 0
        var stopCalls = 0

        override fun startHotspot(port: Int, onResult: (Resource<String>) -> Unit) {
            startCalls++
            if (failHotspotStart) {
                onResult(Resource.Error("OEM hotspot blocked"))
            } else {
                onResult(Resource.Success("5 GHz started"))
            }
        }

        override fun stopHotspot() {
            stopCalls++
        }
    }

    private class FakeDiscoveryRepository : DiscoveryRepositoryImpl() {
        var usb = false
        override fun observeReceiverDiscovery(): Flow<DiscoveredReceiverInfo?> = MutableStateFlow(null)
        override suspend fun getNetworkInterfacesAndUsb(): Pair<Boolean, List<String>> = Pair(usb, emptyList())
    }

    private class FakeSettingsRepository : SettingsRepositoryImpl() {
        override fun getReceiveDestDir(): String = "/sdcard/Download"
    }

    private lateinit var transferRepo: FakeTransferRepository
    private lateinit var hotspotRepo: FakeHotspotRepository
    private lateinit var discoveryRepo: FakeDiscoveryRepository
    private lateinit var settingsRepo: FakeSettingsRepository

    @Before
    fun setUp() {
        Dispatchers.setMain(testDispatcher)
        transferRepo = FakeTransferRepository()
        hotspotRepo = FakeHotspotRepository()
        discoveryRepo = FakeDiscoveryRepository()
        settingsRepo = FakeSettingsRepository()
    }

    @After
    fun tearDown() {
        Dispatchers.resetMain()
    }

    @Test
    fun receiveStartsOffOnColdLaunchEvenWhenUsbConnected() = runTest(testDispatcher) {
        discoveryRepo.usb = true
        val vm = ReceiveViewModel(transferRepo, hotspotRepo, discoveryRepo, settingsRepo)
        try {
            advanceTimeBy(3100)
            runCurrent()

            assertFalse(vm.uiState.value.isListening)
            assertFalse(vm.uiState.value.isReceiveArmed)
            assertEquals(0, transferRepo.enterReceiveCalls)
            assertEquals(0, hotspotRepo.startCalls)
        } finally {
            vm.viewModelScope.cancel()
        }
    }

    @Test
    fun armReceiveKeepsListeningWhenHotspotFailsOnOemDevice() = runTest(testDispatcher) {
        hotspotRepo.failHotspotStart = true
        val vm = ReceiveViewModel(transferRepo, hotspotRepo, discoveryRepo, settingsRepo)
        try {
            runCurrent()

            vm.startReceiveMode()
            runCurrent()

            assertTrue(vm.uiState.value.isListening)
            assertTrue(vm.uiState.value.isReceiveArmed)
            assertEquals("Listening via USB & LAN · Hotspot unavailable", vm.uiState.value.hotspotWarning)

            vm.stopReceiveMode()
            runCurrent()
            assertFalse(vm.uiState.value.isListening)
            assertFalse(vm.uiState.value.isReceiveArmed)
            assertEquals(1, transferRepo.disarmCalls)
            assertEquals(1, hotspotRepo.stopCalls)
        } finally {
            vm.viewModelScope.cancel()
        }
    }
}
