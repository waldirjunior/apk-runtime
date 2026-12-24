// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.servertransaction.WindowStateResizeItem
import android.content.res.Configuration
import android.content.res.Resources
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.PixelFormat
import android.graphics.Point
import android.graphics.Rect
import android.graphics.Region
import android.graphics.RegionIterator
import android.os.IBinder
import android.util.MergedConfiguration
import android.view.Display
import android.view.IWindow
import android.view.IWindowId
import android.view.InputChannel
import android.view.InsetsSourceControl
import android.view.InsetsState
import android.view.SurfaceControl
import android.view.View
import android.view.ViewTreeObserver.InternalInsetsInfo
import android.view.WindowInsets
import android.view.WindowLayout
import android.view.WindowManager.LayoutParams
import android.view.WindowManagerGlobal
import android.view.WindowRelayoutResult
import android.view.inputmethod.ImeTracker
import android.window.ActivityWindowInfo
import android.window.ClientWindowFrames
import android.window.OnBackInvokedCallbackInfo
import apkruntime.servicos.gerado.IWindowIdNaoAtendido
import apkruntime.servicos.gerado.IWindowSessionNaoAtendido
import java.io.ByteArrayOutputStream

/**
 * A sessão de janelas do processo do app (IWindowSession, Degrau B, B.6), que o
 * WindowManagerService abre para cada processo e pela qual o ViewRootImpl adiciona, mede e remove
 * as janelas dele: as da Activity e dos diálogos, e as presas a elas, como a alça do cursor e os menus.
 * O lugar de cada uma na tela sai do WindowLayout do framework, o mesmo cálculo do
 * WindowManagerService, e cada uma recebe o próprio canal de entrada.
 *
 * Com o hospedeiro de janela (Degrau 1, ADR 0014), a primeira janela adicionada abre a janela nativa
 * com o rótulo e o ícone do APK, e o relayout de uma janela visível cria a camada dela (o
 * SurfaceControl de buffer, ADR 0015), sobre a qual o ViewRootImpl monta o BLASTBufferQueue em que
 * desenha. As janelas do app aparecem todas dentro da nativa, na ordem do Android, e a cada mudança o
 * hospedeiro fica sabendo quais são e onde estão. Janela de sistema é recusada com o nome. O
 * SurfaceView não passa por aqui: as camadas dele são presas à da janela, assunto da composição, que
 * recusa a de cor de fundo; ele registra o erro no log e fica com a área vazia. Sem o hospedeiro (o
 * dalvikvm), o relayout devolve um SurfaceControl inválido, como o Android entrega a uma janela sem
 * superfície, e nada é desenhado. Os demais métodos falham com o nome, pela classe gerada.
 */
