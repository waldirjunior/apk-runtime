// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.Activity
import android.app.AlertDialog
import android.app.Application
import android.content.ClipboardManager
import android.content.DialogInterface
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.Rect
import android.os.Bundle
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.Window
import android.view.WindowManager
import android.view.inspector.WindowInspector
import android.widget.EditText
import android.widget.ImageView
import android.widget.PopupMenu
import android.widget.TextView
import apkruntime.servicos.Hospedeiro.AcaoDoBotao
import java.io.File

/**
 * Teste das janelas que o app abre por cima da Activity (Degrau 1, ADR 0015), dentro do Runtime, com o
 * hospedeiro de janela: a alça do cursor de um campo com texto, que se arrasta; a seleção pelo clique
 * duplo, com as duas alças e a barra de copiar, e pelo toque longo; um menu, com a escolha e o toque fora dele; e um diálogo, com o que está abaixo escurecido, o foco
 * do teclado, o toque fora dele que não chega à Activity e o lugar depois de a janela mudar de
 * tamanho. De cada uma confere os pixels do que a janela mostra, no lugar em que o framework a pôs, e
 * a tela de antes quando ela fecha.
 *
 * Com ONCREATE ou ONRESUME, só um diálogo que a Activity abre antes de ter a própria janela.
 *
 * Argumentos: o APK da Instalação e, para o diálogo na abertura, quando ele abre.
 */
object TestesDasJanelasFilhas {
    private const val PALAVRA = "ação"
    private const val TEXTO = "$PALAVRA é útil"

    private fun AppEmTeste.janelas(): List<View> = naPrincipal { WindowInspector.getGlobalWindowViews() }

    /** A área da View na tela do app, que é a janela inteira do hospedeiro. */
    private fun AppEmTeste.naTela(vista: View): Rect =
        naPrincipal {
            val canto = IntArray(2).also(vista::getLocationOnScreen)
            Rect(canto[0], canto[1], canto[0] + vista.width, canto[1] + vista.height)
        }

    private fun textos(vista: View): List<TextView> =
        when (vista) {
            is TextView -> listOf(vista)
            is ViewGroup -> (0 until vista.childCount).flatMap { textos(vista.getChildAt(it)) }
            else -> emptyList()
        }

    /** O texto visível numa das janelas do app por cima da Activity. */
    private fun AppEmTeste.esperarTexto(texto: String): TextView {
        var achado: TextView? = null
        esperar("\"$texto\" numa janela do app") {
            achado =
                WindowInspector
                    .getGlobalWindowViews()
                    .filter { it !== atividade.window.decorView }
                    .flatMap(::textos)
                    .firstOrNull { it.text.toString().equals(texto, ignoreCase = true) && it.isShown && it.width > 0 }
            achado != null
        }
        return achado!!
    }

    private fun AppEmTeste.esperarJanelas(quantas: Int) =
        esperar("$quantas janelas do app") { WindowInspector.getGlobalWindowViews().size == quantas }

    private fun pixels(imagem: Bitmap): IntArray =
        IntArray(imagem.width * imagem.height).also { imagem.getPixels(it, 0, imagem.width, 0, 0, imagem.width, imagem.height) }

    /** O que a janela mostra e o quadro da Activity que está nela, que o cursor piscando pode trocar. */
    private fun fotografar(): Pair<Bitmap, Bitmap> {
        while (true) {
            val quadros = Hospedeiro.quadrosEntregues()
            val fotos = Hospedeiro.fotografar() to Hospedeiro.ultimoQuadro()!!
            if (Hospedeiro.quadrosEntregues() == quadros) return fotos
        }
    }

