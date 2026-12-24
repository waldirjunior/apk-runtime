// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.widget.EditText
import android.widget.TextView
import java.io.File

/**
 * O uso do app pelo usuário, do começo ao fim, para o teste de integração do Degrau 1
 * (tests/degrau-1-app-kotlin-em-janela/integracao.sh), que o abre pelo Instalador: três cliques no
 * botão, um texto com acentos no campo, a borda da janela arrastada e a janela fechada. As entradas
 * são feitas pelo próprio processo, pelo caminho das do sistema. O que a janela mostra é comparado com
 * a imagem de referência duas vezes: logo que o app abre, e no fim, com tudo o que o usuário fez. O processo termina porque o app
 * terminou, e não por este programa.
 *
 * Argumentos: o APK da Instalação, a pasta das imagens de referência e a pasta onde gravar as fotos.
 */
object RoteiroDoUsuario {
    private const val TEXTO = "ação é útil"
    private const val CLIQUES = 3
    private const val LARGURA_NOVA_DP = 480
    private const val ALTURA_NOVA_DP = 700

    /** Do campo para baixo a janela só tem o fundo do app: nada preto, nada do quadro antigo. */
    private fun AppEmTeste.conferirFundo(topo: Int) {
        val foto = Hospedeiro.fotografar()
        val fundo = naPrincipal { atividade.obtainStyledAttributes(intArrayOf(android.R.attr.colorBackground)).getColor(0, 0) }
        val pixels = IntArray(foto.width * (foto.height - topo))
        foto.getPixels(pixels, 0, foto.width, 0, topo, foto.width, foto.height - topo)
        val outro = pixels.indexOfFirst { it != fundo }
        check(outro < 0) { "pixel ${Integer.toHexString(pixels[outro])} em ${outro % foto.width},${topo + outro / foto.width}" }
    }

    private fun AppEmTeste.roteiro(
        referencias: File,
        saida: File,
    ) {
        println("ok app aberto: a janela ${TestesDaJanelaNativa.comparar(Hospedeiro.fotografar(), referencias, "hello-kotlin", saida)}")
        val aberta = atividade
        val texto = layout.getChildAt(0) as TextView
        val campo = layout.getChildAt(2) as EditText
        val saudacao = naPrincipal { texto.text.toString() }
        Hospedeiro.sintetizarFoco(true)
        esperar("a janela com o foco") { atividade.hasWindowFocus() }

        for (vez in 1..CLIQUES) {
            clicar(caixa(layout.getChildAt(1)))
            esperar("o contador em $vez") { texto.text.toString() == "$saudacao ($vez)" }
        }
        println("ok $CLIQUES cliques no botão: \"${naPrincipal { texto.text }}\"")

        clicar(caixa(campo))
        esperar("o campo com o foco") { campo.isFocused }
        digitar(TEXTO)
        esperar("o texto no campo") { campo.text.toString() == TEXTO }
        println("ok texto digitado no campo: \"$TEXTO\"")

        Hospedeiro.sintetizarTamanho(LARGURA_NOVA_DP.toDouble(), ALTURA_NOVA_DP.toDouble())
        val (largura, altura) = listOf(LARGURA_NOVA_DP, ALTURA_NOVA_DP).map { it * Tela.densidadeDpi / 160 }
        esperar("o layout e o quadro em ${largura}x$altura") {
            val quadro = Hospedeiro.ultimoQuadro()!!
            atividade.window.decorView.let { it.width == largura && it.height == altura } && quadro.width == largura &&
                quadro.height == altura
        }
        esperarParada(0)
        check(caixa(campo).width() == largura) { "o campo não acompanhou a largura: ${caixa(campo)}" }
        conferirFundo(caixa(campo).bottom)
        naPrincipal {
            check(atividade === aberta && texto.text.toString() == "$saudacao ($CLIQUES)" && campo.text.toString() == TEXTO) {
                "o app perdeu o que tinha com a janela maior: \"${texto.text}\", \"${campo.text}\""
            }
        }
        // O cursor pisca, e uma foto pode pegá-lo ou não.
        naPrincipal { campo.clearFocus() }
        esperarParada(0)
        val igual = TestesDaJanelaNativa.comparar(Hospedeiro.fotografar(), referencias, "hello-kotlin-usado", saida)
        println("ok janela redimensionada para $LARGURA_NOVA_DP x $ALTURA_NOVA_DP dp, com o contador e o texto: $igual")

        Hospedeiro.sintetizarFechar(sair = false)
        Thread.sleep(Long.MAX_VALUE)
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        AppEmTeste.rodar(File(argumentos[0])) { roteiro(File(argumentos[1]), File(argumentos[2])) }
    }
}
