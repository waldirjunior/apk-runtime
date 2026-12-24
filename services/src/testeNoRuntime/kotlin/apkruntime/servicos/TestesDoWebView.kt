// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.ComponentCallbacks
import android.content.res.Configuration
import android.graphics.Bitmap
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import android.widget.Button
import org.json.JSONTokener
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * Teste do WebView do hello-webview (Degrau 4), dentro do Runtime, com a janela nativa de teste: a página
 * do app na janela, com a barra nativa por cima; o que se digita ecoa na grade da página, com acentos; o
 * botão nativo funciona depois disso, a página recebe a mensagem dele e volta a receber o teclado; a
 * janela nova muda as colunas e as linhas da página. A foto da janela e o log do app são conferidos por
 * scripts/teste_webview.py.
 *
 * Argumentos: o APK da Instalação, a pasta em que as fotos da janela ficam e a escala da tela, seja qual
 * for a do monitor ligado.
 */
object TestesDoWebView {
    private const val TEXTO = "ação é útil"
    private const val BACKSPACE = 0x33
    private const val TECLA_A = 0x00
    private const val TECLA_Z = 0x06
    private const val TECLA_X = 0x07
    private const val TECLA_C = 0x08
    private const val TECLA_V = 0x09
    private const val CAMPO = "entrada.value"

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val (apk, pasta) = argumentos.take(2).map(::File)
        val escala = argumentos[2].toInt()
        Hospedeiro.sintetizarEscalaDoMonitor(escala.toDouble())
        AppEmTeste.rodar(apk) {
            val pagina = naPrincipal { checkNotNull(webView(layout)) }
            esperarPagina(pagina)
            esperarNaPagina(pagina, "[innerWidth, innerHeight, devicePixelRatio].join()", "\"360,640,$escala\"")
            val foto = fotografarParada()
            gravar(foto, File(pasta, "pagina.bgra"))
            println("ok a página na janela: ${foto.width}x${foto.height}")

            Hospedeiro.sintetizarFoco(true)
            clicar(caixa(pagina))
            esperar("a página com o foco") { pagina.isFocused }
            esperarNaPagina(pagina, "document.activeElement.id", "\"entrada\"")
            digitar(TEXTO)
            esperarNaPagina(pagina, ULTIMA_LINHA, "\"$TEXTO\"")
            println("ok texto digitado ecoa na grade: \"$TEXTO\"")
            for (apertada in listOf(true, false)) Hospedeiro.sintetizarTecla(apertada, BACKSPACE, "\u007f")
            esperarNaPagina(pagina, ULTIMA_LINHA, "\"${TEXTO.dropLast(1)}\"")
            println("ok Backspace chega à página como tecla")

            clicar(caixa(naPrincipal { checkNotNull(botao(layout)) }))
            esperarNaPagina(pagina, "linhas.at(-2)", "\"${TEXTO.dropLast(1)}aviso 1 do app\"")
            println("ok botão da barra nativa: a mensagem do app chega à página")
            digitar("de novo")
            esperarNaPagina(pagina, ULTIMA_LINHA, "\"de novo\"")
            println("ok a página continua com o teclado depois do botão")

            val texto = avaliar(pagina, CAMPO)
            val area = checkNotNull(Hospedeiro.areaDeTransferencia)
            comComando(TECLA_A, "a")
            esperarNaPagina(pagina, "entrada.selectionEnd - entrada.selectionStart === $CAMPO.length", "true")
            comComando(TECLA_C, "c")
            esperar("o texto da página na área de transferência") { area.ler() == textoDe(texto) }
            comComando(TECLA_X, "x")
            esperarNaPagina(pagina, CAMPO, "\"\"")
            comComando(TECLA_Z, "z")
            esperarNaPagina(pagina, CAMPO, texto)
            area.escrever("colado de fora ç")
            comComando(TECLA_V, "v")
            esperarNaPagina(pagina, "$CAMPO.endsWith('colado de fora ç')", "true")
            println("ok copiar, cortar, desfazer e colar com o Comando, no campo da página")

            avaliar(pagina, ROLAVEL)
            // O Chromium rola pela árvore do último quadro: a roda antes dele seria da página antiga.
            fotografarParada()
            rolar(pagina, paraBaixo = 100)
            esperarNaPagina(pagina, "[grade.scrollLeft, grade.scrollTop].join()", "\"0,100\"")
            rolar(pagina, paraBaixo = -30)
            rolar(pagina, paraADireita = 40)
            esperarNaPagina(pagina, "[grade.scrollLeft, grade.scrollTop].join()", "\"40,70\"")
            println("ok a roda rola a página, na distância que o sistema diz")
            avaliar(pagina, "desenhar()")

            avaliar(pagina, "window.mudancas = []; matchMedia('$ESCURO').onchange = (e) => mudancas.push(e.matches); 0")
            check(avaliar(pagina, "matchMedia('$ESCURO').matches") == "false") { "a página começa na aparência clara" }
            // O aviso sai com o quadro: ida e volta no mesmo quadro não são mudança nenhuma para a página.
            for ((escura, avisadas) in listOf(true to "true", false to "true,false")) {
                Hospedeiro.sintetizarEscura(escura)
                esperarNaPagina(pagina, "matchMedia('$ESCURO').matches", "$escura")
                esperarNaPagina(pagina, "mudancas.join()", "\"$avisadas\"")
            }
            check(naPrincipal { webView(layout) } === pagina) { "a Activity foi recriada" }
            println("ok prefers-color-scheme: a página segue o tema do app, na mesma página")

            val avisos = mutableListOf<Pair<Int, Int>>()
            naPrincipal {
                atividade.registerComponentCallbacks(
                    object : ComponentCallbacks {
                        override fun onConfigurationChanged(nova: Configuration) {
                            avisos += nova.screenWidthDp to nova.screenHeightDp
                        }

                        @Deprecated("Como no ComponentCallbacks do Android.")
                        override fun onLowMemory() = Unit
                    },
                )
            }
            for ((largura, altura) in listOf(640 to 480, 360 to 640)) {
                Hospedeiro.sintetizarTamanho(largura.toDouble(), altura.toDouble())
                esperarNaPagina(pagina, "[innerWidth, innerHeight].join('x')", "\"${largura}x$altura\"")
                esperarNaPagina(pagina, "document.getElementById('tamanho').textContent === `\${colunas} x \${visiveis}`", "true")
                println("ok janela de $largura x $altura dp: a grade tem ${avaliar(pagina, "`\${colunas} x \${visiveis}`")}")
            }
            check(naPrincipal { avisos.toList() } == listOf(640 to 480, 360 to 640)) { "a Activity foi avisada de $avisos" }
            println("ok a Activity que trata a mudança de tamanho recebe cada uma")

            // O motor roda neste processo, e também sabe tratar sinais.
            val estouros = listOf(encherAPilha(), naPrincipal(::encherAPilha))
            check(estouros.all { it }) { "a pilha cheia não virou StackOverflowError: $estouros" }
            esperarNaPagina(pagina, "1 + 1", "2")
            println("ok pilha cheia com o motor aberto: StackOverflowError, e a página continua")
        }
    }

    private fun descer(fundo: Int): Int = descer(fundo + 1) + 1

    private fun encherAPilha() =
        try {
            descer(0) < 0
        } catch (_: StackOverflowError) {
            true
        }

    /** A grade com mais conteúdo do que cabe nos dois sentidos. */
    private const val ROLAVEL =
        "grade.firstChild.style.cssText = 'width:2000px;height:3000px'; grade.scrollTo(0, 0)"

    private fun comComando(
        tecla: Int,
        letra: String,
    ) {
        Hospedeiro.sintetizarModificadoras(Hospedeiro.Modificadora.COMANDO)
        for (apertada in listOf(true, false)) {
            Hospedeiro.sintetizarTecla(apertada, tecla, "", letra, setOf(Hospedeiro.Modificadora.COMANDO))
        }
        Hospedeiro.sintetizarModificadoras()
    }

    /** O texto de um resultado de evaluateJavascript, que vem em JSON. */
    private fun textoDe(json: String) = JSONTokener(json).nextValue() as String

    /** Rola com o ponteiro no meio da página, em dp. */
    private fun AppEmTeste.rolar(
        pagina: WebView,
        paraADireita: Int = 0,
        paraBaixo: Int = 0,
    ) {
        val pontos = Tela.densidadeDpi / 160.0
        val area = caixa(pagina)
        Hospedeiro.sintetizarRolagem(
            area.centerX() / pontos,
            area.centerY() / pontos,
            -paraADireita.toDouble(),
            -paraBaixo.toDouble(),
            trackpad = true,
        )
    }

    private const val ESCURO = "(prefers-color-scheme: dark)"
    private const val ULTIMA_LINHA = "linhas.at(-1)"

    private inline fun <reified T : View> procurar(raiz: View): T? {
        val fila = ArrayDeque(listOf(raiz))
        while (true) {
            val vista = fila.removeFirstOrNull() ?: return null
            if (vista is T) return vista
            if (vista is ViewGroup) for (i in 0 until vista.childCount) fila += vista.getChildAt(i)
        }
    }

    private fun webView(raiz: View) = procurar<WebView>(raiz)

    private fun botao(raiz: View) = procurar<Button>(raiz)

    /** A foto da janela depois que ela para de mudar: os quadros da página não passam pelo app. */
    private fun fotografarParada(): Bitmap {
        var anterior = Hospedeiro.fotografar()
        repeat(TENTATIVAS) {
            Thread.sleep(PARADA_MS)
            val foto = Hospedeiro.fotografar()
            if (foto.sameAs(anterior)) return foto
            anterior = foto
        }
        error("a janela não parou de mudar")
    }

    /** Os pixels da foto em BGRA, que é a ordem dos bytes de um ARGB inteiro neste processador. */
    private fun gravar(
        foto: Bitmap,
        destino: File,
    ) {
        val pixels = IntArray(foto.width * foto.height)
        foto.getPixels(pixels, 0, foto.width, 0, 0, foto.width, foto.height)
        val bytes = ByteBuffer.allocate(pixels.size * Int.SIZE_BYTES).order(ByteOrder.LITTLE_ENDIAN)
        bytes.asIntBuffer().put(pixels)
        destino.writeBytes(bytes.array())
    }

    private const val PARADA_MS = 300L
    private const val TENTATIVAS = 50
}
