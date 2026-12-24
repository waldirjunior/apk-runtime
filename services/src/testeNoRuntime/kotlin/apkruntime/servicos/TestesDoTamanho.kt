// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.Activity
import android.widget.EditText
import android.widget.TextView
import java.io.File
import java.util.concurrent.CountDownLatch
import kotlin.math.roundToInt

/**
 * Teste do tamanho e da densidade da janela (Degrau 1, D1.8), dentro do Runtime, com o hospedeiro de
 * janela. A borda é arrastada pelo próprio processo. Confere: num arrasto de muitos tamanhos em
 * seguida, o layout e o quadro no último deles, com a mesma Activity; o tamanho mínimo da janela; a
 * janela deitada, com a Activity recriada na mesma janela e o texto do campo mantido; o que a
 * janela mostra enquanto o app ainda não desenhou o tamanho novo; e a mesma
 * janela numa tela de outra escala, com a densidade nova, o dobro ou a metade dos pixels e as mesmas
 * medidas em dp. Mede também quantos quadros saem durante o arrasto.
 *
 * Com um segundo argumento, a janela abre numa tela de escala diferente da anunciada ao app: a
 * densidade passa a ser a da tela dela, e o clique chega onde deve.
 *
 * Argumentos: o APK da Instalação e, para a abertura noutra tela, qualquer outro.
 */
object TestesDoTamanho {
    private const val PASSOS = 60
    private const val INTERVALO_DO_PASSO_MS = 16L
    private const val TEXTO_DO_CAMPO = "fica depois de recriar"

    private fun Activity.medidasDp(): Pair<Int, Int> = resources.configuration.let { it.screenWidthDp to it.screenHeightDp }

    /** Espera o app chegar à tela pedida, com o layout e o quadro do tamanho dela, e os confere. */
    private fun AppEmTeste.conferirTela(
        larguraDp: Int,
        alturaDp: Int,
        densidadeDpi: Int,
    ) {
        val larguraPx = (larguraDp * densidadeDpi / 160.0).roundToInt()
        val alturaPx = (alturaDp * densidadeDpi / 160.0).roundToInt()
        esperar("layout em ${larguraPx}x$alturaPx") {
            val decoracao = atividade.window.decorView
            decoracao.width == larguraPx && decoracao.height == alturaPx && !decoracao.isLayoutRequested
        }
        esperar("quadro em ${larguraPx}x$alturaPx") {
            Hospedeiro.ultimoQuadro()!!.let { it.width == larguraPx && it.height == alturaPx }
        }
        esperarParada(0)
        naPrincipal {
            val metricas = atividade.resources.displayMetrics
            check(atividade.medidasDp() == larguraDp to alturaDp) { "configuração de ${atividade.medidasDp()} dp" }
            check(metricas.widthPixels == larguraPx && metricas.heightPixels == alturaPx && metricas.densityDpi == densidadeDpi) {
                "$metricas"
            }
            check(atividade.windowManager.currentWindowMetrics.bounds == Tela.limites())
            check(atividade.display.mode.let { it.physicalWidth == larguraPx && it.physicalHeight == alturaPx })
            check(layout.width == larguraPx && layout.getChildAt(2).width == larguraPx) { "o campo não ocupa a largura" }
        }
        conferirFoto()
        println("ok $larguraDp x $alturaDp dp a $densidadeDpi dpi: layout, quadro e janela de ${larguraPx}x$alturaPx")
        val quadro = Hospedeiro.ultimoQuadro()!!
        naPrincipal { TestesDaJanelaNativa.conferirLayout(atividade, quadro) }
    }

    /**
     * O que a janela mostra enquanto o app não desenha o tamanho novo, com a thread de interface
     * parada: o quadro anterior no canto de cima, sem esticar, e o fundo da janela no resto.
     */
    private fun AppEmTeste.conferirAreaNova() {
        val quadro = Hospedeiro.ultimoQuadro()!!
        val fundo = naPrincipal { atividade.obtainStyledAttributes(intArrayOf(android.R.attr.colorBackground)).getColor(0, 0) }
        val soltar = CountDownLatch(1)
        atividade.window.decorView.post { soltar.await() }
        Hospedeiro.sintetizarTamanho(LARGURA_DA_AREA_NOVA, ALTURA_DA_AREA_NOVA)
        val foto = Hospedeiro.fotografar()
        soltar.countDown()
        check(foto.width > quadro.width && foto.height > quadro.height) { "foto de ${foto.width}x${foto.height}" }
        val esperado = IntArray(foto.width * foto.height) { fundo }
        quadro.getPixels(esperado, 0, foto.width, 0, 0, quadro.width, quadro.height)
        val visto = IntArray(foto.width * foto.height).also { foto.getPixels(it, 0, foto.width, 0, 0, foto.width, foto.height) }
        val diferente = visto.indices.firstOrNull { visto[it] != esperado[it] }
        check(diferente == null) {
            "pixel ${diferente!! % foto.width},${diferente / foto.width}: ${Integer.toHexString(visto[diferente])} em vez de " +
                Integer.toHexString(esperado[diferente])
        }
        val foraDoQuadro = visto.size - quadro.width * quadro.height
        println("ok antes de o app desenhar o tamanho novo: o quadro anterior no canto e $foraDoQuadro pixels do fundo da janela")
        conferirTela(LARGURA_DA_AREA_NOVA.toInt(), ALTURA_DA_AREA_NOVA.toInt(), Tela.densidadeDpi)
        Hospedeiro.sintetizarTamanho(720.0, 480.0)
        conferirTela(720, 480, Tela.densidadeDpi)
    }