    /**
     * Quantos pixels do que a janela mostra são diferentes do quadro da Activity, dentro e fora das
     * áreas: o que as janelas por cima dela puseram na tela.
     */
    private fun acrescentados(areas: List<Rect>): Pair<Int, Int> {
        val (foto, quadro) = fotografar()
        val (vistos, daAtividade) = listOf(foto, quadro).map(::pixels)
        check(vistos.size == daAtividade.size) { "a foto tem ${vistos.size} pixels, e o quadro, ${daAtividade.size}" }
        val mudaram = vistos.indices.filter { vistos[it] != daAtividade[it] }
        val dentro = mudaram.count { i -> areas.any { it.contains(i % foto.width, i / foto.width) } }
        return dentro to mudaram.size - dentro
    }

    private fun AppEmTeste.conferirSoAAtividade() {
        esperarJanelas(1)
        esperarParada(0)
        val (_, mudaram) = acrescentados(emptyList())
        check(mudaram == 0) { "$mudaram pixels de uma janela que fechou continuam na tela" }
    }

    /** As janelas por cima da Activity, com pixels só na área e na sombra delas; [cursor] é onde ele pisca. */
    private fun AppEmTeste.conferirNaTela(cursor: Rect): List<Rect> {
        esperarParada(0)
        val porCima = janelas().drop(1)
        val areas = porCima.map { naTela(it) }
        val comSombra =
            porCima.map { janela ->
                // A margem que o PopupWindow pede em volta da janela dele, para a sombra.
                val margem = (janela.layoutParams as WindowManager.LayoutParams).surfaceInsets
                naTela(janela).apply { inset(-margem.left, -margem.top, -margem.right, -margem.bottom) }
            }
        val (dentro, fora) = acrescentados(comSombra + cursor)
        check(dentro > 0 && fora == 0) { "$dentro pixels nas janelas em $areas, e $fora fora delas" }
        return areas
    }

    private fun AppEmTeste.conferirAlca(campo: EditText) {
        naPrincipal { campo.setText(TEXTO) }
        val area = naTela(campo)
        clicar(area.right - area.height() / 2, area.centerY())
        esperarJanelas(2)
        val alca = conferirNaTela(area).single()
        check(naPrincipal { campo.selectionStart } == TEXTO.length) { "o clique depois do texto não levou o cursor ao fim" }
        println("ok clique num campo com texto: a alça do cursor na tela, no lugar dela")

        val y = alca.centerY()
        botao(AcaoDoBotao.APERTA, alca.centerX(), y)
        for (passo in 1..PASSOS) botao(AcaoDoBotao.ARRASTA, alca.centerX() - (alca.centerX() - area.left) * passo / PASSOS, y)
        botao(AcaoDoBotao.SOLTA, area.left, y)
        esperar("o cursor no começo do texto") { campo.selectionStart == 0 }
        println("ok alça arrastada: o cursor no começo do texto")

        val texto = layout.getChildAt(0) as TextView
        val saudacao = naPrincipal { texto.text.toString() }
        clicar(naTela(layout.getChildAt(1)))
        esperar("o clique no botão") { texto.text.toString() == "$saudacao (1)" }
        println("ok com a alça aberta, o toque fora dela chega à Activity")
        conferirSoAAtividade()
        println("ok alça fechada: a tela é a da Activity")
    }

    /** O meio da primeira palavra do campo, na tela. */
    private fun AppEmTeste.meioDaPalavra(campo: EditText): Int {
        val area = naTela(campo)
        return naPrincipal {
            val meio = campo.layout.getPrimaryHorizontal(PALAVRA.length / 2).toInt()
            area.left + campo.totalPaddingLeft - campo.scrollX + meio
        }
    }

    private fun AppEmTeste.conferirToqueLongo(campo: EditText) {
        val (x, y) = meioDaPalavra(campo) to naTela(campo).centerY()
        botao(AcaoDoBotao.APERTA, x, y)
        Thread.sleep(2L * ViewConfiguration.getLongPressTimeout())
        botao(AcaoDoBotao.SOLTA, x, y)
        esperarTexto(atividade.getString(android.R.string.copy))
        val selecao = naPrincipal { campo.text.substring(campo.selectionStart, campo.selectionEnd) }
        check(selecao == PALAVRA) { "o toque longo selecionou \"$selecao\"" }
        naPrincipal { campo.setSelection(0) }
        conferirSoAAtividade()
        println("ok toque longo numa palavra: ela selecionada, com a barra de copiar")
    }

