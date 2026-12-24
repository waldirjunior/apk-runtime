// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.text.Editable
import android.text.TextWatcher
import android.widget.EditText
import android.widget.TextView
import java.io.File

/**
 * Medição da resposta do app ao usuário (Degrau 1, medir-degrau-1.sh), dentro do Runtime, com o
 * hospedeiro de janela: o tempo do clique no botão ao quadro com o contador novo, o da tecla ao
 * quadro com a letra no campo, os dois do momento em que a entrada chega à janela à entrega do
 * quadro, e quantos quadros por segundo saem enquanto a borda da janela é arrastada, com um tamanho
 * novo a cada quadro de 60 Hz.
 *
 * Argumentos: o APK da Instalação e, para medir em outra densidade, a escala da tela.
 */
object MedicaoDaInteracao {
    private const val REPETICOES = 20
    private const val PASSOS = 120
    private const val INTERVALO_DO_PASSO_NS = 1_000_000_000L / 60

    /** Quantos quadros a janela tinha quando o texto mudou; o seguinte é o que o mostra. */
    private class AoMudar(
        vista: TextView,
    ) : TextWatcher {
        @Volatile var mudancas = 0

        @Volatile var quadros = 0L

        init {
            vista.addTextChangedListener(this)
        }

        override fun beforeTextChanged(
            s: CharSequence?,
            start: Int,
            count: Int,
            after: Int,
        ) = Unit

        override fun onTextChanged(
            s: CharSequence?,
            start: Int,
            before: Int,
            count: Int,
        ) {
            quadros = Hospedeiro.quadrosEntregues()
            mudancas++
        }

        override fun afterTextChanged(s: Editable?) = Unit

        /** O tempo, em milissegundos, da entrada ao quadro com o texto que ela mudou. */
        fun medir(entrada: () -> Unit): Double {
            val antes = mudancas
            val inicio = System.nanoTime()

            fun esperar(aconteceu: () -> Boolean) {
                while (!aconteceu()) {
                    check(System.nanoTime() - inicio < AppEmTeste.PRAZO_MS * 1_000_000) { "sem o efeito da entrada na tela" }
                    Thread.onSpinWait()
                }
            }
            entrada()
            esperar { mudancas != antes }
            esperar { Hospedeiro.quadrosEntregues() != quadros }
            return (System.nanoTime() - inicio) / 1e6
        }
    }

    private fun AppEmTeste.medirVezes(
        nome: String,
        mudar: AoMudar,
        entrada: () -> Unit,
    ) {
        val tempos =
            (1..REPETICOES)
                .map {
                    esperarParada(0)
                    mudar.medir(entrada)
                }.sorted()
        println("medida: $nome: mediana %.1f ms, maior %.1f ms, em %d vezes".format(tempos[REPETICOES / 2], tempos.last(), REPETICOES))
    }

    private fun AppEmTeste.medirArrasto() {
        val aberta = atividade
        esperarParada(0)
        val antes = Hospedeiro.quadrosEntregues()
        val inicio = System.nanoTime()
        for (passo in 1..PASSOS) {
            // Uma ida e uma volta, na mesma classe de tamanho: voltar de uma tela grande recria a Activity.
            val quanto = if (passo <= PASSOS / 2) passo else PASSOS - passo
            Hospedeiro.sintetizarTamanho(360.0 + quanto, 640.0 + 2 * quanto)
            while (System.nanoTime() < inicio + passo * INTERVALO_DO_PASSO_NS) Thread.sleep(1)
        }
        val segundos = (System.nanoTime() - inicio) / 1e9
        val quadros = Hospedeiro.quadrosEntregues() - antes
        check(atividade === aberta) { "a Activity foi recriada no arrasto" }
        println("medida: arrasto da borda: %.1f quadros por segundo, em %.1f s".format(quadros / segundos, segundos))
    }

    private fun AppEmTeste.roteiro() {
        val texto = layout.getChildAt(0) as TextView
        val campo = layout.getChildAt(2) as EditText
        val (noTexto, noCampo) = naPrincipal { AoMudar(texto) to AoMudar(campo) }
        Hospedeiro.sintetizarFoco(true)
        esperar("a janela com o foco") { atividade.hasWindowFocus() }

        medirArrasto()
        val botao = caixa(layout.getChildAt(1))
        medirVezes("do clique ao quadro", noTexto) { clicar(botao) }
        clicar(caixa(campo))
        esperar("o campo com o foco") { campo.isFocused }
        medirVezes("da tecla ao quadro", noCampo) { digitar("a") }
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        argumentos.getOrNull(1)?.let { Hospedeiro.sintetizarEscala(it.toDouble()) }
        AppEmTeste.rodar(File(argumentos[0])) { roteiro() }
    }
}
