// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.Activity
import android.app.ActivityThread
import android.app.IApplicationThread
import android.content.res.Configuration
import android.graphics.BLASTBufferQueue
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.Rect
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.SurfaceControl
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import java.io.File
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.system.exitProcess

/**
 * Teste da janela do app (Degrau 1, D1.3 a D1.5), dentro do Runtime, com o hospedeiro de janela
 * (o processo-do-app, com janela nativa ou sem janela). Quando a Activity está retomada e ociosa e
 * o primeiro quadro foi entregue à janela, confere: a janela com o rótulo e o ícone do APK; o que a
 * janela mostra, fotografado das camadas dela, contra a imagem de referência do tamanho dela (que
 * depende da escala da tela do sistema), com a tolerância de [comparar]; o texto do recurso desenhado
 * na caixa que o layout mediu, o botão e o campo onde o layout os pôs e só o fundo da janela fora deles. Depois, sem nada mudar, nenhum
 * quadro novo por um período de repouso (quem chama mede a CPU entre os marcadores dele e responde
 * "medido" na entrada padrão); uma
 * invalidação dá um quadro; três invalidações antes do vsync dão um; e as transações de um quadro que
 * não sai são aplicadas a pedido. Fica parado no Looper até ler "encerrar" na entrada padrão.
 *
 * Argumentos: o APK da Instalação, a pasta das imagens de referência (hello-kotlin-LxA.png), a
 * pasta onde gravar a foto da janela e os segundos de repouso.
 */
object TestesDaJanelaNativa {
    private class AtividadesDoTeste(
        apk: ApkLido,
        configuracao: Configuration,
        private val tarefas: ServicoDeTarefas,
    ) : ServicoDeAtividades(apk, configuracao, tarefas) {
        override fun attachApplication(
            app: IApplicationThread,
            startSeq: Long,
        ) {
            super.attachApplication(app, startSeq)
            Looper.myQueue().addIdleHandler { !acompanhar(tarefas) }
            principal.postDelayed(desistir, PRAZO_MS)
        }
    }

    private const val PACOTE = "apkruntime.hello"
    private const val PRAZO_MS = 30_000L
    private const val INTERVALO_MS = 16L
    private const val LADO_DA_CAMADA_PX = 16

    /** Sem quadro novo por este tempo, a janela está parada. */
    private const val SEM_QUADRO_MS = 300L

    /** Diferença máxima por canal, em níveis de 0 a 255, que conta como pixel igual. */
    const val DIFERENCA_POR_CANAL = 2

    /** Fração máxima dos pixels que pode passar da diferença por canal. */
    const val FRACAO_DE_PIXELS_DIFERENTES = 0.001

    private val principal by lazy { Handler(Looper.getMainLooper()) }
    private lateinit var referencias: File
    private lateinit var saida: File
    private var repousoMs = 0L

    /** Sai da fila quando a Activity fica pronta: não acorda o processo no repouso medido. */
    private val desistir =
        Runnable {
            System.err.println(
                "FALHA: a Activity não ficou pronta com o primeiro quadro em ${PRAZO_MS / 1000} s; " +
                    "quadros entregues: ${Hospedeiro.quadrosEntregues()}",
            )
            exitProcess(1)
        }

    private fun falhar(e: Throwable): Nothing {
        System.err.println("FALHA: $e")
        e.printStackTrace()
        exitProcess(1)
    }

    /** Roda na fila da thread principal: no tratador de ociosidade até a Activity ficar pronta. */
    private fun acompanhar(tarefas: ServicoDeTarefas): Boolean {
        val ficha = tarefas.controlador.fichas().firstOrNull() ?: return false
        if (tarefas.controlador.estado(ficha) != ControladorDeAtividade.Estado.OCIOSA) return false
        val atividade = ActivityThread.currentActivityThread().getActivity(ficha) ?: return false
        if (!atividade.window.decorView.isLaidOut) return false
        principal.removeCallbacks(desistir)
        println("ok Activity retomada e ociosa: ${atividade.javaClass.name}")
        quandoParada(1) { conferirPrimeiroQuadro(atividade) }
        return true
    }

