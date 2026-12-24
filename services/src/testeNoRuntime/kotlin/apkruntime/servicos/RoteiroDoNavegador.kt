// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import java.io.File

/**
 * Os endereços da web que um app manda abrir (scripts/teste_navegador.py), com o hello-kotlin sem
 * janela: só saem do processo os que vêm de um clique ou de uma tecla, com a janela em foco.
 *
 * Argumento: o APK da Instalação.
 */
object RoteiroDoNavegador {
    private fun AppEmTeste.abrir(endereco: String) =
        naPrincipal { atividade.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(endereco))) }

    private fun AppEmTeste.ninguemAtende(endereco: String) {
        val erro = runCatching { abrir(endereco) }.exceptionOrNull()
        check(erro is ActivityNotFoundException) { "$endereco: $erro" }
    }

    @JvmStatic
    fun main(argumentos: Array<String>): Unit =
        AppEmTeste.rodar(File(argumentos[0])) {
            clicar(1, 1)
            abrir("https://exemplo.invalid/sem-foco")
            Hospedeiro.sintetizarFoco(true)
            esperar("a janela com o foco") { atividade.hasWindowFocus() }
            clicar(1, 1)
            ninguemAtende("https://usuario:senha@exemplo.invalid/")
            ninguemAtende("orca://pair")
            abrir("https://exemplo.invalid/do-clique")
            abrir("https://exemplo.invalid/outro-do-mesmo-clique")
            digitar("a")
            abrir("http://exemplo.invalid/da-tecla?a=ç#d")
            Hospedeiro.sintetizarFoco(false)
            digitar("a")
            abrir("https://exemplo.invalid/fora-da-frente")
            println("roteiro do navegador: fim")
        }
}
