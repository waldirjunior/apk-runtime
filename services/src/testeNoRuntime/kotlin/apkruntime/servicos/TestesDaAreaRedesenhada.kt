// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.RenderEffect
import android.graphics.RenderNode
import android.graphics.Shader
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.TextView
import java.io.File
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * Teste da área que cada quadro redesenha (patches/frameworks/base/0080), dentro do Runtime, com o
 * hospedeiro de janela. As Views ficam num pai que não recorta os filhos, como todas as do React Native:
 * a que se move declara a área do que desenha, e não a janela inteira.
 *
 * Cada passo muda uma coisa e compara a janela com a mesma tela redesenhada por inteiro, pixel a pixel:
 * uma área menor do que devia deixa um rastro ou um pedaço velho. O quadro repinta também o que o buffer
 * perdeu enquanto estava fora da tela, num retângulo só. Por isso, antes de cada mudança, uns quadros que
 * só mudam um ponto no meio da View deixam todos os buffers em dia: depois de um quadro inteiro, ou de um
 * ponto longe dali, a mudança repintaria quase tudo, e o teste não provaria nada.
 *
 * Argumento: o APK da Instalação.
 */
object TestesDaAreaRedesenhada {
    private const val LADO = 40
    private const val PONTO = 8
    private const val SEM_QUADRO_MS = 100L
    private const val VEZES = 4
    private const val MUITAS = 70
    private const val LARGURA_DP = 360.0
    private const val ALTURA_DP = 640.0

    /** Quantos quadros seguidos só com o ponto deixam em dia todos os buffers da superfície. */
    private const val QUADROS_DO_PONTO = 4
    private const val MAXIMO_DE_QUADROS_DO_PONTO = 40
    private const val LIMITE_DO_PONTO = (PONTO + 4) * (PONTO + 4)

    /** Um grupo que não recorta os filhos e que não vai para uma camada quando fica transparente, como os do React Native. */
    private class Solto(
        contexto: Context,
    ) : FrameLayout(contexto) {
        init {
            clipChildren = false
            clipToPadding = false
        }

        override fun hasOverlappingRendering() = false

        /**
         * Passa um filho para [outro] como o RecyclerView faz, sem remontar: removeView e addView pedem
         * um layout, que grava de novo as listas de todos os ancestrais e redesenha a janela inteira.
         */
        fun passar(
            vista: View,
            outro: Solto,
        ) {
            outro.invalidate()
            detachViewFromParent(vista)
            invalidate()
            outro.attachViewToParent(vista, -1, vista.layoutParams)
        }
    }

    /** Desenha dentro e fora dos limites dela, com o que o canvas mede de jeitos diferentes. */
    private class ForaDosLimites(
        contexto: Context,
    ) : View(contexto) {
        private val tinta = Paint(Paint.ANTI_ALIAS_FLAG)
        var larguraDaCurva = 5f
        private val imagem = Bitmap.createBitmap(12, 12, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.MAGENTA) }
        private val curva =
            Path().apply {
                moveTo(-30f, 50f)
                cubicTo(0f, 90f, 40f, 90f, 70f, 45f)
            }

        override fun hasOverlappingRendering() = false

        override fun onDraw(tela: Canvas) {
            tinta.style = Paint.Style.FILL
            tinta.color = Color.RED
            tela.drawRect(-15f, -15f, 10f, 10f, tinta)
            tela.drawBitmap(imagem, 45f, -20f, null)
            tinta.style = Paint.Style.STROKE
            tinta.strokeWidth = larguraDaCurva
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

    /**
     * Traços que na tela ficam com menos de um pixel, num pai muito reduzido. Na borda fica só o de
     * espessura zero, que o Skia desenha com um pixel em qualquer escala.
     */
    private class Tracos(
        contexto: Context,
    ) : View(contexto) {
        private val tinta = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }

        override fun onDraw(tela: Canvas) {
            tinta.strokeWidth = 0f
            tela.drawLine(0f, 0f, 600f, 330f, tinta)
            tela.drawRect(0f, 0f, 600f, 600f, tinta)
            tinta.strokeWidth = 3f
            tela.drawLine(100f, 500f, 500f, 100f, tinta)
            tela.drawOval(100f, 100f, 500f, 500f, tinta)
        }
    }

