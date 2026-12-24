// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.Activity
import android.app.UiModeManager
import android.content.res.Configuration
import java.io.File

/**
 * A aparência do sistema hospedeiro como o modo noturno do app (Degrau 5), dentro do Runtime, com o
 * hello-kotlin, que não declara uiMode em android:configChanges: na abertura, e quando ela muda com o app
 * aberto, que recria a Activity. A aparência é sintética, só deste processo.
 *
 * Argumentos: o APK da Instalação e, para abrir já na escura, qualquer outro.
 */
object TestesDaAparencia {
    private fun conferir(
        atividade: Activity,
        noturno: Boolean,
    ) {
        val esperado = Configuration.UI_MODE_TYPE_NORMAL or if (noturno) Configuration.UI_MODE_NIGHT_YES else Configuration.UI_MODE_NIGHT_NO
        val vistos = listOf(atividade, atividade.application).map { it.resources.configuration.uiMode }
        check(vistos.all { it == esperado }) { "uiMode $vistos, esperava $esperado" }
        val modo = if (noturno) UiModeManager.MODE_NIGHT_YES else UiModeManager.MODE_NIGHT_NO
        check(atividade.getSystemService(UiModeManager::class.java).nightMode == modo) { "UiModeManager.nightMode" }
        println("ok modo noturno ${if (noturno) "ligado" else "desligado"}: na Activity, no Application e no UiModeManager")
    }

    private fun AppEmTeste.mudar(escura: Boolean) {
        val antes = atividade
        Hospedeiro.sintetizarEscura(escura)
        esperar("a Activity recriada") { atividade !== antes && atividade.window.decorView.isLaidOut }
        esperarParada(0)
        check(antes.isDestroyed && !antes.isFinishing)
        naPrincipal { conferir(atividade, escura) }
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val apk = File(argumentos[0])
        val escuraNaAbertura = argumentos.size > 1
        if (escuraNaAbertura) Hospedeiro.sintetizarEscura(true)
        AppEmTeste.rodar(apk) {
            naPrincipal { conferir(atividade, escuraNaAbertura) }
            mudar(!escuraNaAbertura)
            mudar(escuraNaAbertura)
        }
    }
}
