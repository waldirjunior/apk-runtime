// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.fonts.SystemFonts
import android.graphics.text.TextRunShaper
import android.widget.EditText
import java.io.File
import java.util.Locale

/**
 * Teste das fontes de reserva do sistema (Degrau 1), dentro do Runtime, com o hospedeiro de janela:
 * para cada escrita, a fonte que o framework escolhe para o texto, com glifo e com tinta; a do
 * mesmo ideograma em japonês e em chinês; o emoji colorido e a sequência de emoji como um glifo só; e
 * o campo do app com japonês e emoji no quadro da janela. Mede quanto leva montar o mapa de fontes.
 *
 * Argumento: o APK da Instalação.
 */
object TestesDasFontes {
    private const val RESERVA = "/system/fonts/reserva/"
    private const val TAMANHO = 48f

    private val ESCRITAS =
        linkedMapOf(
            "árabe" to "مرحبا",
            "hebraico" to "שלום",
            "tailandês" to "สวัสดี",
            "hindi" to "नमस्ते",
            "tâmil" to "வணக்கம்",
            "armênio" to "Բարեւ",
            "georgiano" to "გამარჯობა",
            "japonês" to "こんにちは",
            "coreano" to "안녕하세요",
            "símbolos" to "✓☎",
        )

    /** Os arquivos das fontes dos glifos do texto; falha se um glifo é o ausente. */
    private fun fontes(
        texto: String,
        paint: Paint,
    ): Set<String> {
        val glifos = TextRunShaper.shapeTextRun(texto, 0, texto.length, 0, texto.length, 0f, 0f, false, paint)
        for (i in 0 until glifos.glyphCount()) {
            check(glifos.getGlyphId(i) != 0) { "\"$texto\": glifo $i ausente em ${glifos.getFont(i).file}" }
        }
        return (0 until glifos.glyphCount()).map { glifos.getFont(it).file!!.path }.toSet()
    }

    /** Quantos pixels o texto pinta, e quantos deles têm cor. */
    private fun tinta(
        texto: String,
        paint: Paint,
    ): Pair<Int, Int> {
        val largura = paint.measureText(texto).toInt() + 1
        val altura = (2 * TAMANHO).toInt()
        val imagem = Bitmap.createBitmap(largura, altura, Bitmap.Config.ARGB_8888)
        Canvas(imagem).drawText(texto, 0f, 1.5f * TAMANHO, paint)
        val pixels = IntArray(largura * altura).also { imagem.getPixels(it, 0, largura, 0, 0, largura, altura) }
        return pixels.count { Color.alpha(it) > 0 } to pixels.count(::comCor)
    }

    /** A cor no meio de um caractere que preenche o centro da caixa dele. */
    private fun centro(
        texto: String,
        paint: Paint,
    ): Int {
        val caixa = Rect().also { paint.getTextBounds(texto, 0, texto.length, it) }
        val imagem = Bitmap.createBitmap(caixa.width(), caixa.height(), Bitmap.Config.ARGB_8888)
        Canvas(imagem).drawText(texto, -caixa.left.toFloat(), -caixa.top.toFloat(), paint)
        return imagem.getPixel(caixa.width() / 2, caixa.height() / 2)
    }

    private fun comCor(pixel: Int): Boolean {
        val canais = listOf(Color.red(pixel), Color.green(pixel), Color.blue(pixel))
        return Color.alpha(pixel) > 0 && canais.max() - canais.min() > 64
    }

    private fun conferirEscritas(paint: Paint) {
        for ((escrita, texto) in ESCRITAS) {
            val fontes = fontes(texto, paint)
            check(fontes.all { it.startsWith(RESERVA) }) { "$escrita com $fontes" }
            val (pixels, _) = tinta(texto, paint)
            check(pixels > 100) { "$escrita com $pixels pixels de tinta" }
        }
        println("ok ${ESCRITAS.size} escritas com fonte do sistema, sem glifo ausente e com tinta")
        check(fontes("Olá", paint) == setOf("/system/fonts/Roboto-Regular.ttf"))
        println("ok o texto latino continua na Roboto")
    }

    private fun conferirIdioma(paint: Paint) {
        val ideograma = "直"
        val (japones, chines) =
            listOf(Locale.JAPAN, Locale.SIMPLIFIED_CHINESE).map {
                paint.textLocale = it
                fontes(ideograma, paint).single()
            }
        check(japones != chines) { "o mesmo arquivo para os dois idiomas: $japones" }
        check(tinta(ideograma, paint).first > 100) { "ideograma chinês sem tinta em $chines" }
        paint.textLocale = Locale.getDefault()
        println("ok o mesmo ideograma, com a fonte de cada idioma: ${File(japones).name} e ${File(chines).name}")
    }

    private fun conferirEmoji(paint: Paint) {
        val (pixels, coloridos) = tinta("😀", paint)
        check(coloridos > pixels / 2) { "emoji com $coloridos pixels coloridos de $pixels" }
        // Um círculo vermelho e um azul: com os canais trocados, um viraria o outro.
        for ((circulo, canal) in listOf("🔴" to Color::red, "🔵" to Color::blue)) {
            val centro = centro(circulo, paint)
            val outros = listOf<(Int) -> Int>(Color::red, Color::blue).filter { it != canal }
            check(outros.all { canal(centro) > it(centro) + 64 }) { "$circulo com a cor ${Integer.toHexString(centro)} no centro" }
        }
        val sequencia = "👩‍💻"
        val glifos = TextRunShaper.shapeTextRun(sequencia, 0, sequencia.length, 0, sequencia.length, 0f, 0f, false, paint)
        println("ok emoji colorido, de ${fontes("😀", paint).single()}; a sequência de três caracteres com ${glifos.glyphCount()} glifo(s)")
    }

    private fun AppEmTeste.conferirNaJanela() {
        val campo = naPrincipal { layout.getChildAt(2) as EditText }
        val quadros = Hospedeiro.quadrosEntregues()
        naPrincipal { campo.setText("日本語 😀") }
        esperarParada(quadros + 1)
        val area = caixa(campo)
        val quadro = Hospedeiro.ultimoQuadro()!!
        val pixels = IntArray(area.width() * area.height())
        quadro.getPixels(pixels, 0, area.width(), area.left, area.top, area.width(), area.height())
        val coloridos = pixels.count(::comCor)
        check(coloridos > 20) { "$coloridos pixels coloridos no campo" }
        println("ok japonês e emoji no campo do app, no quadro da janela")
    }

    private fun medir() {
        val inicio = System.nanoTime()
        val configuracao = SystemFonts.getSystemPreinstalledFontConfig()
        SystemFonts.buildSystemFallback(configuracao)
        val fim = System.nanoTime()
        println("medida: montar o mapa com ${configuracao.fontFamilies.size} famílias: ${"%.1f ms".format((fim - inicio) / 1e6)}")
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        AppEmTeste.rodar(File(argumentos[0])) {
            val paint = Paint().apply { textSize = TAMANHO }
            conferirEscritas(paint)
            conferirIdioma(paint)
            conferirEmoji(paint)
            conferirNaJanela()
            medir()
        }
    }
}
