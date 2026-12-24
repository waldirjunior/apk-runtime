// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.res.Configuration
import android.view.IWindowSession
import android.view.IWindowSessionCallback
import apkruntime.servicos.gerado.IWindowManagerNaoAtendido

/**
 * O gerente de janelas falso (serviço "window", Degrau B, B.6), no lugar do WindowManagerService do
 * system_server. Abre a sessão de janelas do processo do app, com o APK de onde saem o rótulo e o
 * ícone da janela nativa. Os demais métodos falham com o nome, pela classe gerada.
 */
class ServicoDeJanelas(
    configuracao: () -> Configuration,
    apk: ApkLido,
) : IWindowManagerNaoAtendido(ChecagemDePermissaoNaoAtendida) {
    val sessao = SessaoDeJanela(configuracao, apk)

    override fun openSession(callback: IWindowSessionCallback): IWindowSession = sessao

    /**
     * O display entrou ou saiu do modo de toque: um toque põe, uma tecla de navegação tira. A janela
     * que avisa já mudou; o estado vale para a próxima.
     */
    override fun setInTouchMode(
        inTouch: Boolean,
        displayId: Int,
    ) {
        sessao.modoDeToque = inTouch
    }

    /** A escala das animações, que no Android é a das opções do desenvolvedor: a padrão, 1. */
    override fun getCurrentAnimatorScale(): Float = 1f

    /** O display do Runtime não tem barra de navegação: os botões do sistema são da área de trabalho. */
    override fun hasNavigationBar(displayId: Int): Boolean = false

    companion object {
        const val NOME = "window"
    }
}