    private fun AppEmTeste.conferirSelecao(campo: EditText) {
        val area = naTela(campo)
        val naPalavra = meioDaPalavra(campo)
        clicar(naPalavra, area.centerY())
        Thread.sleep(ENTRE_CLIQUES_MS)
        clicar(naPalavra, area.centerY())
        val copiar = esperarTexto(atividade.getString(android.R.string.copy))
        val selecao = naPrincipal { campo.text.substring(campo.selectionStart, campo.selectionEnd) }
        check(selecao == PALAVRA) { "o clique duplo selecionou \"$selecao\"" }
        esperarJanelas(4)
        conferirNaTela(area)
        println("ok clique duplo: a palavra selecionada, com as duas alças e a barra de copiar")

        clicar(naTela(copiar))
        val copiado = {
            atividade
                .getSystemService(ClipboardManager::class.java)
                .primaryClip
                ?.getItemAt(0)
                ?.text
                ?.toString()
        }
        esperar("a palavra copiada") { copiado() == PALAVRA }
        conferirSoAAtividade()
        println("ok Copiar na barra: a palavra na área de transferência")
    }

    private fun AppEmTeste.conferirMenu(campo: EditText) {
        val botao = layout.getChildAt(1)
        val texto = layout.getChildAt(0) as TextView
        val antes = naPrincipal { texto.text.toString() }
        val escolhas = mutableListOf<String>()

        fun abrir() {
            naPrincipal {
                PopupMenu(atividade, botao).apply {
                    listOf("Editar", "Apagar").forEach { menu.add(it) }
                    setOnMenuItemClickListener { escolhas.add(it.title.toString()) }
                    show()
                }
            }
            esperarJanelas(2)
            esperar("o menu com o foco") { !atividade.hasWindowFocus() }
        }
        abrir()
        val apagar = esperarTexto("Apagar")
        val menu = conferirNaTela(naTela(campo)).single()
        check(menu.top >= naTela(botao).top && Tela.limites().contains(menu)) { "o menu está em $menu" }
        clicar(naTela(apagar))
        esperar("a escolha no menu") { escolhas == listOf("Apagar") && atividade.hasWindowFocus() }
        conferirSoAAtividade()

        abrir()
        val aberto = naTela(janelas().last())
        clicar(Tela.larguraPx - 2, aberto.bottom + 2)
        esperar("o menu fechado pelo toque fora dele") { atividade.hasWindowFocus() }
        conferirSoAAtividade()
        check(escolhas.size == 1 && naPrincipal { texto.text.toString() } == antes) { "o toque fora do menu escolheu ou chegou à Activity" }
        println("ok menu preso ao botão: a escolha chega ao app, e o toque fora dele só o fecha")
    }

    private fun AppEmTeste.conferirLugarDoDialogo(dialogo: AlertDialog) {
        val area = naTela(dialogo.window!!.decorView)
        val tela = Tela.limites()
        check(tela.contains(area) && area.width() < tela.width()) { "o diálogo está em $area, na tela $tela" }
        for ((folgaAntes, folgaDepois) in listOf(area.left to tela.right - area.right, area.top to tela.bottom - area.bottom)) {
            check(folgaAntes - folgaDepois in -1..1) { "o diálogo não está no meio da tela: $area em $tela" }
        }
        // No canto da tela só há o fundo da Activity, escurecido.
        val (visto, daAtividade) = fotografar().toList().map { it.getPixel(1, 1) }
        val esperado = Color.red(daAtividade) * (1 - naPrincipal { dialogo.window!!.attributes.dimAmount })
        check(Color.red(visto) - esperado in -2f..2f) { "o fundo ${Integer.toHexString(daAtividade)} virou ${Integer.toHexString(visto)}" }
    }