    /**
     * Espera ao menos [minimo] quadros entregues e nenhum quadro novo por [SEM_QUADRO_MS], sem
     * bloquear a thread principal, e chama [depois] com a contagem.
     */
    private fun quandoParada(
        minimo: Long,
        depois: (Long) -> Unit,
    ) {
        val limite = SystemClock.uptimeMillis() + PRAZO_MS
        var visto = -1L
        var desde = 0L
        lateinit var olhar: Runnable
        olhar =
            Runnable {
                val agora = SystemClock.uptimeMillis()
                val quadros = Hospedeiro.quadrosEntregues()
                if (quadros != visto) {
                    visto = quadros
                    desde = agora
                }
                when {
                    quadros >= minimo && agora - desde >= SEM_QUADRO_MS -> {
                        try {
                            depois(quadros)
                        } catch (e: Throwable) {
                            falhar(e)
                        }
                    }

                    agora > limite -> {
                        falhar(IllegalStateException("esperava $minimo quadros, entregues: $quadros"))
                    }

                    else -> {
                        principal.postDelayed(olhar, INTERVALO_MS)
                    }
                }
            }
        principal.post(olhar)
    }

    private fun conferirPrimeiroQuadro(atividade: Activity) {
        println("ok janela: ${Hospedeiro.descreverJanela()}")
        val foto = Hospedeiro.fotografar()
        println("ok o que a janela mostra: ${foto.width}x${foto.height}, ${comparar(foto, referencias, "hello-kotlin", saida)}")
        conferirLayout(atividade, foto)
        conferirRepouso(atividade)
    }

    /**
     * A foto da janela contra a referência [nome]-LxA.png do tamanho dela; a foto fica em [saida]. O
     * desenho é o do Skia na CPU, sem nada que varie de uma execução a outra (mesmo código, mesma
     * fonte, mesmo layout, sem animação nem cursor), e a janela o mostra sem converter: a foto sai igual
     * byte a byte. A tolerância só absorve arredondamento de borda com antisserrilhado se
     * o Skia mudar de caminho de rasterização (até [DIFERENCA_POR_CANAL] níveis por canal), e uma
     * fração ínfima de pixels ([FRACAO_DE_PIXELS_DIFERENTES], 0,1%, menos de mil pixels em 720 x
     * 1280) além disso; um glifo trocado, um elemento deslocado de um pixel ou outra cor passam
     * dela. A área [ignorada] fica de fora.
     */
    fun comparar(
        quadro: Bitmap,
        referencias: File,
        nome: String,
        saida: File,
        ignorada: Rect = Rect(),
    ): String {
        check(quadro.width == Tela.larguraPx && quadro.height == Tela.alturaPx) {
            "a janela mostra ${quadro.width}x${quadro.height}, e a tela do app é de ${Tela.larguraPx}x${Tela.alturaPx}"
        }
        val referencia = File(referencias, "$nome-${quadro.width}x${quadro.height}.png")
        saida.mkdirs()
        File(saida, referencia.name).outputStream().use { quadro.compress(Bitmap.CompressFormat.PNG, 100, it) }
        check(referencia.isFile) { "imagem de referência ausente: ${referencia.name}; a foto está em ${saida.path}" }
        val esperado = BitmapFactory.decodeFile(referencia.path) ?: error("referência ilegível: ${referencia.path}")
        check(esperado.width == quadro.width && esperado.height == quadro.height) {
            "referência de ${esperado.width}x${esperado.height}, quadro de ${quadro.width}x${quadro.height}"
        }
        val total = quadro.width * quadro.height
        val a = IntArray(total).also { quadro.getPixels(it, 0, quadro.width, 0, 0, quadro.width, quadro.height) }
        val b = IntArray(total).also { esperado.getPixels(it, 0, quadro.width, 0, 0, quadro.width, quadro.height) }
        var diferentes = 0
        var maior = 0
        for (i in 0 until total) {
            if (ignorada.contains(i % quadro.width, i / quadro.width)) continue
            val d = diferenca(a[i], b[i])
            if (d > maior) maior = d
            if (d > DIFERENCA_POR_CANAL) diferentes++
        }
        check(diferentes <= total * FRACAO_DE_PIXELS_DIFERENTES) {
            "$diferentes pixels diferem da referência em mais de $DIFERENCA_POR_CANAL níveis (maior diferença $maior)"
        }
        return "igual à referência ${referencia.name} ($diferentes pixels além de $DIFERENCA_POR_CANAL níveis, maior diferença $maior)"
    }

