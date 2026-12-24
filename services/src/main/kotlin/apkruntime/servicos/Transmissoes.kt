// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.ActivityManager
import android.app.IApplicationThread
import android.content.IIntentReceiver
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.content.pm.PackageParser
import android.content.pm.pkg.FrameworkPackageUserState
import android.content.res.CompatibilityInfo
import android.os.IBinder

/**
 * As transmissões (broadcasts) do gerente de atividades. O Runtime tem um app só, e o que ele transmite
 * por conta própria é a troca do fuso horário, do idioma e do formato de hora: um receptor registrado
 * recebe isso e o que o próprio app envia, e o que ele envia chega aos receptores dele, os registrados e os do manifesto, pelo
 * IApplicationThread, como a fila de transmissões do Android entrega. Nenhuma transmissão fica guardada para quem se registra depois.
 */
class Transmissoes(
    private val apk: ApkLido,
) {
    private class Registro(
        val receptor: IIntentReceiver,
        val filtro: IntentFilter,
    )

    private val registros = linkedMapOf<IBinder, MutableList<Registro>>()

    @Synchronized
    fun registrar(
        receptor: IIntentReceiver,
        filtro: IntentFilter,
    ) {
        registros.getOrPut(receptor.asBinder()) { mutableListOf() } += Registro(receptor, filtro)
    }

    @Synchronized
    fun remover(receptor: IIntentReceiver) {
        registros -= receptor.asBinder()
    }

    /** Entrega a intenção a cada receptor do app que a aceita; a um pacote que não existe, a ninguém. */
    fun enviar(
        app: IApplicationThread,
        intencao: Intent,
        tipo: String?,
        permissaoExigida: List<String>,
    ) {
        if (permissaoExigida.any { apk.permissoes.decisao(it) != PackageManager.PERMISSION_GRANTED }) return
        if (intencao.component == null && (intencao.`package` ?: apk.pacote) == apk.pacote) {
            for (receptor in registrados(intencao, tipo)) {
                app.scheduleRegisteredReceiver(
                    receptor,
                    Intent(intencao),
                    0,
                    null,
                    null,
                    false,
                    false,
                    true,
                    USUARIO,
                    ActivityManager.PROCESS_STATE_TOP,
                    apk.aplicacao.uid,
                    apk.pacote,
                )
            }
        }
        for (aceite in apk.queAceitam(apk.analisado.receivers.filter { it.info.enabled }, intencao, tipo)) {
            app.scheduleReceiver(
                Intent(intencao).setComponent(aceite.componente.componentName),
                @Suppress("DEPRECATION")
                PackageParser.generateActivityInfo(aceite.componente, 0, FrameworkPackageUserState.DEFAULT, USUARIO),
                CompatibilityInfo.DEFAULT_COMPATIBILITY_INFO,
                0,
                null,
                null,
                false,
                true,
                USUARIO,
                ActivityManager.PROCESS_STATE_TOP,
                apk.aplicacao.uid,
                apk.pacote,
            )
        }
    }

    @Synchronized
    private fun registrados(
        intencao: Intent,
        tipo: String?,
    ): List<IIntentReceiver> =
        registros.values
            .flatten()
            .filter { it.filtro.aceita(intencao, tipo) }
            .distinctBy { it.receptor.asBinder() }
            .map { it.receptor }

    private fun IntentFilter.aceita(
        intencao: Intent,
        tipo: String?,
    ): Boolean = match(intencao.action, tipo, intencao.scheme, intencao.data, intencao.categories, "Transmissoes") >= 0

    private companion object {
        const val USUARIO = 0
    }
}