    private fun AppEmTeste.conferirDialogo(campo: EditText) {
        val texto = layout.getChildAt(0) as TextView
        val doBotao = naTela(layout.getChildAt(1))
        val antes = naPrincipal { texto.text.toString() }
        val teclas = mutableListOf<Int>()
        var escolhido = 0

        fun abrir(): AlertDialog =
            naPrincipal {
                AlertDialog
                    .Builder(atividade)
                    .setTitle("Remover")
                    .setMessage("Remover o item?")
                    .setPositiveButton(android.R.string.ok) { _, qual -> escolhido = qual }
                    .setOnKeyListener { _, codigo, evento ->
                        if (evento.action == KeyEvent.ACTION_DOWN) teclas += codigo
                        false
                    }.show()
            }.also { dialogo ->
                esperar("o diálogo com o foco") { dialogo.window!!.decorView.hasWindowFocus() && !atividade.hasWindowFocus() }
                esperarParada(0)
            }

        val dialogo = abrir()
        conferirLugarDoDialogo(dialogo)
        println("ok diálogo no meio da tela, com o foco e a Activity escurecida")
        digitar("x")
        esperar("a tecla no diálogo") { teclas == listOf(KeyEvent.KEYCODE_X) }
        clicar(naTela(naPrincipal { dialogo.getButton(DialogInterface.BUTTON_POSITIVE) }))
        esperar("o OK do diálogo") { escolhido == DialogInterface.BUTTON_POSITIVE && !dialogo.isShowing && atividade.hasWindowFocus() }
        conferirSoAAtividade()
        check(naPrincipal { campo.text.toString() } == TEXTO) { "a tecla do diálogo chegou ao campo da Activity" }
        naPrincipal { campo.setSelection(TEXTO.length) }
        digitar("x")
        esperar("a letra no campo") { campo.text.toString() == TEXTO + "x" }
        println("ok tecla e OK no diálogo: ele fecha, e o foco volta ao campo da Activity")

        val outro = abrir()
        clicar(doBotao.centerX(), naTela(outro.window!!.decorView).top / 2)
        esperar("o diálogo fechado pelo toque fora dele") { !outro.isShowing && atividade.hasWindowFocus() }
        conferirSoAAtividade()
        check(naPrincipal { texto.text.toString() } == antes) { "o toque fora do diálogo chegou à Activity" }
        println("ok toque fora do diálogo: ele fecha, e a Activity não recebe o toque")

        val escondido = abrir()
        val acoes = mutableListOf<Int>()
        val decoracao = escondido.window!!.decorView
        naPrincipal {
            val doDialogo = escondido.window!!.callback
            escondido.window!!.callback =
                object : Window.Callback by doDialogo {
                    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
                        acoes += event.actionMasked
                        return doDialogo.dispatchTouchEvent(event)
                    }
                }
        }
        val doTitulo = naTela(decoracao)
        botao(AcaoDoBotao.APERTA, doTitulo.centerX(), doTitulo.top + doTitulo.height() / 4)
        esperar("o aperto no diálogo") { acoes == listOf(MotionEvent.ACTION_DOWN) }
        naPrincipal { decoracao.visibility = View.GONE }
        esperar("o gesto cancelado e o foco de volta") {
            acoes == listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_CANCEL) && !decoracao.hasWindowFocus() && atividade.hasWindowFocus()
        }
        botao(AcaoDoBotao.SOLTA, doTitulo.centerX(), doTitulo.top)
        naPrincipal { escondido.dismiss() }
        conferirSoAAtividade()
        check(acoes.size == 2) { "o resto do gesto chegou ao diálogo escondido: $acoes" }
        println("ok diálogo escondido no meio de um toque: o gesto é cancelado, e o foco volta à Activity")

        val noTamanhoNovo = abrir()
        Hospedeiro.sintetizarTamanho(LARGURA_NOVA_PT, ALTURA_NOVA_PT)
        val larguraNova = (LARGURA_NOVA_PT * Tela.densidadeDpi / 160).toInt()
        esperar("a janela no tamanho novo") { atividade.window.decorView.width == larguraNova }
        esperarParada(0)
        conferirLugarDoDialogo(noTamanhoNovo)
        naPrincipal { noTamanhoNovo.dismiss() }
        conferirSoAAtividade()
        println("ok janela redimensionada com o diálogo aberto: ele vai para o meio da tela nova")
    }

    /** Uma imagem do app chega à janela com cada canal no lugar. */
    private fun AppEmTeste.conferirCoresNaJanela() {
        val cor = 0xff112233.toInt()
        val imagem = Bitmap.createBitmap(LADO_DA_IMAGEM_PX, LADO_DA_IMAGEM_PX, Bitmap.Config.ARGB_8888).apply { eraseColor(cor) }
        val vista =
            naPrincipal {
                ImageView(atividade).also {
                    it.setImageBitmap(imagem)
                    layout.addView(it, LADO_DA_IMAGEM_PX, LADO_DA_IMAGEM_PX)
                }
            }
        esperar("a imagem no layout") { vista.isShown && vista.height > 0 }
        esperarParada(0)
        val area = naTela(vista)
        val naJanela = Hospedeiro.fotografar().getPixel(area.centerX(), area.centerY())
        check(naJanela == cor) { "a imagem de cor ${Integer.toHexString(cor)} aparece na janela com ${Integer.toHexString(naJanela)}" }
        naPrincipal { layout.removeView(vista) }
        conferirSoAAtividade()
        println("ok imagem do app na janela, com a cor certa")
    }

    /**
     * O Runtime não compõe as camadas de um SurfaceView: a superfície dele nunca é criada, a área fica
     * com o fundo do que está atrás, e o app continua.
     */
    private fun AppEmTeste.conferirSuperficieDoApp() {
        val avisos = mutableListOf<String>()
        val vista =
            naPrincipal {
                SurfaceView(atividade).also {
                    it.holder.addCallback(AnotaASuperficie(avisos))
                    layout.addView(it, LADO_DA_SUPERFICIE_PX, LADO_DA_SUPERFICIE_PX)
                }
            }
        esperar("o SurfaceView no layout") { vista.isShown && vista.width == LADO_DA_SUPERFICIE_PX && vista.height > 0 }
        esperarParada(0)
        check(naPrincipal { avisos.isEmpty() && !vista.holder.surface.isValid && vista.holder.lockCanvas() == null }) {
            "o SurfaceView recebeu uma superfície: $avisos"
        }
        val area = naTela(vista)
        val foto = Hospedeiro.fotografar()
        val fundo = foto.getPixel(area.right + 1, area.centerY())
        val cores = IntArray(area.width() * area.height())
        foto.getPixels(cores, 0, area.width(), area.left, area.top, area.width(), area.height())
        check(cores.all { it == fundo }) { "a área do SurfaceView não está vazia" }
        naPrincipal { layout.removeView(vista) }
        conferirSoAAtividade()
        println("ok SurfaceView: a área vazia, sem superfície, e o app continua")
    }

    private class AnotaASuperficie(
        private val avisos: MutableList<String>,
    ) : SurfaceHolder.Callback {
        override fun surfaceCreated(holder: SurfaceHolder) {
            avisos += "criada"
        }

        override fun surfaceChanged(
            holder: SurfaceHolder,
            formato: Int,
            largura: Int,
            altura: Int,
        ) {
            avisos += "mudou"
        }

        override fun surfaceDestroyed(holder: SurfaceHolder) {
            avisos += "destruída"
        }
    }

    private fun AppEmTeste.roteiro() {
        val campo = naPrincipal { layout.getChildAt(2) as EditText }
        Hospedeiro.sintetizarFoco(true)
        esperar("a janela com o foco") { atividade.hasWindowFocus() }
        conferirAlca(campo)
        conferirSelecao(campo)
        conferirToqueLongo(campo)
        conferirMenu(campo)
        conferirDialogo(campo)
        conferirSuperficieDoApp()
        conferirCoresNaJanela()
    }

    private const val PASSOS = 5
    private const val LADO_DA_SUPERFICIE_PX = 100
    private const val LADO_DA_IMAGEM_PX = 40
    private const val ENTRE_CLIQUES_MS = 80L

    /** Largo como a janela da abertura: o que muda a classe de tamanho recriaria a Activity. */
    private const val LARGURA_NOVA_PT = 400.0
    private const val ALTURA_NOVA_PT = 700.0

    /** Quando a Activity abre um diálogo antes de a própria janela dela existir. */
    private enum class NaAbertura { ONCREATE, ONRESUME }

    /** Abre um diálogo no fim do callback da Activity, a janela dela ainda por adicionar. */
    private class AbreUmDialogo(
        private val quando: NaAbertura,
        private val escolhido: () -> Unit,
    ) : Application.ActivityLifecycleCallbacks {
        lateinit var dialogo: AlertDialog
            private set

        private fun abrir(atividade: Activity) {
            check(WindowInspector.getGlobalWindowViews().isEmpty()) { "a janela da Activity já existe" }
            dialogo =
                AlertDialog
                    .Builder(atividade)
                    .setMessage("Aceitar os termos?")
                    .setPositiveButton(android.R.string.ok) { _, _ -> escolhido() }
                    .show()
        }

        override fun onActivityPostCreated(
            atividade: Activity,
            estado: Bundle?,
        ) {
            if (quando == NaAbertura.ONCREATE) abrir(atividade)
        }

        override fun onActivityPostResumed(atividade: Activity) {
            if (quando == NaAbertura.ONRESUME) abrir(atividade)
        }

        override fun onActivityCreated(
            atividade: Activity,
            estado: Bundle?,
        ) = Unit

        override fun onActivityStarted(atividade: Activity) = Unit

        override fun onActivityResumed(atividade: Activity) = Unit

        override fun onActivityPaused(atividade: Activity) = Unit

        override fun onActivityStopped(atividade: Activity) = Unit

        override fun onActivitySaveInstanceState(
            atividade: Activity,
            estado: Bundle,
        ) = Unit

        override fun onActivityDestroyed(atividade: Activity) = Unit
    }

    /** O diálogo aberto antes da janela da Activity fica por cima dela, com o foco e os toques. */
    private fun AppEmTeste.roteiroDaAbertura(
        quando: NaAbertura,
        dialogo: AlertDialog,
        escolhas: () -> Int,
    ) {
        Hospedeiro.sintetizarFoco(true)
        esperar("o foco no diálogo") { dialogo.window!!.decorView.hasWindowFocus() && !atividade.hasWindowFocus() }
        esperarParada(0)
        conferirLugarDoDialogo(dialogo)
        clicar(naTela(naPrincipal { dialogo.getButton(DialogInterface.BUTTON_POSITIVE) }))
        esperar("o OK do diálogo") { escolhas() == 1 && !dialogo.isShowing && atividade.hasWindowFocus() }
        conferirSoAAtividade()
        println("ok diálogo aberto no $quando: por cima da Activity, com o foco e o toque")
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val apk = File(argumentos[0])
        if (argumentos.size == 1) AppEmTeste.rodar(apk) { roteiro() }
        val quando = NaAbertura.valueOf(argumentos[1])
        var escolhas = 0
        val abre = AbreUmDialogo(quando) { escolhas++ }
        AppEmTeste.rodar(apk, { it.registerActivityLifecycleCallbacks(abre) }) { roteiroDaAbertura(quando, abre.dialogo) { escolhas } }
    }
}
