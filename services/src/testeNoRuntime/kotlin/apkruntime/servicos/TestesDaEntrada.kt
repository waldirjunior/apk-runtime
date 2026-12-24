// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.graphics.Rect
import android.text.Editable
import android.text.TextWatcher
import android.view.InputDevice
import android.view.MotionEvent
import android.view.ViewConfiguration
import android.view.Window
import android.widget.TextView
import apkruntime.servicos.Hospedeiro.AcaoDoBotao
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.math.roundToInt

/**
 * Teste da entrada pelo mouse (Degrau 1, D1.6), dentro do Runtime, com o hospedeiro de janela. As
 * entradas são sintéticas, feitas pelo próprio processo: sem janela, direto na fila de eventos do
 * hospedeiro; com a janela nativa, como NSEvent entregue à janela. Confere: a janela com o foco; o
 * clique no botão como DOWN e UP de uma tela de toque, na posição do clique, com o contador na tela
 * e um quadro novo com ele; o arrasto, com todas as amostras na ordem, que sai do botão e não é
 * clique; a perda do foco no meio do clique como CANCEL, sem clique e sem o resto do gesto; a
 * animação de toque do botão, que anda no RenderThread; e a janela parada depois, sem quadro novo. Mede também o tempo do clique até o quadro com o efeito.
 *
 * Argumento: o APK da Instalação.
 */
object TestesDaEntrada {
    private const val AMOSTRAS_DO_ARRASTO = 12
    private const val CLIQUES_MEDIDOS = 5
    private const val SEM_NADA_MS = 1_000L

    /** Quanto a camada de hospedeiro rola por linha da roda (crates/host, PONTOS_POR_LINHA). */
    private const val PONTOS_POR_LINHA = 40f

    /**
     * O mínimo de quadros que a animação de toque do botão, que anda no RenderThread, tem depois do
     * clique: ela dura mais de meio segundo, e a 60 quadros por segundo passa de 30.
     */
    private const val QUADROS_DA_ANIMACAO = 10
    private const val ANIMACAO_MS = 400L

    /** O que chegou à Activity de um MotionEvent, com as amostras do histórico. */
    private data class Toque(
        val acao: Int,
        val pontos: List<Pair<Float, Float>>,
        val instantes: List<Long>,
        val desceuEm: Long,
        val fonte: Int,
        val dispositivo: String?,
        val ferramenta: Int,
        val sinais: Int,
    )

    private val toques = CopyOnWriteArrayList<Toque>()

    private fun anotar(evento: MotionEvent) {
        val historico = 0 until evento.historySize
        toques +=
            Toque(
                evento.actionMasked,
                historico.map { evento.getHistoricalX(it) to evento.getHistoricalY(it) } + (evento.x to evento.y),
                historico.map { evento.getHistoricalEventTime(it) } + evento.eventTime,
                evento.downTime,
                evento.source,
                evento.device?.name,
                evento.getToolType(0),
                evento.flags,
            )
    }

    private fun AppEmTeste.focar(foco: Boolean) {
        Hospedeiro.sintetizarFoco(foco)
        esperar("foco da janela em $foco") { atividade.hasWindowFocus() == foco }
    }

    private fun conferirClique(alvo: Rect) {
        check(toques.map { it.acao } == listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) { "o clique chegou como $toques" }
        for (toque in toques) {
            check(toque.pontos == listOf(alvo.centerX().toFloat() to alvo.centerY().toFloat())) { "$alvo: $toque" }
            check(toque.fonte == InputDevice.SOURCE_TOUCHSCREEN && toque.ferramenta == MotionEvent.TOOL_TYPE_FINGER) { "$toque" }
            check(toque.dispositivo == TelaDeToque.dispositivo(0).name) { "$toque" }
            check(toque.desceuEm == toques[0].instantes.single()) { "$toques" }
        }
        println("ok clique no botão: DOWN e UP de um dedo na tela de toque, na posição do clique")
    }

