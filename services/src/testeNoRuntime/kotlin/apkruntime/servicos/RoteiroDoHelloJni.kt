// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.view.ViewGroup
import android.widget.TextView
import java.io.File

/**
 * O teste de integração do Degrau 2 (tests/degrau-2-biblioteca-nativa/integracao.sh), que abre o
 * hello-jni pelo Instalador: imprime o que o app mostra na tela, uma linha por capacidade nativa, e
 * fecha a janela. O processo termina porque o app terminou, e não por este programa.
 *
 * Argumento: o APK da Instalação.
 */
object RoteiroDoHelloJni {
    @JvmStatic
    fun main(argumentos: Array<String>) {
        AppEmTeste.rodar(File(argumentos[0])) {
            println(
                naPrincipal {
                    val conteudo = atividade.window.decorView.findViewById<ViewGroup>(android.R.id.content)
                    (conteudo.getChildAt(0) as TextView).text
                },
            )
            Hospedeiro.sintetizarFechar(sair = false)
            Thread.sleep(Long.MAX_VALUE)
        }
    }
}
