package com.turbotransfer.data.repository

import com.turbotransfer.data.source.local.SettingsLocalDataSource
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import javax.inject.Inject
import javax.inject.Singleton

@Singleton
open class SettingsRepositoryImpl(
    private val localDataSource: SettingsLocalDataSource?,
    @Suppress("UNUSED_PARAMETER") dummy: Unit?
) {
    private val _themeModeFlow = MutableStateFlow(localDataSource?.getThemeMode() ?: "system")
    open val themeModeFlow: StateFlow<String> = _themeModeFlow.asStateFlow()

    private val _autoStopReceiveMinutesFlow = MutableStateFlow(localDataSource?.getAutoStopReceiveMinutes() ?: 0)
    open val autoStopReceiveMinutesFlow: StateFlow<Int> = _autoStopReceiveMinutesFlow.asStateFlow()

    init {
        syncNativeDeviceName(localDataSource?.getDeviceName())
    }

    @Inject
    constructor(
        localDataSource: SettingsLocalDataSource
    ) : this(localDataSource, null)

    constructor() : this(null, null)

    private fun syncNativeDeviceName(name: String?) {
        if (name.isNullOrBlank()) return
        try {
            uniffi.turbotransfer_core.setLocalDeviceName(name)
        } catch (_: Throwable) {}
    }

    open fun getDeviceName(): String = localDataSource?.getDeviceName() ?: "Android Device"

    open fun setDeviceName(name: String) {
        localDataSource?.setDeviceName(name)
        syncNativeDeviceName(name)
    }

    open fun getThemeMode(): String = _themeModeFlow.value

    open fun setThemeMode(mode: String) {
        localDataSource?.setThemeMode(mode)
        _themeModeFlow.value = mode
    }

    open fun getAutoStopReceiveMinutes(): Int = _autoStopReceiveMinutesFlow.value

    open fun setAutoStopReceiveMinutes(minutes: Int) {
        localDataSource?.setAutoStopReceiveMinutes(minutes)
        _autoStopReceiveMinutesFlow.value = minutes
    }

    open fun is5GhzPreferred(): Boolean = localDataSource?.is5GhzPreferred() ?: true

    open fun set5GhzPreferred(enabled: Boolean) {
        localDataSource?.set5GhzPreferred(enabled)
    }

    open fun isAutoWakeLockEnabled(): Boolean = localDataSource?.isAutoWakeLockEnabled() ?: true

    open fun setAutoWakeLockEnabled(enabled: Boolean) {
        localDataSource?.setAutoWakeLockEnabled(enabled)
    }

    open fun getReceiveDestDir(): String = localDataSource?.getReceiveDestDir() ?: "/sdcard/Download"

    open fun setReceiveDestDir(dir: String) {
        localDataSource?.setReceiveDestDir(dir)
    }

    open fun isAutoAcceptTransfers(): Boolean = localDataSource?.isAutoAcceptTransfers() ?: false

    open fun setAutoAcceptTransfers(enabled: Boolean) {
        localDataSource?.setAutoAcceptTransfers(enabled)
    }

    open fun isManageStorageDontAskAgain(): Boolean = localDataSource?.isManageStorageDontAskAgain() ?: false

    open fun setManageStorageDontAskAgain(dontAsk: Boolean) {
        localDataSource?.setManageStorageDontAskAgain(dontAsk)
    }
}