    private fun AppEmTeste.conferirArrasto(
        botao: Rect,
        texto: TextView,
    ) {
        val antes = naPrincipal { texto.text.toString() }
        toques.clear()
        botao(AcaoDoBotao.APERTA, botao.centerX(), botao.centerY())
        val passos = (1..AMOSTRAS_DO_ARRASTO).map { botao.centerX() to botao.centerY() + it * botao.height() / 4 }
        for ((x, y) in passos) botao(AcaoDoBotao.ARRASTA, x, y)
        botao(AcaoDoBotao.SOLTA, passos.last().first, passos.last().second)
        esperar("fim do arrasto") { toques.lastOrNull()?.acao == MotionEvent.ACTION_UP }
        val movimentos = toques.filter { it.acao == MotionEvent.ACTION_MOVE }
        check(toques.first().acao == MotionEvent.ACTION_DOWN && movimentos.size == toques.size - 2) { "$toques" }
        val pontos = movimentos.flatMap { it.pontos }
        check(pontos == passos.map { (x, y) -> x.toFloat() to y.toFloat() }) { "arrasto por $passos chegou como $pontos" }
        val instantes = toques.flatMap { it.instantes }
        check(instantes == instantes.sorted()) { "instantes fora de ordem: $instantes" }
        esperarParada(0)
        check(naPrincipal { texto.text.toString() } == antes) { "o arrasto para fora do botão valeu como clique" }
        println("ok arrasto para fora do botão: $AMOSTRAS_DO_ARRASTO amostras na ordem, sem clique")
    }

