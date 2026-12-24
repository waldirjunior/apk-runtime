package apkruntime.servicos

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.drawable.GradientDrawable
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.TextView
import java.io.File
import kotlin.math.abs

/**
 * Teste da área que cada quadro redesenha (patches/frameworks/base/0080), dentro do Runtime, com o
 * hospedeiro de janela. As Views ficam num pai que não recorta os filhos, como todas as do React Native:
 * a que se move declara a área do que desenha, e não a janela inteira.
 *
 * Cada passo muda uma coisa e compara a janela com a mesma tela redesenhada por inteiro, pixel a pixel:
 * uma área menor do que devia deixa um rastro ou um pedaço velho. Os que o hwui consegue medir também
 * precisam redesenhar pouco.
 *
 * Argumento: o APK da Instalação.
 */
object TestesDaAreaRedesenhada {
    private const val LADO = 40

    /** Desenha dentro e fora dos limites dela, com o que o canvas mede de jeitos diferentes. */
    private class ForaDosLimites(
        contexto: Context,
    ) : View(contexto) {
        private val tinta = Paint(Paint.ANTI_ALIAS_FLAG)
        private val imagem = Bitmap.createBitmap(12, 12, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.MAGENTA) }
        private val curva =
            Path().apply {
                moveTo(-30f, 50f)
                cubicTo(0f, 90f, 40f, 90f, 70f, 45f)
            }

        /** Sem isto, com transparência ela iria para uma camada. As do React Native respondem o mesmo. */
        override fun hasOverlappingRendering() = false