    /**
     * Dois nós em camada, feitos com a API pública de RenderNode, que muda o tamanho de um nó sem gravar de
     * novo o que ele desenha. Uma View que muda de tamanho sempre se grava de novo.
     */
    private class NosEmCamada(
        contexto: Context,
    ) : View(contexto) {
        private val canto = RenderNode("canto").apply { setPosition(CANTO, CANTO, CANTO + PONTO, CANTO + PONTO) }
        private val queEncolhe = RenderNode("que encolhe")
        private val vizinho = RenderNode("vizinho").apply { setPosition(0, GRANDE, LADO, GRANDE + LADO) }
        private var cor = Color.RED

        override fun hasOverlappingRendering() = false

        private fun emCamadas(sim: Boolean) {
            queEncolhe.setUseCompositingLayer(sim, null)
            vizinho.setUseCompositingLayer(sim, null)
        }

        fun crescerEmCamadas() {
            emCamadas(true)
            queEncolhe.setPosition(0, 0, GRANDE, GRANDE)
        }

        /** Muda o que está no canto do nó grande, que o tamanho pequeno deixa de fora. */
        fun mudarOCanto(vez: Int) {
            canto.translationX = 2f * vez
        }

        fun encolherEMudarOVizinho(vez: Int) {
            queEncolhe.setPosition(0, 0, PEQUENO, PEQUENO)
            cor = Color.rgb(60 * vez, 0, 200)
            gravar(vizinho) { it.drawColor(cor) }
        }

        private fun gravar(
            no: RenderNode,
            desenhar: (Canvas) -> Unit,
        ) {
            desenhar(no.beginRecording())
            no.endRecording()
        }

        /** Sem camada: a tela redesenhada por inteiro não passa pelo que o passo confere. */
        override fun onDraw(tela: Canvas) {
            emCamadas(false)
            gravar(canto) { it.drawColor(Color.BLACK) }
            gravar(queEncolhe) {
                it.drawColor(Color.YELLOW)
                it.drawRenderNode(canto)
            }
            gravar(vizinho) { it.drawColor(cor) }
            tela.drawRenderNode(queEncolhe)
            tela.drawRenderNode(vizinho)
        }

        companion object {
            /** Os dois tamanhos cabem na mesma superfície: a camada só é refeita quando ela muda. */
            const val GRANDE = 120
            const val PEQUENO = 70
            const val CANTO = 90
        }
    }

    private class Cena(
        private val contexto: Context,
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
            lado: Int = LADO,
        ) = FrameLayout.LayoutParams(lado, lado).apply {
            leftMargin = x
            topMargin = y
        }

        private fun novoAnel() = Solto(contexto).apply { background = fundo(GradientDrawable.RECTANGLE, Color.rgb(170, 100, 0)) }

        private fun cheia(cor: Int) = View(contexto).apply { setBackgroundColor(cor) }

        val anel = novoAnel()
        val fora = ForaDosLimites(contexto)
        val neto = ForaDosLimites(contexto)
        val grupo = Solto(contexto).apply { addView(neto, lugar(30, 20)) }
        val sombra = cheia(Color.WHITE).apply { elevation = 12f }
        val camada = Solto(contexto).apply { background = fundo(GradientDrawable.OVAL, Color.GREEN) }
        val anelNaCamada = novoAnel()
        val grupoNaCamada =
            Solto(contexto).apply {
                setLayerType(View.LAYER_TYPE_HARDWARE, null)
                addView(anelNaCamada, lugar(20, 20))
            }
        val texto = TextView(contexto).apply { text = "ação" }

        private fun emCamada(vista: View) = vista.apply { setLayerType(View.LAYER_TYPE_HARDWARE, null) }

        val camadaDeDentro = emCamada(cheia(Color.RED))

        /** O pai recorta a camada: a que não é recortada já redesenha a janela inteira quando muda. */
        val grupoNaCamadaPronta = Solto(contexto)
        val camadaPronta = emCamada(FrameLayout(contexto).apply { addView(grupoNaCamadaPronta, lugar(0, 0, 80)) })
        val paiDaCamadaPronta = FrameLayout(contexto).apply { addView(camadaPronta, lugar(0, 0, 80)) }

        val nosEmCamada = NosEmCamada(contexto)

        val filhoDaCamadaDeFora = cheia(Color.BLUE)
        val camadaDeFora = emCamada(Solto(contexto)) as Solto