    private fun diferenca(
        p: Int,
        q: Int,
    ): Int =
        maxOf(
            abs(Color.red(p) - Color.red(q)),
            abs(Color.green(p) - Color.green(q)),
            abs(Color.blue(p) - Color.blue(q)),
            abs(Color.alpha(p) - Color.alpha(q)),
        )

    private fun caixa(vista: View): Rect {
        val local = IntArray(2).also { vista.getLocationInWindow(it) }
        return Rect(local[0], local[1], local[0] + vista.width, local[1] + vista.height)
    }

    /** Quantos pixels da área diferem do fundo em mais de um quarto da escala, e onde estão. */
    private fun tinta(
        quadro: Bitmap,
        area: Rect,
        fundo: Int,
    ): Pair<Int, Rect> {
        var pixels = 0
        val onde = Rect()
        for (y in area.top until area.bottom) {
            for (x in area.left until area.right) {
                if (diferenca(quadro.getPixel(x, y), fundo) > 64) {
                    pixels++
                    if (onde.isEmpty) onde.set(x, y, x + 1, y + 1) else onde.union(x, y)
                }
            }
        }
        return pixels to onde
    }

    /** O texto, o botão e o campo do app desenhados onde o layout os pôs, e só o fundo fora deles. */
    fun conferirLayout(
        atividade: Activity,
        quadro: Bitmap,
    ) {
        val layout =
            atividade.window.decorView
                .findViewById<ViewGroup>(android.R.id.content)
                .getChildAt(0) as ViewGroup
        val texto = layout.getChildAt(0) as TextView
        val botao = layout.getChildAt(1)
        val campo = layout.getChildAt(2)
        val fundo = quadro.getPixel(quadro.width / 2, quadro.height - 2)

        val saudacao = atividade.getString(atividade.resources.getIdentifier("saudacao", "string", PACOTE))
        check(texto.text.toString() == saudacao)
        val caixaDoTexto = caixa(texto)
        val linha = texto.layout
        val medida =
            Rect(
                caixaDoTexto.left + texto.totalPaddingLeft + linha.getLineLeft(0).toInt(),
                caixaDoTexto.top + texto.totalPaddingTop + linha.getLineTop(0),
                caixaDoTexto.left + texto.totalPaddingLeft + ceil(linha.getLineRight(0)).toInt(),
                caixaDoTexto.top + texto.totalPaddingTop + linha.getLineBottom(0),
            )
        val (pixelsDoTexto, ondeDoTexto) = tinta(quadro, caixaDoTexto, fundo)
        val cobertura = pixelsDoTexto.toDouble() / (medida.width() * medida.height())
        check(Rect(medida).apply { inset(-1, -1) }.contains(ondeDoTexto)) { "tinta do texto em $ondeDoTexto, fora da caixa medida $medida" }
        check(ondeDoTexto.width() >= medida.width() * 9 / 10) { "o texto ocupa ${ondeDoTexto.width()} px da linha de ${medida.width()} px" }
        check(cobertura in 0.03..0.6) { "cobertura do texto ${"%.3f".format(cobertura)}" }
        println(
            "ok texto \"$saudacao\" desenhado na caixa medida ${medida.width()}x${medida.height()}: " +
                "tinta em toda a linha, ${"%.0f".format(cobertura * 100)}% dos pixels",
        )

        val (pixelsDoBotao, ondeDoBotao) = tinta(quadro, caixa(botao), fundo)
        check(pixelsDoBotao >= caixa(botao).width() * caixa(botao).height() / 20) { "botão com $pixelsDoBotao pixels de tinta" }
        check(caixa(botao).contains(ondeDoBotao))
        println("ok botão desenhado na caixa do layout ${caixa(botao).width()}x${caixa(botao).height()}")

        val (pixelsDoCampo, _) = tinta(quadro, caixa(campo), fundo)
        check(pixelsDoCampo >= caixa(campo).width()) { "campo com $pixelsDoCampo pixels de tinta" }
        println("ok campo desenhado na caixa do layout ${caixa(campo).width()}x${caixa(campo).height()}")

        val abaixo = Rect(0, caixa(campo).bottom + 1, quadro.width, quadro.height)
        val (pixelsAbaixo, _) = tinta(quadro, abaixo, fundo)
        var outros = 0
        for (y in abaixo.top until abaixo.bottom) for (x in abaixo.left until abaixo.right) if (quadro.getPixel(x, y) != fundo) outros++
        check(pixelsAbaixo == 0 && outros == 0) { "abaixo do campo: $outros pixels diferentes do fundo" }
        println("ok abaixo das Views, só o fundo da janela")
    }

