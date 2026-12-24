// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.os.IBinder
import android.os.IWakeLockCallback
import android.os.PowerManager
import android.os.WorkSource
import apkruntime.servicos.gerado.IPowerManagerNaoAtendido

/**
 * O gerente de energia falso (serviço "power", Degrau 5), no lugar do PowerManagerService do
 * system_server. O Runtime não suspende o app quando a tela apaga: uma trava de processador
 * (PARTIAL_WAKE_LOCK) pede o que já vale enquanto o computador está ligado, e só é guardada até ser
 * solta. As que mantêm a tela acesa e os demais métodos falham com o nome, pela classe gerada.
 */
class ServicoDeEnergia : IPowerManagerNaoAtendido() {
    private val travas = mutableSetOf<IBinder>()

    @Synchronized
    override fun acquireWakeLock(
        lock: IBinder,
        flags: Int,
        tag: String?,
        packageName: String?,
        ws: WorkSource?,
        historyTag: String?,
        displayId: Int,
        callback: IWakeLockCallback?,
    ) {
        if (flags and PowerManager.WAKE_LOCK_LEVEL_MASK != PowerManager.PARTIAL_WAKE_LOCK) {
            throw NaoAtendido.falha("android.os.IPowerManager", "acquireWakeLock(nível $flags)")
        }
        travas += lock
    }

    @Synchronized
    override fun releaseWakeLock(
        lock: IBinder,
        flags: Int,
    ) {
        travas -= lock
    }

    companion object {
        const val NOME = "power"
    }
}