        override fun onDraw(tela: Canvas) {
            tinta.style = Paint.Style.FILL
            tinta.color = Color.RED
            tela.drawRect(-15f, -15f, 10f, 10f, tinta)
            tela.drawBitmap(imagem, 45f, -20f, null)
            tinta.style = Paint.Style.STROKE
            tinta.strokeWidth = 5f
            tinta.color = Color.BLUE
            tela.drawPath(curva, tinta)
            tela.drawArc(5f, 5f, 35f, 35f, 0f, 250f, false, tinta)
            tinta.strokeWidth = 0f
            tela.save()
            tela.rotate(30f)
            tela.drawLine(-20f, 60f, 60f, 60f, tinta)
            tela.restore()
        }
    }

    private class Cena(
        contexto: Context,
    ) {
        private fun fundo(
            forma: Int,
            cor: Int,
        ) = GradientDrawable().apply {
            shape = forma
            setColor(Color.TRANSPARENT)
            setStroke(4, cor)
        }

        private fun lugar(
            x: Int,
            y: Int,
        ) = FrameLayout.LayoutParams(LADO, LADO).apply {
            leftMargin = x
            topMargin = y
        }

        private fun solto(contexto: Context) =
            FrameLayout(contexto).apply {
                clipChildren = false
                clipToPadding = false
            }

        val anel = solto(contexto).apply { background = fundo(GradientDrawable.RECTANGLE, Color.rgb(170, 100, 0)) }
        val fora = ForaDosLimites(contexto)
        val neto = ForaDosLimites(contexto)
        val grupo = solto(contexto).apply { addView(neto, lugar(30, 20)) }
        val sombra =
            View(contexto).apply {
                setBackgroundColor(Color.WHITE)
                elevation = 12f
            }
        val camada = solto(contexto).apply { background = fundo(GradientDrawable.OVAL, Color.GREEN) }
        val texto = TextView(contexto).apply { text = "ação" }
        val outroGrupo = solto(contexto)
        val palco =
            solto(contexto).apply {
                setBackgroundColor(Color.LTGRAY)
                addView(anel, lugar(20, 20))
                addView(fora, lugar(120, 60))
                addView(grupo, lugar(220, 40))
                addView(sombra, lugar(60, 180))
                addView(camada, lugar(160, 200))
                addView(texto, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT))
                addView(outroGrupo, lugar(40, 300))
            }
    }

    private class Passo(
        val nome: String,
        /** Quantos pixels o quadro pode redesenhar; nulo quando o hwui não mede o que mudou. */
        val limite: Int?,
        val mudar: Cena.(Int) -> Unit,
    )

    private val PASSOS =
        listOf(
            Passo("um anel no fundo da View gira", 9_000) { anel.rotation = 23f * it },
            Passo("uma View que desenha fora dos limites anda", 40_000) {
                fora.translationX = 9f * it
                fora.translationY = 5f * it
            },
            Passo("um grupo cresce com o filho que desenha fora dele", 90_000) {
                grupo.scaleX = 1 + it / 5f
                grupo.scaleY = 1 + it / 8f
            },
            Passo("o filho anda dentro do grupo que gira", 120_000) {
                grupo.rotation = 11f * it
                neto.translationX = -7f * it
            },
            Passo("uma View some e volta", 40_000) { fora.alpha = if (it % 2 == 0) 0f else 0.6f },
            Passo("uma View que o hwui põe numa camada some e volta", null) { anel.alpha = if (it % 2 == 0) 0f else 0.6f },
            Passo("uma View com sombra anda", null) { sombra.translationX = 13f * it },
            Passo("uma View numa camada anda", null) {
                camada.setLayerType(View.LAYER_TYPE_HARDWARE, null)
                camada.translationY = -11f * it
            },
            Passo("uma View inclina em perspectiva", null) {
                fora.alpha = 1f
                fora.rotationY = 17f * it
            },
            Passo("um texto anda", null) { texto.translationY = 15f * it },
            Passo("o filho troca de pai e de lugar no mesmo quadro", null) {
                val (de, para) = if (neto.parent === grupo) grupo to outroGrupo else outroGrupo to grupo
                de.removeView(neto)
                neto.translationX = 21f * it
                para.addView(neto)
            },
            Passo("uma View sai e outra entra", null) {
                if (it % 2 == 1) palco.removeView(anel) else palco.addView(anel)
            },
        )

    private const val VEZES = 4

    private fun primeiraDiferenca(
        a: Bitmap,
        b: Bitmap,
    ): String {
        val area = Rect()
        var maior = 0
        for (y in 0 until a.height) {
            for (x in 0 until a.width) {
                val (p, q) = a.getPixel(x, y) to b.getPixel(x, y)
                if (p == q) continue
                area.union(x, y, x + 1, y + 1)
                maior =
                    maxOf(maior, abs(Color.red(p) - Color.red(q)), abs(Color.green(p) - Color.green(q)), abs(Color.blue(p) - Color.blue(q)))
            }
        }
        return "diferença em $area, de até $maior níveis"
    }

    /** O quadro que a mudança produz, e quantos pixels ele redesenhou. */
    private fun AppEmTeste.quadroDepoisDe(
        oQue: String,
        mudar: () -> Unit,
    ): Pair<Bitmap, Long> {
        val (quadros, pixels) = Hospedeiro.quadrosEntregues() to Hospedeiro.pixelsRedesenhados()
        naPrincipal(mudar)
        esperar("um quadro para \"$oQue\"") { Hospedeiro.quadrosEntregues() > quadros }
        esperarParada(quadros + 1)
        val entregues = Hospedeiro.quadrosEntregues() - quadros
        return Hospedeiro.fotografar() to (Hospedeiro.pixelsRedesenhados() - pixels) / entregues
    }

    private fun AppEmTeste.conferir(
        passo: Passo,
        cena: Cena,
    ) {
        var maior = 0L
        for (vez in 1..VEZES) {
            val (parcial, redesenhados) = quadroDepoisDe("${passo.nome}, vez $vez") { passo.mudar(cena, vez) }
            val (inteiro, todos) = quadroDepoisDe("tela inteira") { atividade.window.decorView.invalidate() }
            check(todos == inteiro.width.toLong() * inteiro.height) { "o quadro de comparação redesenhou só $todos pixels" }
            check(parcial.sameAs(inteiro)) { "${passo.nome}, vez $vez: ${primeiraDiferenca(parcial, inteiro)}" }
            maior = maxOf(maior, redesenhados)
        }
        check(passo.limite == null || maior <= passo.limite) { "${passo.nome}: $maior pixels redesenhados num quadro" }
        println("ok ${passo.nome}: igual à tela redesenhada por inteiro${if (passo.limite == null) "" else ", com pouca área"}")
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        AppEmTeste.rodar(File(argumentos[0])) {
            val cena = naPrincipal { Cena(atividade).also { atividade.setContentView(it.palco) } }
            esperarParada(1)
            for (passo in PASSOS) conferir(passo, cena)
            Hospedeiro.sintetizarFechar(sair = false)
            Thread.sleep(Long.MAX_VALUE)
        }
    }
}