        /** Mais Views do que o percurso da área visita, todas fora dos limites do grupo. */
        val cheio =
            Solto(contexto).apply {
                repeat(MUITAS) { addView(cheia(Color.rgb(3 * it, 90, 60)), lugar(5 * (it % 10), 50 + 5 * (it / 10), 4)) }
            }

        /** O filho recorta os próprios filhos e tem um desfoque, que desenha fora dele. */
        private val desfocado =
            FrameLayout(contexto).apply {
                addView(cheia(Color.BLUE), lugar(0, 0))
                setRenderEffect(RenderEffect.createBlurEffect(12f, 12f, Shader.TileMode.DECAL))
                alpha = 0.9f
            }
        val paiDoDesfocado = Solto(contexto).apply { addView(FrameLayout(contexto).apply { addView(desfocado, lugar(0, 0)) }, lugar(0, 0)) }

        /** Um ripple sem limites desenha no fundo de quem está acima, fora do grupo que recorta. */
        val ondulado =
            View(contexto).apply { background = RippleDrawable(ColorStateList.valueOf(Color.argb(200, 0, 0, 200)), null, null) }
        val avoDoOndulado =
            Solto(contexto).apply {
                addView(FrameLayout(contexto).apply { addView(ondulado, lugar(0, 0)) }, lugar(0, 0))
            }

        val outroGrupo = Solto(contexto)
        val tracos = Tracos(contexto)
        val reduzido =
            Solto(contexto).apply {
                scaleX = 0.1f
                scaleY = 0.1f
                pivotX = 0f
                pivotY = 0f
                addView(tracos, lugar(0, 0, 600))
            }

        /**
         * [quemSai] troca de pai no quadro em que o avô dele some, e o pai novo é visitado antes. O pai novo
         * fica à direita: o quadro repinta um retângulo só, que de outro lado cobriria o rastro.
         */
        val quemSai = cheia(Color.CYAN)
        val paiAntigo = Solto(contexto).apply { addView(quemSai, lugar(0, 0)) }
        val avoAntigo = Solto(contexto).apply { addView(paiAntigo, lugar(10, 10)) }
        val paiNovo = Solto(contexto)

        /** Outra janela do app, que fica em cima do canto da primeira. */
        val outraJanela: Solto by lazy {
            Solto(contexto).also {
                val lugar = WindowManager.LayoutParams(60, 60, WindowManager.LayoutParams.TYPE_APPLICATION_PANEL, 0, PixelFormat.OPAQUE)
                lugar.gravity = Gravity.BOTTOM or Gravity.END
                contexto.getSystemService(WindowManager::class.java).addView(it, lugar)
            }
        }