    private fun conferirRepouso(atividade: Activity) {
        val antes = Hospedeiro.quadrosEntregues()
        println("repouso: início")
        principal.postDelayed({
            val depois = Hospedeiro.quadrosEntregues()
            println("repouso: fim")
            System.out.flush()
            // O passo seguinte desenha, e a CPU dele não é do repouso: só começa depois de ele ser medido.
            check(readlnOrNull() == "medido") { "o repouso não foi medido" }
            check(depois == antes) { "${depois - antes} quadros entregues com o app parado" }
            println("ok parado ${repousoMs / 1000} s: nenhum quadro novo")
            val layout =
                atividade.window.decorView
                    .findViewById<ViewGroup>(android.R.id.content)
                    .getChildAt(0) as ViewGroup
            layout.invalidate()
            quandoParada(depois + 1) { umaInvalidacao ->
                check(umaInvalidacao == depois + 1) { "uma invalidação deu ${umaInvalidacao - depois} quadros" }
                println("ok uma invalidação, um quadro")
                for (i in 0 until layout.childCount) principal.post { layout.getChildAt(i).invalidate() }
                quandoParada(umaInvalidacao + 1) { tres ->
                    check(tres == umaInvalidacao + 1) { "três invalidações no mesmo intervalo deram ${tres - umaInvalidacao} quadros" }
                    println("ok três invalidações no mesmo intervalo, um quadro")
                    conferirQuadroQueNaoSai()
                    esperarEncerrar()
                }
            }
        }, repousoMs)
    }

    /** As transações guardadas para um quadro que não é desenhado são aplicadas a pedido; as seguintes esperam. */
    private fun conferirQuadroQueNaoSai() {
        val camada =
            SurfaceControl
                .Builder()
                .setName("teste")
                .setBLASTLayer()
                .setBufferSize(LADO_DA_CAMADA_PX, LADO_DA_CAMADA_PX)
                .setHidden(false)
                .build()
        val fila = BLASTBufferQueue("teste", true)
        fila.update(camada, LADO_DA_CAMADA_PX, LADO_DA_CAMADA_PX, PixelFormat.RGBA_8888)
        val superficie = fila.createSurface()
        val aplicadas = mutableListOf<Long>()
        for (quadro in 1L..3L) {
            val transacao = SurfaceControl.Transaction().addTransactionCompletedListener(Runnable::run) { aplicadas += quadro }
            fila.mergeWithNextTransaction(transacao, quadro)
        }
        check(aplicadas.isEmpty()) { "aplicadas antes do quadro: $aplicadas" }
        fila.applyPendingTransactions(2)
        check(aplicadas == listOf(1L, 2L)) { "aplicadas até o quadro 2: $aplicadas" }
        superficie.release()
        fila.destroy()
        camada.release()
        println("ok quadro que não sai: aplicadas as transações até ele, e as seguintes esperam")
    }

    private fun esperarEncerrar() {
        Thread {
            val linha = readlnOrNull()
            principal.post {
                println("ok encerrando a pedido do teste: $linha")
                exitProcess(if (linha == "encerrar") 0 else 1)
            }
        }.apply {
            isDaemon = true
            start()
        }
        println("ok parado no Looper da thread principal")
        System.out.flush()
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        referencias = File(argumentos[1])
        saida = File(argumentos[2])
        repousoMs = argumentos[3].toLong() * 1000
        checkNotNull(Hospedeiro.tela) { "o processo não tem hospedeiro de janela: rode pelo processo-do-app" }
        ProcessoDoApp.preparar(File(argumentos[0]), ::AtividadesDoTeste)
        ProcessoDoApp.executar()
    }
}
