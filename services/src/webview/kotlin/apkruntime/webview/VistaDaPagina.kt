// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.webview

import android.content.Intent
import android.content.res.Configuration
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Point
import android.graphics.RecordingCanvas
import android.graphics.Rect
import android.graphics.drawable.Drawable
import android.os.Bundle
import android.os.Handler
import android.view.DragEvent
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewStructure
import android.view.ViewTreeObserver
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeProvider
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager
import android.webkit.WebView
import apkruntime.servicos.Hospedeiro
import apkruntime.servicos.NaoAtendido
import apkruntime.webview.gerado.ScrollDelegateNaoAtendido
import apkruntime.webview.gerado.ViewDelegateNaoAtendido

/**
 * O WebView como View: a página é uma camada atrás da janela dele (ADR 0023), e o WebView só abre no
 * desenho da janela o recorte por onde ela aparece, diz à camada de hospedeiro onde fica e repassa a
 * entrada à página.
 */
internal class VistaDaPagina(
    private val vista: WebView,
    private val acesso: WebView.PrivateAccess,
    private val pagina: Int,
) : ViewDelegateNaoAtendido() {
    private var fundo = Color.WHITE
    private var pausada = false
    private var editor = false
    private var arvore: ViewTreeObserver? = null
    private var lugar: LongArray? = null
    private var visivel = true
    private var comFoco = false

    /** O tamanho do que rola, sabido desde a primeira rolagem. */
    private val conteudo = Point()

    private val antesDeDesenhar =
        ViewTreeObserver.OnPreDrawListener {
            arrumar()
            true
        }

    // ---------------------------------------------------------------- lugar e desenho

    override fun onAttachedToWindow() {
        arvore = vista.viewTreeObserver.apply { addOnPreDrawListener(antesDeDesenhar) }
        dimensionar()
    }

    override fun onDetachedFromWindow() = soltar()

    /** Tira a página da janela; ela continua viva. */
    fun soltar() {
        arvore?.takeIf { it.isAlive }?.removeOnPreDrawListener(antesDeDesenhar)
        arvore = null
        arrumar()
    }

    fun pausar(pausa: Boolean) {
        pausada = pausa
        arrumar()
    }

    override fun onVisibilityChanged(
        changedView: View,
        visibility: Int,
    ) = arrumar()

    override fun onWindowVisibilityChanged(visibility: Int) = arrumar()

    private fun arrumar() {
        val novo = lugarNaJanela()
        if (!novo.contentEquals(lugar)) {
            lugar = novo
            Motor.nativePorNoLugar(pagina, novo)
        }
        // Como no Android, a página fora de uma janela é visível para ela mesma, e trabalha em segundo plano.
        val aparece = !pausada && (arvore == null || vista.windowVisibility == View.VISIBLE)
        if (aparece != visivel) {
            visivel = aparece
            Motor.nativeMostrar(pagina, aparece)
        }
    }

    /** A camada da janela, a área do WebView e a parte dela que aparece, e a cor atrás da página. */
    private fun lugarNaJanela(): LongArray? {
        if (arvore == null || !vista.isShown) return null
        val camada = vista.viewRootImpl?.surfaceControl?.takeIf { it.isValid } ?: return null
        val recorte = Rect()
        val canto = Point()
        if (!vista.getGlobalVisibleRect(recorte, canto)) return null
        // O canto vem descontado da rolagem da própria View, que aqui é a da página.
        val area = Rect(0, 0, vista.width, vista.height).apply { offset(canto.x + vista.scrollX, canto.y + vista.scrollY) }
        // A janela pode ter uma margem em volta das Views, para a sombra.
        val margem = (vista.rootView.layoutParams as WindowManager.LayoutParams).surfaceInsets
        for (retangulo in listOf(area, recorte)) retangulo.offset(margem.left, margem.top)
        return longArrayOf(Hospedeiro.identificador(camada)) + numeros(area) + numeros(recorte) + (fundo.toLong() and COR)
    }

    private fun numeros(r: Rect) = longArrayOf(r.left.toLong(), r.top.toLong(), r.right.toLong(), r.bottom.toLong())

    /** Também na criação do WebView: a página pode rodar antes de ele entrar numa janela, e já vê a densidade da tela. */
    fun dimensionar() {
        val quadrosPorSegundo = vista.display?.refreshRate?.toInt() ?: QUADROS_POR_SEGUNDO
        Motor.nativeDimensionar(pagina, vista.width, vista.height, vista.resources.displayMetrics.densityDpi, quadrosPorSegundo)
    }

    override fun onSizeChanged(
        w: Int,
        h: Int,
        ow: Int,
        oh: Int,
    ) = dimensionar()

    override fun onConfigurationChanged(newConfig: Configuration) {
        dimensionar()
        seguirTema()
    }

    /** Como no Android, a página prefere cores escuras (prefers-color-scheme) quando o tema do app é escuro. */
    fun seguirTema() {
        val tema = vista.context.obtainStyledAttributes(intArrayOf(android.R.attr.isLightTheme))
        val claro = tema.getBoolean(0, true)
        tema.recycle()
        Motor.nativePreferirEscuro(pagina, !claro)
    }

    override fun onDraw(canvas: Canvas) {
        val gravado = canvas as? RecordingCanvas ?: throw NaoAtendido.falha(Fabrica.WEBVIEW, "draw(Canvas) fora da janela")
        val (x, y) = vista.scrollX.toFloat() to vista.scrollY.toFloat()
        gravado.punchHole(x, y, x + vista.width, y + vista.height, 0f, 0f, 1f)
    }

    override fun preDispatchDraw(canvas: Canvas) = Unit

    override fun setBackgroundColor(color: Int) {
        fundo = color
        arrumar()
    }

    override fun setLayerType(
        layerType: Int,
        paint: Paint?,
    ) {
        if (layerType == View.LAYER_TYPE_SOFTWARE) throw NaoAtendido.falha(Fabrica.WEBVIEW, "setLayerType(LAYER_TYPE_SOFTWARE)")
    }

    // ---------------------------------------------------------------- toque e rolagem

    override fun onTouchEvent(ev: MotionEvent): Boolean {
        when (ev.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP, MotionEvent.ACTION_MOVE, MotionEvent.ACTION_CANCEL -> {
                if (ev.actionMasked == MotionEvent.ACTION_DOWN && !vista.isFocused) vista.requestFocus()
                Motor.nativeTocar(pagina, ev.actionMasked, ev.x, ev.y)
            }
        }
        return true
    }

    override fun onGenericMotionEvent(event: MotionEvent): Boolean {
        if (event.actionMasked != MotionEvent.ACTION_SCROLL) return acesso.super_onGenericMotionEvent(event)
        Motor.nativeRolar(
            pagina,
            event.x,
            event.y,
            // O motor conta para onde o conteúdo vai, e o eixo do Android, para onde se rola.
            -event.getAxisValue(MotionEvent.AXIS_HSCROLL) * acesso.horizontalScrollFactor,
            event.getAxisValue(MotionEvent.AXIS_VSCROLL) * acesso.verticalScrollFactor,
        )
        return true
    }

    override fun onHoverEvent(event: MotionEvent) = acesso.super_onHoverEvent(event)

    override fun onTrackballEvent(ev: MotionEvent) = false

    override fun onDragEvent(event: DragEvent) = false

    /** A página rolou: a View passa a dizer a mesma posição, sem desenhar nada. */
    fun rolou(
        x: Int,
        y: Int,
        largura: Int,
        altura: Int,
    ) {
        conteudo.set(largura, altura)
        val (antesX, antesY) = vista.scrollX to vista.scrollY
        if (x == antesX && y == antesY) return
        acesso.setScrollXRaw(x)
        acesso.setScrollYRaw(y)
        acesso.onScrollChanged(x, y, antesX, antesY)
    }

    override fun onScrollChanged(
        l: Int,
        t: Int,
        oldl: Int,
        oldt: Int,
    ) = Unit

    override fun onOverScrolled(
        scrollX: Int,
        scrollY: Int,
        clampedX: Boolean,
        clampedY: Boolean,
    ) = Unit

    val rolagem =
        object : ScrollDelegateNaoAtendido() {
            override fun computeHorizontalScrollRange() = maxOf(conteudo.x, vista.width)

            override fun computeHorizontalScrollOffset() = vista.scrollX

            override fun computeVerticalScrollRange() = maxOf(conteudo.y, vista.height)

            override fun computeVerticalScrollOffset() = vista.scrollY

            override fun computeVerticalScrollExtent() = vista.height

            override fun computeScroll() = Unit
        }

    // ---------------------------------------------------------------- teclado e foco

    override fun dispatchKeyEvent(event: KeyEvent) = acesso.super_dispatchKeyEvent(event)

    override fun onKeyDown(
        keyCode: Int,
        event: KeyEvent,
    ) = teclar(event)

    override fun onKeyUp(
        keyCode: Int,
        event: KeyEvent,
    ) = teclar(event)

    override fun onKeyMultiple(
        keyCode: Int,
        repeatCount: Int,
        event: KeyEvent,
    ): Boolean {
        val texto = event.characters ?: return false
        Motor.nativeEscrever(pagina, texto)
        return true
    }

    /** As teclas do sistema, como a de voltar, são do app; as outras, da página, mesmo que ela não as use. */
    private fun teclar(tecla: KeyEvent): Boolean {
        if (tecla.isSystem) return false
        Motor.nativeTeclar(pagina, tecla.action, tecla.keyCode, modificadoras(tecla), tecla.repeatCount, tecla.unicodeChar)
        return true
    }

    /**
     * O atalho de edição com o Comando do macOS chega às Views como Ctrl; à página, com a tecla dele: um
     * terminal copia e cola com um e manda o outro ao programa.
     */
    private fun modificadoras(tecla: KeyEvent) =
        if (tecla.flags and DO_COMANDO == 0) {
            tecla.metaState
        } else {
            tecla.metaState and KeyEvent.META_CTRL_MASK.inv() or KeyEvent.META_META_ON or KeyEvent.META_META_LEFT_ON
        }

    /** O elemento com o foco na página passou a aceitar texto, ou deixou de aceitar. */
    fun mudouEditor(aceitaTexto: Boolean) {
        if (aceitaTexto == editor) return
        editor = aceitaTexto
        vista.context.getSystemService(InputMethodManager::class.java).restartInput(vista)
    }

    override fun onCheckIsTextEditor() = editor

    override fun onCreateInputConnection(outAttrs: EditorInfo): InputConnection? {
        if (!editor) return null
        outAttrs.inputType = EditorInfo.TYPE_CLASS_TEXT or EditorInfo.TYPE_TEXT_VARIATION_WEB_EDIT_TEXT
        outAttrs.imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN or EditorInfo.IME_FLAG_NO_EXTRACT_UI
        return Conexao()
    }

    /** O texto pronto do teclado do hospedeiro, que entra na página no lugar do cursor dela. */
    private inner class Conexao : BaseInputConnection(vista, false) {
        override fun commitText(
            text: CharSequence,
            newCursorPosition: Int,
        ): Boolean {
            Motor.nativeEscrever(pagina, text.toString())
            return true
        }
    }

    override fun onFocusChanged(
        focused: Boolean,
        direction: Int,
        previouslyFocusedRect: Rect?,
    ) = focar(focused && vista.hasWindowFocus())

    override fun onWindowFocusChanged(hasWindowFocus: Boolean) = focar(hasWindowFocus && vista.isFocused)

    private fun focar(foco: Boolean) {
        if (foco == comFoco) return
        comFoco = foco
        Motor.nativeFocar(pagina, foco)
    }

    override fun requestFocus(
        direction: Int,
        previouslyFocusedRect: Rect?,
    ) = acesso.super_requestFocus(direction, previouslyFocusedRect)

    // ---------------------------------------------------------------- o que fica com a View

    override fun setFrame(
        left: Int,
        top: Int,
        right: Int,
        bottom: Int,
    ) = acesso.super_setFrame(left, top, right, bottom)

    override fun setLayoutParams(layoutParams: ViewGroup.LayoutParams?) = acesso.super_setLayoutParams(layoutParams)

    override fun onMeasure(
        widthMeasureSpec: Int,
        heightMeasureSpec: Int,
    ) = acesso.setMeasuredDimension(View.getDefaultSize(0, widthMeasureSpec), View.getDefaultSize(0, heightMeasureSpec))

    override fun performLongClick() = acesso.super_performLongClick()

    override fun performAccessibilityAction(
        action: Int,
        arguments: Bundle?,
    ) = acesso.super_performAccessibilityAction(action, arguments)

    override fun onDrawVerticalScrollBar(
        canvas: Canvas,
        scrollBar: Drawable,
        l: Int,
        t: Int,
        r: Int,
        b: Int,
    ) = acesso.super_onDrawVerticalScrollBar(canvas, scrollBar, l, t, r, b)

    override fun getHandler(originalHandler: Handler?) = originalHandler

    override fun findFocus(originalFocusedView: View?) = originalFocusedView

    override fun shouldDelayChildPressedState() = true

    override fun requestChildRectangleOnScreen(
        child: View,
        rect: Rect,
        immediate: Boolean,
    ) = false

    // As barras de rolagem são da página, e o que ela contém não é exposto à acessibilidade nem ao
    // preenchimento automático.

    override fun setOverScrollMode(mode: Int) = Unit

    override fun setScrollBarStyle(style: Int) = Unit

    override fun getAccessibilityNodeProvider(): AccessibilityNodeProvider? = null

    override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) = Unit

    override fun onInitializeAccessibilityEvent(event: AccessibilityEvent) = Unit

    override fun onProvideVirtualStructure(structure: ViewStructure) = Unit

    override fun onStartTemporaryDetach() = Unit

    override fun onFinishTemporaryDetach() = Unit

    override fun onActivityResult(
        requestCode: Int,
        resultCode: Int,
        data: Intent?,
    ) = Unit

    private companion object {
        const val QUADROS_POR_SEGUNDO = 60
        const val COR = 0xffffffffL

        /** kDoComando de glue/jni/receptor_de_entrada.cpp. */
        const val DO_COMANDO = 0x00100000
    }
}