    private const val LARGURA_DA_AREA_NOVA = 760.0
    private const val ALTURA_DA_AREA_NOVA = 560.0

    private fun AppEmTeste.roteiro() {
        val dpi = Tela.densidadeDpi
        val primeira = atividade
        val antes = Hospedeiro.quadrosEntregues()
        for (passo in 1..PASSOS) {
            Hospedeiro.sintetizarTamanho(360.0 + 2 * passo, 640.0 + passo)
            Thread.sleep(INTERVALO_DO_PASSO_MS)
        }
        val noArrasto = Hospedeiro.quadrosEntregues() - antes
        conferirTela(480, 700, dpi)
        check(atividade === primeira) { "a Activity foi recriada num arrasto que não cruza limite nenhum" }
        println("medida: quadros no arrasto de $PASSOS tamanhos em ${PASSOS * INTERVALO_DO_PASSO_MS} ms: $noArrasto")

        Hospedeiro.sintetizarTamanho(100.0, 100.0)
        conferirTela(240, 320, dpi)
        println("ok tamanho mínimo da janela: ${Hospedeiro.descreverJanela()}")
        // Como no Android: a tela que cai numa classe de tamanho menor (large para small) recria a
        // Activity, mesmo sem recurso do app para ela.
        val pequena = atividade
        check(pequena !== primeira) { "a Activity não foi recriada na classe de tamanho menor" }

        naPrincipal { (layout.getChildAt(2) as EditText).setText(TEXTO_DO_CAMPO) }
        val decoracao = atividade.window.decorView
        Hospedeiro.sintetizarTamanho(720.0, 480.0)
        esperar("a Activity recriada") { atividade !== pequena && atividade.hasWindowFocus() == decoracao.hasWindowFocus() }
        conferirTela(720, 480, dpi)
        check(atividade.window.decorView === decoracao) { "a Activity recriada abriu outra janela" }
        check(pequena.isDestroyed && !pequena.isFinishing)
        check(naPrincipal { (layout.getChildAt(2) as EditText).text.toString() } == TEXTO_DO_CAMPO) { "o texto do campo se perdeu" }
        println("ok janela deitada: Activity recriada na mesma janela, com o texto do campo mantido")

        conferirAreaNova()

        val outra = if (dpi == 160) 2.0 else 1.0
        Hospedeiro.sintetizarEscala(outra)
        conferirTela(720, 480, (160 * outra).roundToInt())
        println("ok tela de outra escala: a mesma janela em dp, com a densidade nova")
    }

    /** A janela abriu numa tela de escala diferente da anunciada ao app, e nada mais mudou nela. */
    private fun AppEmTeste.roteiroDaAbertura(dpiDaJanela: Int) {
        esperar("a densidade da tela da janela") { atividade.resources.displayMetrics.densityDpi == dpiDaJanela }
        conferirTela(360, 640, dpiDaJanela)
        val texto = layout.getChildAt(0) as TextView
        val saudacao = naPrincipal { texto.text.toString() }
        clicar(caixa(layout.getChildAt(1)))
        esperar("o clique no botão") { texto.text.toString() == "$saudacao (1)" }
        println("ok janela aberta noutra tela que a anunciada: a densidade é a da tela dela, e o clique chega ao botão")
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val apk = File(argumentos[0])
        if (argumentos.size == 1) AppEmTeste.rodar(apk) { roteiro() }
        val dpiDaJanela = Tela.densidadeDpi
        Hospedeiro.sintetizarEscala(if (dpiDaJanela == 160) 2.0 else 1.0)
        check(Tela.densidadeDpi != dpiDaJanela) { "a tela anunciada continua a $dpiDaJanela dpi" }
        AppEmTeste.rodar(apk) { roteiroDaAbertura(dpiDaJanela) }
    }
}