    private fun AppEmTeste.conferirPerdaDoFoco(
        botao: Rect,
        texto: TextView,
    ) {
        val antes = naPrincipal { texto.text.toString() }
        toques.clear()
        botao(AcaoDoBotao.APERTA, botao.centerX(), botao.centerY())
        focar(false)
        botao(AcaoDoBotao.ARRASTA, botao.centerX() + 1, botao.centerY())
        botao(AcaoDoBotao.SOLTA, botao.centerX() + 1, botao.centerY())
        focar(true)
        esperarParada(0)
        check(toques.map { it.acao } == listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_CANCEL)) { "$toques" }
        check(toques.last().sinais and MotionEvent.FLAG_CANCELED != 0) { "CANCEL sem FLAG_CANCELED" }
        check(naPrincipal { texto.text.toString() } == antes) { "o clique cancelado valeu" }
        println("ok perda do foco com o botão apertado: CANCEL, sem clique e sem o resto do gesto")
    }

    /** Do clique ao quadro entregue à janela depois de o contador mudar, em milissegundos. */
    private fun AppEmTeste.medirClique(botao: Rect): Double {
        val antes = contador
        val inicio = System.nanoTime()
        clicar(botao)
        while (contador == antes) Thread.onSpinWait()
        val quadros = quadrosNoClique
        while (Hospedeiro.quadrosEntregues() == quadros) Thread.onSpinWait()
        val fim = System.nanoTime()
        val daInterface = desenhos
        // A animação do botão anda sozinha no RenderThread.
        Thread.sleep(ANIMACAO_MS)
        quadrosDaAnimacao += Hospedeiro.quadrosEntregues() - quadros
        val quadrosDoRenderThread = esperarParada(quadros + 1) - quadros - (desenhos - daInterface)
        check(quadrosDoRenderThread >= QUADROS_DA_ANIMACAO) { "animação do botão com $quadrosDoRenderThread quadros do RenderThread" }
        return (fim - inicio) / 1e6
    }

    private var quadrosDaAnimacao = 0L

    /** Quantas vezes o contador da tela mudou, e quantos quadros havia na última. */
    @Volatile private var contador = 0

    @Volatile private var quadrosNoClique = 0L

    /** Quantas vezes a thread de interface desenhou a janela. */
    @Volatile private var desenhos = 0

    private val rolagens = CopyOnWriteArrayList<MotionEvent>()

    /**
     * A roda e o trackpad (Degrau 3, D3.5) como a rolagem de um mouse: na posição do ponteiro, com os
     * eixos na fração que o app multiplica pelo fator dele para ter os pixels, e sem alcance declarado
     * dos eixos, o que somaria a inércia do Android à do sistema.
     */
    private fun AppEmTeste.conferirRolagem() {
        val fator = ViewConfiguration.get(atividade).scaledVerticalScrollFactor
        val pontos = Tela.densidadeDpi / 160f
        for ((trackpad, unidade) in listOf(true to 1f, false to PONTOS_POR_LINHA)) {
            rolagens.clear()
            Hospedeiro.sintetizarRolagem(100.0, 50.0, 4.0, -6.0, trackpad)
            esperar("a rolagem") { rolagens.isNotEmpty() }
            val rolagem = rolagens.single()
            check(rolagem.actionMasked == MotionEvent.ACTION_SCROLL && rolagem.source == InputDevice.SOURCE_MOUSE) { "$rolagem" }
            check(rolagem.x == 100 * pontos && rolagem.y == 50 * pontos) { "$rolagem" }
            val (direita, cima) =
                listOf(MotionEvent.AXIS_HSCROLL, MotionEvent.AXIS_VSCROLL).map { (rolagem.getAxisValue(it) * fator).roundToInt() }
            check(direita == (-4 * unidade * pontos).toInt() && cima == (-6 * unidade * pontos).toInt()) { "$direita e $cima: $rolagem" }
            val mouse = rolagem.device
            check(mouse.name == Mouse.dispositivo(0).name && mouse.getMotionRange(MotionEvent.AXIS_VSCROLL) == null) { "$mouse" }
        }
        println("ok trackpad e roda: ACTION_SCROLL de mouse, com os pixels do sistema nos eixos")
    }

    private fun AppEmTeste.roteiro() {
        val texto = layout.getChildAt(0) as TextView
        val botao = caixa(layout.getChildAt(1))
        val saudacao = naPrincipal { texto.text.toString() }
        naPrincipal {
            val doApp = atividade.window.callback
            atividade.window.callback =
                object : Window.Callback by doApp {
                    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
                        anotar(event)
                        return doApp.dispatchTouchEvent(event)
                    }

                    override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
                        rolagens += MotionEvent.obtain(event)
                        return doApp.dispatchGenericMotionEvent(event)
                    }
                }
            texto.addTextChangedListener(
                object : TextWatcher {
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
                        quadrosNoClique = Hospedeiro.quadrosEntregues()
                        contador++
                    }

                    override fun afterTextChanged(s: Editable?) = Unit
                },
            )
        }
        naPrincipal {
            atividade.window.decorView.viewTreeObserver
                .addOnDrawListener { desenhos++ }
        }
        focar(true)
        println("ok janela com o foco do teclado")

        val quadroAntes = Hospedeiro.ultimoQuadro()!!
        clicar(botao)
        esperar("contador em 1") { texto.text.toString() == "$saudacao (1)" }
        conferirClique(botao)
        esperarParada(quadrosNoClique + 1)
        val quadroDepois = Hospedeiro.ultimoQuadro()!!
        val areaDoTexto = caixa(texto)
        var mudaram = 0
        var fora = 0
        for (y in 0 until quadroAntes.height) {
            for (x in 0 until quadroAntes.width) {
                if (quadroAntes.getPixel(x, y) == quadroDepois.getPixel(x, y)) continue
                if (areaDoTexto.contains(x, y)) mudaram++ else fora++
            }
        }
        check(mudaram > 0) { "o quadro depois do clique não mudou na área do texto" }
        println("ok contador na tela: \"${naPrincipal { texto.text }}\", com $mudaram pixels mudados no texto e $fora fora dele")

        conferirArrasto(botao, texto)
        conferirPerdaDoFoco(botao, texto)

        conferirRolagem()

        val tempos = (1..CLIQUES_MEDIDOS).map { medirClique(botao) }.sorted()
        val (menor, mediana, maior) = listOf(tempos.first(), tempos[tempos.size / 2], tempos.last()).map { "%.1f ms".format(it) }
        println("medida: do clique ao quadro, em $CLIQUES_MEDIDOS cliques: mediana $mediana, de $menor a $maior")

        println("ok animação de toque do botão no RenderThread em todos os cliques")
        val porSegundo = "%.1f".format(quadrosDaAnimacao * 1000.0 / (ANIMACAO_MS * CLIQUES_MEDIDOS))
        println("medida: animação de toque do botão: $porSegundo quadros por segundo")

        val quadros = esperarParada(0)
        Thread.sleep(SEM_NADA_MS)
        check(Hospedeiro.quadrosEntregues() == quadros) { "quadros novos sem nada mudar" }
        println("ok parada depois dos cliques: nenhum quadro novo")
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        AppEmTeste.rodar(File(argumentos[0])) { roteiro() }
    }
}