        val ponto = cheia(Color.DKGRAY)
        val ondeOPonto = FrameLayout(contexto).apply { addView(ponto, lugar(0, 0, PONTO)) }
        val palco =
            Solto(contexto).apply {
                setBackgroundColor(Color.LTGRAY)
                addView(paiNovo, lugar(260, 520, 80))
                addView(avoAntigo, lugar(150, 520, 60))
                addView(anel, lugar(20, 20))
                addView(fora, lugar(120, 60))
                addView(grupo, lugar(220, 40))
                addView(sombra, lugar(60, 180))
                addView(camada, lugar(160, 200))
                addView(grupoNaCamada, lugar(250, 190, 80))
                addView(texto, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT))
                addView(paiDoDesfocado, lugar(60, 330))
                addView(avoDoOndulado, lugar(200, 350))
                addView(reduzido, lugar(250, 440))
                addView(outroGrupo, lugar(150, 440))
                addView(camadaDeFora.apply { addView(filhoDaCamadaDeFora, lugar(0, 0)) }, lugar(20, 420, 80))
                addView(cheio, lugar(80, 250))
                addView(paiDaCamadaPronta, lugar(250, 190, 80))
                addView(nosEmCamada, lugar(20, 240, NosEmCamada.GRANDE + LADO))
                addView(ondeOPonto, lugar(0, 0, PONTO))
            }

        /** Se ainda falta alguma mudança do passo: um quadro que não é desenhado não aparece na contagem. */
        var mudando = false
            private set

        /** Cada mudança num quadro, um depois do outro. */
        fun emQuadrosSeguidos(vararg mudancas: () -> Unit) {
            mudando = true
            palco.postOnAnimation {
                val depois = mudancas.drop(1)
                mudando = depois.isNotEmpty()
                mudancas.first()()
                if (depois.isNotEmpty()) emQuadrosSeguidos(*depois.toTypedArray())
            }
        }

        /** [mostrar] roda no quadro em que a janela já tem o tamanho novo. */
        fun mudarOTamanho(
            vez: Int,
            mostrar: () -> Unit,
        ) {
            mudando = true
            palco.addOnLayoutChangeListener(
                object : View.OnLayoutChangeListener {
                    override fun onLayoutChange(
                        vista: View,
                        esquerda: Int,
                        topo: Int,
                        direita: Int,
                        base: Int,
                        esquerdaAntes: Int,
                        topoAntes: Int,
                        direitaAntes: Int,
                        baseAntes: Int,
                    ) {
                        if (direita == direitaAntes && base == baseAntes) return
                        palco.removeOnLayoutChangeListener(this)
                        mostrar()
                        mudando = false
                    }
                },
            )
            val aMais = 20.0 * (vez % 2)
            Hospedeiro.sintetizarTamanho(LARGURA_DP + aMais, ALTURA_DP + aMais)
        }
    }

    private class Passo(
        val nome: String,
        /** A View que muda, em cujo meio fica o ponto. */
        val alvo: Cena.() -> View,
        /** Quantos pixels o quadro pode repintar; nulo quando o hwui não mede o que mudou. */
        val limite: Int?,
        val preparar: Cena.() -> Unit = {},
        /** As outras Views do palco de que o passo precisa. */
        val outras: Cena.() -> List<View> = { emptyList() },
        val mudar: Cena.(Int) -> Unit,
    )

    private val PASSOS =
        listOf(
            Passo("um anel no fundo da View gira", { anel }, 9_000) { anel.rotation = 23f * it },
            Passo("uma View que desenha fora dos limites anda", { fora }, 40_000) {
                fora.translationX = 9f * it
                fora.translationY = 5f * it
            },
            Passo("um grupo cresce com o filho que desenha fora dele", { grupo }, 90_000) {
                grupo.scaleX = 1 + it / 5f
                grupo.scaleY = 1 + it / 8f
            },
            Passo("o filho anda dentro do grupo que gira", { grupo }, 120_000) {
                grupo.rotation = 11f * it
                neto.translationX = -7f * it
            },
            Passo("uma View some e volta", { fora }, 40_000) { fora.alpha = if (it % 2 == 1) 0f else 0.6f },
            Passo("traços de menos de um pixel andam", { tracos }, 25_000) {
                reduzido.translationX = 3.3f * it
                reduzido.translationY = 1.7f * it
            },
            Passo("um anel gira dentro de uma camada", { anelNaCamada }, 30_000) { anelNaCamada.rotation = 31f * it },
            Passo("uma View com sombra anda", { sombra }, null) { sombra.translationX = 13f * it },
            Passo("uma View numa camada anda", { camada }, null) {
                camada.setLayerType(View.LAYER_TYPE_HARDWARE, null)
                camada.translationY = -11f * it
            },
            Passo("uma camada muda escondida, e volta com outra dentro", { camadaDeFora }, null) {
                emQuadrosSeguidos(
                    {
                        camadaDeFora.removeView(camadaDeDentro)
                        camadaDeFora.alpha = 0f
                    },
                    { filhoDaCamadaDeFora.translationX = 8f * it },
                    {
                        camadaDeFora.addView(camadaDeDentro, FrameLayout.LayoutParams(LADO / 2, LADO / 2))
                        camadaDeFora.alpha = 1f
                    },
                )
            },
            Passo("o desenho para com camadas por desenhar, e volta", { camadaDeFora }, null) {
                val desenho = checkNotNull(palco.threadedRenderer)
                emQuadrosSeguidos(
                    { camadaDeFora.removeView(camadaDeDentro) },
                    {
                        desenho.setStopped(true)
                        filhoDaCamadaDeFora.translationX = 8f * it
                    },
                    { camadaDeFora.addView(camadaDeDentro, FrameLayout.LayoutParams(LADO / 2, LADO / 2)) },
                    {
                        desenho.setStopped(false)
                        filhoDaCamadaDeFora.translationY = 5f * it
                    },
                )
            },
            Passo("a janela muda de tamanho com uma camada por desenhar", { camadaDeFora }, null) { vez ->
                emQuadrosSeguidos(
                    { camadaDeFora.alpha = 0f },
                    { filhoDaCamadaDeFora.translationX = 8f * vez },
                    { mudarOTamanho(vez) { camadaDeFora.alpha = 1f } },
                )
            },
            Passo(
                "uma camada encolhe com o que mudou fora do tamanho novo",
                { nosEmCamada },
                null,
                outras = { listOf(sombra) },
            ) {
                emQuadrosSeguidos(
                    {
                        nosEmCamada.crescerEmCamadas()
                        nosEmCamada.translationX = 2f
                    },
                    { nosEmCamada.alpha = 0f },
                    {
                        nosEmCamada.mudarOCanto(it)
                        nosEmCamada.translationX = 1f
                    },
                    {
                        nosEmCamada.encolherEMudarOVizinho(it)
                        nosEmCamada.translationX = 0f
                        nosEmCamada.alpha = 1f
                        sombra.translationX = -7f * it
                    },
                )
            },
            Passo("anda um grupo com mais Views do que a área mede", { cheio }, null) { cheio.translationX = 14f * it },
            Passo("uma View inclina em perspectiva", { fora }, null) { fora.rotationY = 17f * it },
            Passo("um texto anda", { texto }, null) { texto.translationY = 15f * it },
            Passo("anda o pai de quem recorta e tem desfoque", { paiDoDesfocado }, null) { paiDoDesfocado.translationX = 25f * it },
            Passo("anda o avô de um ripple que desenha fora do grupo", { avoDoOndulado }, null, { ondulado.isPressed = true }) {
                avoDoOndulado.translationX = -20f * it
            },
            Passo("o filho troca de pai e de lugar no mesmo quadro", { neto }, null, outras = { listOf(outroGrupo) }) {
                val (de, para) = if (neto.parent === grupo) grupo to outroGrupo else outroGrupo to grupo
                de.passar(neto, para)
                neto.translationX = 21f * it
            },
            Passo("o filho vai para uma camada feita antes do quadro", { paiDaCamadaPronta }, null, outras = { listOf(grupo) }) {
                if (neto.parent === grupo) {
                    grupo.passar(neto, grupoNaCamadaPronta)
                    neto.translationY = 150f
                    camadaPronta.buildLayer()
                } else {
                    grupoNaCamadaPronta.passar(neto, grupo)
                    neto.translationY = 0f
                }
            },
            Passo("o filho troca de pai no quadro em que o avô some", { quemSai }, null, outras = { listOf(paiNovo) }) {
                val some = it % 2 == 1
                if (some) paiAntigo.passar(quemSai, paiNovo) else paiNovo.passar(quemSai, paiAntigo)
                quemSai.translationX = if (some) 30f else 0f
                avoAntigo.alpha = if (some) 0f else 1f
            },
            Passo("uma View redesenha o que tem fora dos limites", { fora }, 40_000, { fora.rotationY = 0f }) {
                fora.larguraDaCurva = 5f + 4 * it
                fora.invalidate()
            },
            Passo("um grupo grava de novo a lista em que o filho andou", { grupo }, 120_000) {
                neto.translationY = 6f * it
                grupo.invalidate()
            },
            Passo("uma View sai e volta para o pai", { anel }, null) {
                if (it % 2 == 1) palco.removeView(anel) else palco.addView(anel)
            },
            Passo("o filho vai para outra janela, desenhada antes", { grupo }, null, { outraJanela.requestLayout() }) {
                val (de, para) = if (neto.parent === grupo) grupo to outraJanela else outraJanela to grupo
                de.passar(neto, para)
                neto.translationX = if (para === grupo) 0f else -120f
            },
        )

    /**
     * Só as Views do passo aparecem. O traço de outra View que a borda da área repintada corta ao meio
     * sai com a suavização um pouco diferente, o que não é rastro.
     */
    private fun Cena.mostrarSo(vistas: List<View>) {
        for (i in 0 until palco.childCount) {
            val filho = palco.getChildAt(i)
            filho.visibility = if (filho === ondeOPonto || filho in vistas) View.VISIBLE else View.INVISIBLE
        }
    }

    private fun Cena.noPalco(vista: View): View = generateSequence(vista) { it.parent as? View }.first { it.parent === palco }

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

    /** Quantos pixels foram repintados por quadro nos quadros que a mudança produz. */
    private fun AppEmTeste.repintadosPor(
        cena: Cena,
        oQue: String,
        mudar: () -> Unit,
    ): Long {
        val (quadros, pixels) = Hospedeiro.quadrosEntregues() to Hospedeiro.pixelsRepintados()
        naPrincipal(mudar)
        esperar("o fim de \"$oQue\"") { !cena.mudando }
        esperar("um quadro para \"$oQue\"") { Hospedeiro.quadrosEntregues() > quadros }
        esperarParada(quadros + 1, SEM_QUADRO_MS)
        return (Hospedeiro.pixelsRepintados() - pixels) / (Hospedeiro.quadrosEntregues() - quadros)
    }

    /** Quadros que só repintam o ponto, no meio do [alvo], até nenhum buffer ter perdido mais do que isso. */
    private fun AppEmTeste.porOsBuffersEmDia(
        cena: Cena,
        alvo: View,
    ) {
        naPrincipal {
            val meio = floatArrayOf(alvo.width / 2f, alvo.height / 2f)
            val palco = IntArray(2).also(cena.palco::getLocationOnScreen)
            if (alvo.isAttachedToWindow) Matrix().also(alvo::transformMatrixToGlobal).mapPoints(meio)
            cena.ondeOPonto.translationX = (meio[0] - palco[0] - PONTO / 2).roundToInt().toFloat()
            cena.ondeOPonto.translationY = (meio[1] - palco[1] - PONTO / 2).roundToInt().toFloat()
        }
        val repintados = mutableListOf<Long>()
        while (repintados.takeLast(QUADROS_DO_PONTO).count { it <= LIMITE_DO_PONTO } < QUADROS_DO_PONTO) {
            check(repintados.size < MAXIMO_DE_QUADROS_DO_PONTO) { "os quadros do ponto repintam mais do que ele: $repintados" }
            repintados += repintadosPor(cena, "o ponto", cena.ponto::invalidate)
        }
    }

    /** Também o que está em camadas: invalidar só a View de cima não as refaz. */
    private fun invalidarTudo(vista: View) {
        vista.invalidate()
        if (vista is ViewGroup) (0 until vista.childCount).forEach { invalidarTudo(vista.getChildAt(it)) }
    }

    private fun AppEmTeste.conferir(
        passo: Passo,
        cena: Cena,
    ) {
        naPrincipal {
            passo.preparar(cena)
            cena.mostrarSo(passo.outras(cena) + cena.noPalco(passo.alvo(cena)))
        }
        esperarParada(0)
        var maior = 0L
        for (vez in 1..VEZES) {
            porOsBuffersEmDia(cena, passo.alvo(cena))
            maior = maxOf(maior, repintadosPor(cena, "${passo.nome}, vez $vez") { passo.mudar(cena, vez) })
            val parcial = Hospedeiro.fotografar()
            val todos = repintadosPor(cena, "a tela inteira") { invalidarTudo(atividade.window.decorView) }
            val inteira = Hospedeiro.fotografar()
            check(todos >= inteira.width.toLong() * inteira.height) { "o quadro de comparação repintou só $todos pixels" }
            check(parcial.sameAs(inteira)) { "${passo.nome}, vez $vez: ${primeiraDiferenca(parcial, inteira)}" }
        }
        check(passo.limite == null || maior <= passo.limite) { "${passo.nome}: $maior pixels repintados num quadro" }
        println("ok ${passo.nome}: igual à tela redesenhada por inteiro${if (passo.limite == null) "" else ", com pouca área"}")
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        AppEmTeste.rodar(File(argumentos[0])) {
            val cena = naPrincipal { Cena(atividade).also { atividade.setContentView(it.palco) } }
            esperarParada(1)
            val falhas = PASSOS.mapNotNull { passo -> runCatching { conferir(passo, cena) }.exceptionOrNull() }
            check(falhas.isEmpty()) { falhas.joinToString("\n") { it.message ?: it.toString() } }
            Hospedeiro.sintetizarFechar(sair = false)
            Thread.sleep(Long.MAX_VALUE)
        }
    }
}