class SessaoDeJanela(
    private val configuracao: () -> Configuration,
    private val apk: ApkLido,
) : IWindowSessionNaoAtendido() {
    /** Uma janela adicionada, com o lado do sistema do canal de entrada dela e a janela a que está presa. */
    class Janela(
        val doApp: IWindow,
        val atributos: LayoutParams,
        val canalDoSistema: InputChannel,
        val pai: Janela?,
    ) {
        @Volatile var visibilidade: Int = 0

        @Volatile var relayouts: Int = 0

        /** As barras do sistema e o teclado na tela que o app pediu para ver (WindowInsets.Type). */
        @Volatile var insetsPedidos: Int = WindowInsets.Type.defaultVisible()

        @Volatile var desenhada: Boolean = false

        /** O callback de voltar do topo da janela; o Runtime não entrega o gesto neste Degrau. */
        @Volatile var voltar: OnBackInvokedCallbackInfo? = null

        /** A camada da janela, enquanto ela está visível com o hospedeiro de janela. */
        @Volatile var camada: SurfaceControl? = null

        /** O tamanho que o app mediu para a janela; sem nenhum ainda, o dos atributos. */
        var larguraPedida: Int = WindowLayout.UNSPECIFIED_LENGTH
        var alturaPedida: Int = WindowLayout.UNSPECIFIED_LENGTH

        /** Onde ela está na tela. */
        val areas = ClientWindowFrames()

        /** A parte da janela que recebe toque (InternalInsetsInfo), e as medidas dela a partir do canto. */
        var modoDoToque: Int = InternalInsetsInfo.TOUCHABLE_INSETS_FRAME
        val margensDoToque = Rect()
        val regiaoDoToque = Region()

        val identidade = IdentidadeDaJanela()

        fun tem(sinal: Int): Boolean = atributos.flags and sinal != 0
    }

    private val janelas = linkedMapOf<IBinder, Janela>()

    /** Se o display está no modo de toque, que o Android liga desde o início. */
    @Volatile var modoDeToque: Boolean = true

    @Synchronized
    fun janelas(): List<Janela> = janelas.values.toList()

    @Synchronized
    override fun addToDisplayAsUser(
        window: IWindow,
        attrs: LayoutParams,
        viewVisibility: Int,
        layerStackId: Int,
        userId: Int,
        requestedVisibleTypes: Int,
        outInputChannel: InputChannel?,
        insetsState: InsetsState,
        activeControls: InsetsSourceControl.Array,
        attachedFrame: Rect,
        sizeCompatScale: FloatArray,
    ): Int {
        val ficha = window.asBinder()
        if (ficha in janelas) return WindowManagerGlobal.ADD_DUPLICATE_ADD
        if (attrs.type !in TIPOS) {
            throw UnsupportedOperationException(
                "IWindowSession.addToDisplayAsUser: janela do tipo ${attrs.type} (${attrs.title}): o Runtime mostra as da Activity, " +
                    "os diálogos e os painéis presos a elas",
            )
        }
        val pai = if (attrs.type in SUBJANELAS) janelas[attrs.token] else null
        if (attrs.type in SUBJANELAS && (pai == null || pai.pai != null)) return WindowManagerGlobal.ADD_BAD_SUBWINDOW_TOKEN
        if (attrs.token == null) return WindowManagerGlobal.ADD_BAD_APP_TOKEN
        if (Hospedeiro.tela != null && janelas.isEmpty()) Hospedeiro.abrirJanela(rotulo(), iconePng())
        val canais = InputChannel.openInputChannelPair(attrs.title.toString())
        if (outInputChannel != null) canais[1].copyTo(outInputChannel)
        canais[1].dispose()
        janelas[ficha] =
            Janela(window, LayoutParams().apply { copyFrom(attrs) }, canais[0], pai).also {
                it.visibilidade = viewVisibility
                it.insetsPedidos = requestedVisibleTypes
                medir(it)
            }
        preencherInsets(insetsState)
        // O retângulo inválido diz que a janela não está presa a outra.
        attachedFrame.set(pai?.areas?.frame ?: Rect(0, 0, -1, -1))
        sizeCompatScale[0] = 1f
        val toque = if (modoDeToque) WindowManagerGlobal.ADD_FLAG_IN_TOUCH_MODE else 0
        return WindowManagerGlobal.ADD_OKAY or WindowManagerGlobal.ADD_FLAG_APP_VISIBLE or toque
    }

    @Synchronized
    override fun relayout(
        window: IWindow,
        attrs: LayoutParams?,
        requestedWidth: Int,
        requestedHeight: Int,
        viewVisibility: Int,
        flags: Int,
        seq: Int,
        lastSyncSeqId: Int,
        outRelayoutResult: WindowRelayoutResult?,
    ): Int {
        val janela = atualizar(window, attrs, requestedWidth, requestedHeight, viewVisibility, "relayout")
        var resultado = 0
        if (Hospedeiro.tela != null && viewVisibility == View.VISIBLE && janela.camada == null) {
            janela.camada = criarCamada(janela)
            resultado = WindowManagerGlobal.RELAYOUT_RES_FIRST_TIME or WindowManagerGlobal.RELAYOUT_RES_SURFACE_CHANGED
        } else if (viewVisibility != View.VISIBLE) {
            janela.camada?.release()
            janela.camada = null
        }
        arrumar()
        if (outRelayoutResult != null) {
            outRelayoutResult.frames.setTo(janela.areas)
            outRelayoutResult.mergedConfiguration.setConfiguration(configuracao(), Configuration.EMPTY)
            val camada = janela.camada
            if (camada != null) {
                outRelayoutResult.surfaceControl.copyFrom(camada, "SessaoDeJanela.relayout")
            } else {
                outRelayoutResult.surfaceControl.release()
            }
            preencherInsets(outRelayoutResult.insetsState)
            outRelayoutResult.syncSeqId = 0
        }
        return resultado
    }

    /**
     * O relayout que não espera resposta: o ViewRootImpl já calculou o lugar da janela, e só conta os
     * atributos dela e o tamanho que mediu.
     */
    @Synchronized
    override fun relayoutAsync(
        window: IWindow,
        attrs: LayoutParams?,
        requestedWidth: Int,
        requestedHeight: Int,
        viewVisibility: Int,
        flags: Int,
        seq: Int,
        lastSyncSeqId: Int,
    ) {
        atualizar(window, attrs, requestedWidth, requestedHeight, viewVisibility, "relayoutAsync")
        arrumar()
    }

    private fun atualizar(
        window: IWindow,
        atributos: LayoutParams?,
        largura: Int,
        altura: Int,
        visibilidade: Int,
        metodo: String,
    ): Janela =
        conhecida(window.asBinder(), metodo).also {
            if (atributos != null) it.atributos.copyFrom(atributos)
            it.larguraPedida = largura
            it.alturaPedida = altura
            it.visibilidade = visibilidade
            it.relayouts++
            medir(it)
            // A janela presa segue o lugar da outra.
            janelas.values.filter { presa -> presa.pai === it }.forEach(::medir)
        }

    /**
     * Calcula onde a janela está na tela, como o WindowManagerService: o tamanho que ela pediu, posto
     * pelos atributos dentro da tela ou, na janela presa, em relação à outra, e trazido para dentro da
     * tela.
     */
    private fun medir(janela: Janela) {
        val insets = InsetsState().also(::preencherInsets)
        val semRecorte = Rect().also(insets::getDisplayCutoutSafe)
        janela.areas.attachedFrame = janela.pai?.let { Rect(it.areas.frame) }
        WindowLayout().computeFrames(
            janela.atributos,
            insets,
            semRecorte,
            Tela.limites(),
            configuracao().windowConfiguration.windowingMode,
            janela.larguraPedida,
            janela.alturaPedida,
            janela.insetsPedidos,
            1f,
            janela.areas,
        )
    }

    /** O lugar da camada da janela na tela: o da janela e a margem em volta, da sombra dela. */
    private fun lugarDaCamada(janela: Janela): Rect {
        val tamanho = Point()
        with(janela) {
            WindowLayout.computeSurfaceSize(atributos, Tela.limites(), larguraPedida, alturaPedida, areas.frame, false, tamanho)
            val esquerda = areas.frame.left - atributos.surfaceInsets.left
            val topo = areas.frame.top - atributos.surfaceInsets.top
            return Rect(esquerda, topo, esquerda + tamanho.x, topo + tamanho.y)
        }
    }

    /**
     * As janelas com camada, da de baixo à de cima. As de uma Activity ficam juntas, com a dela embaixo
     * das outras, como o ActivityRecord do Android as põe: um diálogo aberto no onCreate é adicionado
     * antes da janela da Activity, e fica por cima dela. Cada janela tem as presas a ela logo acima,
     * pelo tipo.
     */
    private fun naTela(): List<Janela> =
        janelas.values
            .filter { it.pai == null }
            .groupBy { it.atributos.token }
            .values
            .flatMap { daActivity -> daActivity.sortedBy { it.atributos.type != LayoutParams.TYPE_BASE_APPLICATION } }
            .flatMap { principal ->
                listOf(principal) + janelas.values.filter { it.pai === principal }.sortedBy { SUBJANELAS.getValue(it.atributos.type) }
            }.filter { it.camada != null }

    /** Conta ao hospedeiro quais janelas estão na tela e onde. */
    private fun arrumar() {
        if (Hospedeiro.tela == null) return
        val naTela = naTela()
        val base = naTela.firstOrNull()?.takeIf { lugarDaCamada(it) == Tela.limites() }
        Hospedeiro.arrumar(
            base?.camada,
            naTela.filter { it !== base }.map {
                val escurecer = if (it.tem(LayoutParams.FLAG_DIM_BEHIND)) it.atributos.dimAmount.coerceIn(0f, 1f) else 0f
                Hospedeiro.CamadaFilha(it.camada!!, lugarDaCamada(it), escurecer)
            },
            naTela.map(::naEntrada),
        )
    }

    private fun naEntrada(janela: Janela): Hospedeiro.JanelaNaEntrada {
        val tocavel = !janela.tem(LayoutParams.FLAG_NOT_TOUCHABLE)
        return Hospedeiro.JanelaNaEntrada(
            canal = janela.canalDoSistema,
            area = janela.areas.frame,
            tocaveis = if (tocavel) areasDeToque(janela) else emptyList(),
            modal = tocavel && !janela.tem(LayoutParams.FLAG_NOT_TOUCH_MODAL or LayoutParams.FLAG_NOT_FOCUSABLE),
            avisadaDeFora = janela.tem(LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH),
            focavel = !janela.tem(LayoutParams.FLAG_NOT_FOCUSABLE),
        )
    }

    private fun areasDeToque(janela: Janela): List<Rect> {
        val area = janela.areas.frame
        if (janela.modoDoToque != InternalInsetsInfo.TOUCHABLE_INSETS_REGION) {
            // Com o modo da janela inteira, as margens são zero.
            return listOf(Rect(area).apply { inset(janela.margensDoToque) })
        }
        val partes = RegionIterator(janela.regiaoDoToque)
        return generateSequence { Rect().takeIf(partes::next) }.onEach { it.offset(area.left, area.top) }.toList()
    }

    /**
     * A parte da janela que recebe toque, a partir do canto dela: a barra flutuante de copiar e colar é
     * uma janela maior que a barra.
     */
    @Synchronized
    override fun setInsets(
        window: IWindow,
        touchableInsets: Int,
        contentInsets: Rect,
        visibleInsets: Rect,
        touchableRegion: Region?,
    ) {
        val janela = conhecida(window.asBinder(), "setInsets")
        janela.modoDoToque = touchableInsets
        when (touchableInsets) {
            InternalInsetsInfo.TOUCHABLE_INSETS_CONTENT -> janela.margensDoToque.set(contentInsets)
            InternalInsetsInfo.TOUCHABLE_INSETS_VISIBLE -> janela.margensDoToque.set(visibleInsets)
            else -> janela.margensDoToque.setEmpty()
        }
        if (touchableRegion != null) janela.regiaoDoToque.set(touchableRegion) else janela.regiaoDoToque.setEmpty()
        arrumar()
    }

    /**
     * O aviso do lugar e da configuração de agora para cada janela, que o WindowManagerService
     * manda quando a tela muda. Sem marcar arrasto (dragResizing): o app desenha cada tamanho que
     * recebe, e o que falta dele até lá é o fundo da janela do hospedeiro.
     */
    @Synchronized
    fun mudancasDeTamanho(): List<WindowStateResizeItem> {
        // A janela presa vem sempre depois da outra, de que o lugar dela depende.
        janelas.values.forEach(::medir)
        arrumar()
        return janelas.values.map {
            WindowStateResizeItem(
                it.doApp,
                ClientWindowFrames(it.areas),
                false,
                MergedConfiguration(configuracao(), Configuration.EMPTY),
                InsetsState().also(::preencherInsets),
                false,
                false,
                Display.DEFAULT_DISPLAY,
                0,
                false,
                ActivityWindowInfo(),
            )
        }
    }

    /**
     * O fim do primeiro desenho da janela. O aviso sai depois do desenho no RenderThread, e a janela pode
     * ter fechado antes dele, como a de um menu que o app fecha logo: nesse caso, como no Android, nada
     * acontece.
     */
    @Synchronized
    override fun finishDrawing(
        window: IWindow,
        postDrawTransaction: SurfaceControl.Transaction?,
        seqId: Int,
    ) {
        val janela = janelas[window.asBinder()] ?: return
        postDrawTransaction?.apply()
        janela.desenhada = true
    }

    /**
     * As barras do sistema e o teclado na tela que o app quer ver. O Runtime não tem nenhum deles: o
     * pedido fica guardado, e o estado dos insets da janela continua sem eles.
     */
    @Synchronized
    override fun updateRequestedVisibleTypes(
        window: IWindow,
        requestedVisibleTypes: Int,
        imeStatsToken: ImeTracker.Token?,
    ) {
        conhecida(window.asBinder(), "updateRequestedVisibleTypes").insetsPedidos = requestedVisibleTypes
    }

    /**
     * A área que a janela quer à vista (o cursor de um campo), que no Android só interessa à ampliação
     * de tela da acessibilidade. Sem ampliação ligada, o Android também não faz nada com ela.
     */
    override fun onRectangleOnScreenRequested(
        token: IBinder,
        rectangle: Rect,
    ) = Unit

    /**
     * As áreas em que a janela não quer os gestos do sistema feitos a partir da borda (a alça do cursor).
     * O Runtime não tem gesto do sistema: todo toque na janela já é do app.
     */
    override fun reportSystemGestureExclusionChanged(
        window: IWindow,
        exclusionRects: List<Rect>,
    ) = Unit

    /**
     * Quem trata o voltar na janela. O `ViewRootImpl` o retira depois de a janela sair, quando a Activity
     * termina com ela ainda aberta: nesse caso, como no Android, nada acontece.
     */
    @Synchronized
    override fun setOnBackInvokedCallbackInfo(
        window: IWindow,
        callbackInfo: OnBackInvokedCallbackInfo?,
    ) {
        janelas[window.asBinder()]?.voltar = callbackInfo
    }

    /** A identidade da janela, que as transições do framework comparam: a animação de um menu ao fechar. */
    @Synchronized
    override fun getWindowId(window: IBinder): IWindowId? = janelas[window]?.identidade

    @Synchronized
    override fun remove(clientToken: IBinder) {
        val janela = janelas.remove(clientToken) ?: return
        // As presas a ela saem junto, como no Android.
        val presas = janelas.filterValues { it.pai === janela }
        janelas.keys.removeAll(presas.keys)
        arrumar()
        for (saiu in presas.values + janela) {
            saiu.canalDoSistema.dispose()
            saiu.camada?.release()
        }
    }

    /**
     * A camada de buffer da janela, opaca se o formato da janela não tem alfa e visível: a janela
     * nativa aparece com o primeiro quadro entregue.
     */
    private fun criarCamada(janela: Janela): SurfaceControl {
        val atributos = janela.atributos
        val lugar = lugarDaCamada(janela)
        return SurfaceControl
            .Builder()
            .setName(atributos.title.toString())
            .setBufferSize(lugar.width(), lugar.height())
            .setFormat(atributos.format)
            .setOpaque(!PixelFormat.formatHasAlpha(atributos.format))
            .setHidden(false)
            .setCallsite("SessaoDeJanela.relayout")
            .build()
    }

    /** O rótulo da aplicação no manifesto. */
    private fun rotulo(): String =
        apk.aplicacao.nonLocalizedLabel?.toString()
            ?: apk.aplicacao.labelRes
                .takeIf { it != 0 }
                ?.let { apk.recursos.getText(it).toString() }
            ?: apk.pacote

    /** O ícone da aplicação no manifesto (o padrão do Android, se não houver) em PNG. */
    private fun iconePng(): ByteArray {
        val desenho =
            if (apk.aplicacao.icon != 0) {
                apk.recursos.getDrawable(apk.aplicacao.icon, null)
            } else {
                Resources.getSystem().getDrawable(android.R.drawable.sym_def_app_icon, null)
            }
        val imagem = Bitmap.createBitmap(LADO_DO_ICONE, LADO_DO_ICONE, Bitmap.Config.ARGB_8888)
        desenho.setBounds(0, 0, LADO_DO_ICONE, LADO_DO_ICONE)
        desenho.draw(Canvas(imagem))
        return ByteArrayOutputStream().also { imagem.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
    }

    private fun conhecida(
        ficha: IBinder,
        metodo: String,
    ): Janela = janelas[ficha] ?: throw IllegalArgumentException("IWindowSession.$metodo: janela não adicionada: $ficha")

    /** O display inteiro, sem barras do sistema nem recorte. */
    private fun preencherInsets(estado: InsetsState) {
        estado.set(InsetsState(), true)
        estado.setDisplayFrame(Tela.limites())
    }

    private companion object {
        /** O lado, em pixels, do ícone entregue à janela nativa. */
        const val LADO_DO_ICONE = 256

        /** Os tipos de janela presa a outra que o Runtime mostra, com a altura de cada um sobre ela. */
        val SUBJANELAS =
            mapOf(
                LayoutParams.TYPE_APPLICATION_PANEL to 1,
                LayoutParams.TYPE_APPLICATION_ATTACHED_DIALOG to 1,
                LayoutParams.TYPE_APPLICATION_SUB_PANEL to 2,
                LayoutParams.TYPE_APPLICATION_ABOVE_SUB_PANEL to 3,
            )

        val TIPOS =
            SUBJANELAS.keys +
                setOf(LayoutParams.TYPE_BASE_APPLICATION, LayoutParams.TYPE_APPLICATION, LayoutParams.TYPE_DRAWN_APPLICATION)
    }
}

/** Quem é uma janela, para o app comparar (IWindowId). Perguntar pelo foco dela falha com o nome. */
class IdentidadeDaJanela : IWindowIdNaoAtendido()
