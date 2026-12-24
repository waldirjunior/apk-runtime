// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.ActivityManager
import android.app.IApplicationThread
import android.app.IUiModeManagerCallback
import android.app.UiModeManager
import android.content.ClipData
import android.content.ClipDescription
import android.content.ContextWrapper
import android.content.IOnPrimaryClipChangedListener
import android.content.pm.ActivityInfo
import android.content.pm.ApplicationInfo
import android.content.res.Configuration
import android.database.IContentObserver
import android.graphics.ColorSpace
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.Region
import android.hardware.display.IDisplayManagerCallback
import android.hardware.input.IInputDevicesChangedListener
import android.os.Binder
import android.os.Bundle
import android.os.IBinder
import android.os.LocaleList
import android.os.Process
import android.os.ResultReceiver
import android.provider.Settings
import android.view.Display
import android.view.Gravity
import android.view.IWindow
import android.view.IWindowSessionCallback
import android.view.InputChannel
import android.view.InputDevice
import android.view.InsetsSourceControl
import android.view.InsetsState
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.PointerIcon
import android.view.View
import android.view.ViewTreeObserver.InternalInsetsInfo
import android.view.WindowInsets
import android.view.WindowManager
import android.view.WindowManagerGlobal
import android.view.WindowRelayoutResult
import android.view.inputmethod.ImeTracker
import android.view.inputmethod.InputMethodManager
import android.window.SizeConfigurationBuckets
import com.android.internal.inputmethod.IInputMethodClient
import com.android.internal.inputmethod.IRemoteInputConnection
import java.io.File

/**
 * Testes de contrato dos serviços falsos do caminho da janela (Degrau B, B.6), dentro do Runtime:
 * para cada método atendido, a chamada e a resposta esperada; para cada serviço, um método não
 * atendido que falha com o nome. Recebe o hello-kotlin.apk. Imprime um marcador por caso e sai com
 * erro na primeira falha.
 */
object TestesDaJanela {
    private fun recusado(
        descricao: String,
        chamada: () -> Unit,
    ) {
        try {
            chamada()
            throw AssertionError("$descricao foi atendido")
        } catch (e: MetodoNaoAtendido) {
            println("ok ${e.message}")
        }
    }

    private fun configuracao(): Configuration =
        Tela.configuracao(
            Configuration().apply {
                setToDefaults()
                setLocales(LocaleList.getDefault())
            },
        )

    private fun tarefasEAtividade(apk: ApkLido) {
        val tarefas = ServicoDeTarefas(apk, configuracao(), Hospedeiro::abrirEndereco) { error("nenhuma Activity termina neste teste") }
        check(tarefas.activityClientController === tarefas.controlador)
        println("ok getActivityClientController: o controlador das Activities do processo")
        recusado("getRecentTasks") { tarefas.getRecentTasks(1, 0, 0) }

        val controlador = tarefas.controlador
        val ficha = Binder()
        val desconhecida = Binder()
        val atividade =
            ActivityInfo().apply {
                name = "teste.Atividade"
                applicationInfo = ApplicationInfo().apply { targetSdkVersion = 36 }
                configChanges = ActivityInfo.CONFIG_ORIENTATION
            }
        controlador.registrar(ficha, atividade, emRetrato(360, 640))
        check(controlador.estado(ficha) == ControladorDeAtividade.Estado.LANCADA)
        controlador.reportSizeConfigurations(ficha, null)
        check(controlador.configuracoesDeTamanho(ficha) == null)
        controlador.activityResumed(ficha, false)
        check(controlador.estado(ficha) == ControladorDeAtividade.Estado.RETOMADA)
        controlador.activityIdle(ficha, null, false)
        check(controlador.estado(ficha) == ControladorDeAtividade.Estado.OCIOSA)
        println("ok reportSizeConfigurations, activityResumed e activityIdle: estado LANCADA, RETOMADA, OCIOSA")
        mudancasDeConfiguracao(controlador, ficha)
        val descricao =
            ActivityManager.TaskDescription
                .Builder()
                .setLabel("Hello")
                .build()
        controlador.setTaskDescription(ficha, descricao)
        val guardada = checkNotNull(controlador.descricaoDaTarefa(ficha))
        check(guardada !== descricao && guardada.label == "Hello")
        println("ok setTaskDescription: cópia guardada por Activity")
        check(controlador.getDisplayId(ficha) == Display.DEFAULT_DISPLAY)
        check(controlador.getDisplayId(desconhecida) == Display.INVALID_DISPLAY)
        println("ok getDisplayId: o display padrão; Activity desconhecida, display inválido")
        recusado("activityResumed de Activity desconhecida") { controlador.activityResumed(desconhecida, false) }
        fimDaAtividade(atividade)
    }

    private fun emRetrato(
        larguraDp: Int,
        alturaDp: Int,
    ) = configuracao().apply {
        screenWidthDp = larguraDp
        screenHeightDp = alturaDp
        smallestScreenWidthDp = minOf(larguraDp, alturaDp)
        orientation = Configuration.ORIENTATION_PORTRAIT
    }

    private fun mudancasDeConfiguracao(
        controlador: ControladorDeAtividade,
        ficha: IBinder,
    ) {
        controlador.reportSizeConfigurations(ficha, SizeConfigurationBuckets(arrayOf(emRetrato(600, 960))))
        check(controlador.mudarConfiguracao(ficha, emRetrato(500, 700)) == 0)
        check(controlador.mudarConfiguracao(ficha, emRetrato(500, 700).apply { orientation = Configuration.ORIENTATION_LANDSCAPE }) == 0)
        val cruzou = controlador.mudarConfiguracao(ficha, emRetrato(700, 1000))
        check(cruzou and ActivityInfo.CONFIG_SCREEN_SIZE != 0) { "mudanças: $cruzou" }
        val densidade = controlador.mudarConfiguracao(ficha, emRetrato(700, 1000).apply { densityDpi *= 2 })
        check(densidade == ActivityInfo.CONFIG_DENSITY) { "mudanças: $densidade" }
        controlador.activityRelaunched(ficha)
        println("ok mudarConfiguracao: recria a Activity só por limite cruzado ou mudança que ela não declara")
    }

    private fun fimDaAtividade(atividade: ActivityInfo) {
        val terminadas = mutableListOf<IBinder>()
        var ultimas = 0
        val controlador = ControladorDeAtividade(terminadas::add) { ultimas++ }
        val fichas = List(2) { Binder() }
        fichas.forEach { controlador.registrar(it, atividade, emRetrato(360, 640)) }
        check(controlador.finishActivity(fichas[0], 0, null, 0) && terminadas == listOf(fichas[0]))
        check(controlador.comecarATerminar(fichas[0]) && !controlador.comecarATerminar(fichas[0])) { "terminada duas vezes" }
        controlador.activityPaused(fichas[0])
        check(controlador.estado(fichas[0]) == ControladorDeAtividade.Estado.PAUSADA)
        controlador.activityDestroyed(fichas[0])
        check(ultimas == 0 && controlador.fichas() == listOf(fichas[1]))
        controlador.activityDestroyed(fichas[1])
        check(ultimas == 1 && controlador.fichas().isEmpty())
        println("ok finishActivity, activityPaused e activityDestroyed: o fim de cada Activity, e o aviso da última")
        recusado("finishActivityAffinity") { controlador.finishActivityAffinity(fichas[1]) }
    }

    private fun janelas(apk: ApkLido) {
        val servico = ServicoDeJanelas(::configuracao, apk)
        check(servico.openSession(IWindowSessionCallback.Stub.asInterface(Binder())) === servico.sessao)
        check(servico.currentAnimatorScale == 1f && !servico.hasNavigationBar(Display.DEFAULT_DISPLAY))
        println("ok openSession, getCurrentAnimatorScale e hasNavigationBar: a sessão do processo, escala 1, sem barra")
        recusado("isKeyguardLocked") { servico.isKeyguardLocked }

        val sessao = servico.sessao
        val janela = IWindow.Stub.asInterface(Binder())
        val atributos =
            WindowManager.LayoutParams(WindowManager.LayoutParams.TYPE_APPLICATION).apply {
                title = "teste"
                token = Binder()
            }
        val canal = InputChannel()
        val insets = InsetsState()
        val anexado = Rect(1, 2, 3, 4)
        val escala = floatArrayOf(0f)
        val resultado = adicionar(sessao, janela, atributos, canal, insets, anexado, escala)
        check(
            resultado ==
                WindowManagerGlobal.ADD_OKAY or WindowManagerGlobal.ADD_FLAG_APP_VISIBLE or WindowManagerGlobal.ADD_FLAG_IN_TOUCH_MODE,
        ) { "addToDisplayAsUser: $resultado" }
        check(insets.displayFrame == Tela.limites() && !anexado.isValid && escala[0] == 1f)
        val copia = canal.dup()
        check(copia.token === canal.token && InputChannel.openInputChannelPair("outro")[0].token !== canal.token)
        copia.dispose()
        check(adicionar(sessao, janela, atributos) == WindowManagerGlobal.ADD_DUPLICATE_ADD)
        println("ok addToDisplayAsUser: visível, em modo de toque, com canal de entrada e o display inteiro; de novo, duplicada")
        println("ok InputChannel.getToken: um por canal, o mesmo na cópia dele")
        try {
            canal.name
            throw AssertionError("InputChannel.getName foi atendido")
        } catch (e: UnsatisfiedLinkError) {
            check("nativeGetName" in e.message!!)
            println("ok nativo de InputChannel não atendido falha pelo nome: nativeGetName")
        }
        val saida = WindowRelayoutResult()
        check(sessao.relayout(janela, null, 100, 200, View.VISIBLE, 0, 1, 0, saida) == 0)
        check(saida.frames.frame == Tela.limites() && saida.frames.displayFrame == Tela.limites())
        check(!saida.surfaceControl.isValid)
        check(saida.mergedConfiguration.mergedConfiguration.densityDpi == Tela.densidadeDpi)
        println("ok relayout: o display inteiro, a configuração da tela e nenhuma superfície")
        try {
            sessao.relayout(IWindow.Stub.asInterface(Binder()), null, 1, 1, View.VISIBLE, 0, 2, 0, WindowRelayoutResult())
            throw AssertionError("relayout de janela não adicionada foi atendido")
        } catch (e: IllegalArgumentException) {
            check(e.message!!.startsWith("IWindowSession.relayout: janela não adicionada"))
            println("ok relayout de janela não adicionada recusado com o nome")
        }
        val fechada = IWindow.Stub.asInterface(Binder())
        sessao.finishDrawing(fechada, null, 0)
        sessao.setOnBackInvokedCallbackInfo(fechada, null)
        check(!sessao.janelas().single().desenhada)
        sessao.finishDrawing(janela, null, 0)
        sessao.setOnBackInvokedCallbackInfo(janela, null)
        check(sessao.janelas().single().desenhada)
        println("ok finishDrawing e setOnBackInvokedCallbackInfo guardados na janela; os de uma que já fechou, ignorados")
        sessao.relayoutAsync(janela, null, 100, 200, View.VISIBLE, 0, 3, 0)
        sessao.updateRequestedVisibleTypes(janela, WindowInsets.Type.ime(), null)
        sessao.onRectangleOnScreenRequested(janela.asBinder(), Rect())
        check(sessao.janelas().single().let { it.relayouts == 2 && it.insetsPedidos == WindowInsets.Type.ime() })
        servico.setInTouchMode(false, Display.DEFAULT_DISPLAY)
        check(!sessao.modoDeToque)
        println("ok relayoutAsync, updateRequestedVisibleTypes, onRectangleOnScreenRequested e setInTouchMode: só o que a janela pediu")
        recusado("pokeDrawLock") { sessao.pokeDrawLock(janela.asBinder()) }
        janelasPresas(sessao, janela)
        sessao.remove(janela.asBinder())
        check(sessao.janelas().isEmpty())
        println("ok remove: a janela sai, com as presas a ela e o lado do sistema do canal")
    }

    private fun adicionar(
        sessao: SessaoDeJanela,
        janela: IWindow,
        atributos: WindowManager.LayoutParams,
        canal: InputChannel = InputChannel(),
        insets: InsetsState = InsetsState(),
        anexado: Rect = Rect(),
        escala: FloatArray = floatArrayOf(0f),
    ): Int =
        sessao.addToDisplayAsUser(
            janela,
            atributos,
            View.VISIBLE,
            Display.DEFAULT_DISPLAY,
            0,
            0,
            canal,
            insets,
            InsetsSourceControl.Array(),
            anexado,
            escala,
        )

    private fun janelasPresas(
        sessao: SessaoDeJanela,
        principal: IWindow,
    ) {
        fun painel(
            dona: IBinder?,
            tipo: Int = WindowManager.LayoutParams.TYPE_APPLICATION_PANEL,
        ) = WindowManager.LayoutParams(200, 100, tipo, 0, PixelFormat.TRANSLUCENT).apply {
            title = "painel"
            token = dona
            gravity = Gravity.TOP or Gravity.LEFT
            x = Tela.larguraPx - 130
            y = 50
        }

        fun nova() = IWindow.Stub.asInterface(Binder())
        check(adicionar(sessao, nova(), painel(null, WindowManager.LayoutParams.TYPE_APPLICATION)) == WindowManagerGlobal.ADD_BAD_APP_TOKEN)
        check(adicionar(sessao, nova(), painel(Binder())) == WindowManagerGlobal.ADD_BAD_SUBWINDOW_TOKEN)
        try {
            adicionar(sessao, nova(), painel(Binder(), WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY))
            throw AssertionError("janela de sistema foi atendida")
        } catch (e: UnsupportedOperationException) {
            check(e.message!!.startsWith("IWindowSession.addToDisplayAsUser: janela do tipo 2038 (painel)"))
        }
        println("ok addToDisplayAsUser sem dona, com dona desconhecida e de sistema: recusadas, as duas primeiras com o código do Android")

        val janela = nova()
        val dona = Rect()
        check(adicionar(sessao, janela, painel(principal.asBinder()), anexado = dona) and WindowManagerGlobal.ADD_FLAG_APP_VISIBLE != 0)
        check(dona == Tela.limites()) { "a dona do painel está em $dona" }
        check(adicionar(sessao, nova(), painel(janela.asBinder())) == WindowManagerGlobal.ADD_BAD_SUBWINDOW_TOKEN)
        val saida = WindowRelayoutResult()
        sessao.relayout(janela, null, 200, 100, View.VISIBLE, 0, 1, 0, saida)
        check(saida.frames.frame == Rect(Tela.larguraPx - 200, 50, Tela.larguraPx, 150)) { "painel em ${saida.frames.frame}" }
        sessao.setInsets(janela, InternalInsetsInfo.TOUCHABLE_INSETS_REGION, Rect(), Rect(), Region(10, 10, 20, 20))
        sessao.reportSystemGestureExclusionChanged(janela, emptyList())
        check(
            sessao
                .janelas()
                .last()
                .regiaoDoToque.bounds == Rect(10, 10, 20, 20),
        )
        println("ok janela presa a outra: o lugar pedido, trazido para dentro da tela, e a parte que recebe toque")
        val (dela, daPrincipal) = listOf(janela, principal).map { checkNotNull(sessao.getWindowId(it.asBinder())) }
        check(sessao.getWindowId(janela.asBinder()) === dela && daPrincipal !== dela && sessao.getWindowId(Binder()) == null)
        println("ok getWindowId: uma identidade por janela, e nenhuma para a desconhecida")
        recusado("isFocused") { dela.isFocused }
    }

    private fun telas() {
        val telas = ServicoDeTelas()
        val informacoes = checkNotNull(telas.getDisplayInfo(Display.DEFAULT_DISPLAY))
        check(informacoes.logicalWidth == Tela.larguraPx && informacoes.logicalHeight == Tela.alturaPx)
        check(telas.getDisplayInfo(1) == null && telas.getDisplayIds(false).contentEquals(intArrayOf(Display.DEFAULT_DISPLAY)))
        println("ok getDisplayInfo e getDisplayIds: um display, ${informacoes.logicalWidth}x${informacoes.logicalHeight}")
        check(telas.preferredWideGamutColorSpaceId == ColorSpace.Named.SRGB.ordinal)
        check(telas.overlaySupport.isMixedColorSpacesSupported)
        println("ok getPreferredWideGamutColorSpaceId e getOverlaySupport: sRGB e as propriedades padrão do AOSP")
        val ouvinte = IDisplayManagerCallback.Stub.asInterface(Binder())
        telas.registerCallbackWithEventMask(ouvinte, 1L)
        telas.registerCallbackWithEventMask(ouvinte, 3L)
        check(telas.ouvintes().single().second == 3L)
        println("ok registerCallbackWithEventMask: um ouvinte por binder, com a última máscara")
        recusado("getStableDisplaySize") { telas.stableDisplaySize }
    }

    private fun entradaDeTexto() {
        val servico = ServicoDeEntradaDeTexto()
        val cliente = IInputMethodClient.Stub.asInterface(Binder())
        servico.addClient(cliente, IRemoteInputConnection.Stub.asInterface(Binder()), Display.DEFAULT_DISPLAY)
        check(servico.clientes() == mapOf(cliente to Display.DEFAULT_DISPLAY))
        println("ok addClient: o cliente guardado com o display")
        check(servico.imeTrackerService == null)
        println("ok getImeTrackerService: nenhum, porque não há teclado na tela")
        val respostas = mutableListOf<Int>()
        val resposta =
            object : ResultReceiver(null) {
                override fun onReceiveResult(
                    codigo: Int,
                    dados: Bundle?,
                ) {
                    respostas += codigo
                }
            }
        val pedido = ImeTracker.Token.empty()
        check(!servico.showSoftInput(cliente, null, pedido, 0, 0, resposta, 0, false))
        check(!servico.hideSoftInput(cliente, null, pedido, 0, resposta, 0, false))
        check(respostas == List(2) { InputMethodManager.RESULT_UNCHANGED_HIDDEN }) { "$respostas" }
        println("ok showSoftInput e hideSoftInput: recusados, com o teclado na tela sempre escondido")
        recusado("getInputMethodList") { servico.getInputMethodList(0, 0) }
    }

    private fun conteudo() {
        val servico = ServicoDeConteudo()
        val observador = IContentObserver.Stub.asInterface(Binder())
        val endereco = Settings.System.CONTENT_URI
        servico.registerContentObserver(endereco, true, observador, 0, 36)
        check(servico.observadores() == mapOf(observador.asBinder() to listOf(endereco)))
        servico.unregisterContentObserver(observador)
        check(servico.observadores().isEmpty())
        println("ok registerContentObserver e unregisterContentObserver: o observador guardado e tirado")
        recusado("notifyChange") { servico.notifyChange(arrayOf(endereco), null, false, 0, 0, 36, "x") }
    }

    private class AreaQueConta(
        private val area: AreaDoProcesso = AreaDoProcesso(),
    ) : AreaDeTransferencia by area {
        var leituras = 0

        override fun ler(): String? = area.ler().also { leituras++ }
    }

    private fun areaDeTransferencia() {
        val sistema = AreaQueConta()
        val servico = ServicoDeAreaDeTransferencia(sistema)
        var avisos = 0
        val ouvinte =
            object : IOnPrimaryClipChangedListener.Stub() {
                override fun dispatchPrimaryClipChanged() {
                    avisos++
                }
            }
        servico.addPrimaryClipChangedListener(ouvinte, "x", null, 0, 0)
        check(!servico.hasPrimaryClip("x", null, 0, 0) && servico.getPrimaryClip("x", null, 0, 0) == null)
        servico.setPrimaryClip(ClipData.newPlainText("rótulo", "copiado"), "x", null, 0, 0)
        check(servico.hasPrimaryClip("x", null, 0, 0) && servico.hasClipboardText("x", null, 0, 0))
        check(servico.getPrimaryClip("x", null, 0, 0)!!.getItemAt(0).text == "copiado")
        check(servico.getPrimaryClipDescription("x", null, 0, 0)!!.label == "rótulo")
        servico.clearPrimaryClip("x", null, 0, 0)
        check(!servico.hasClipboardText("x", null, 0, 0) && avisos == 2)
        servico.removePrimaryClipChangedListener(ouvinte, "x", null, 0, 0)
        servico.setPrimaryClip(ClipData.newPlainText("", ""), "x", null, 0, 0)
        check(!servico.hasClipboardText("x", null, 0, 0) && avisos == 2) { "$avisos avisos" }
        println("ok área de transferência: o que foi copiado, a descrição, o texto, e o aviso a quem ouve")
        // Outro app copia: as perguntas sobre o conteúdo não o leem, e colar lê uma vez.
        servico.setPrimaryClip(ClipData.newRawUri("só no app", Settings.System.CONTENT_URI), "x", null, 0, 0)
        check(!sistema.temTexto() && servico.getPrimaryClip("x", null, 0, 0)!!.getItemAt(0).uri == Settings.System.CONTENT_URI)
        sistema.escrever("de outro app")
        sistema.leituras = 0
        check(servico.hasPrimaryClip("x", null, 0, 0) && servico.hasClipboardText("x", null, 0, 0))
        val descricao = servico.getPrimaryClipDescription("x", null, 0, 0)!!
        check(descricao.hasMimeType(ClipDescription.MIMETYPE_TEXT_PLAIN) && sistema.leituras == 0)
        check(servico.getPrimaryClip("x", null, 0, 0)!!.getItemAt(0).text == "de outro app" && sistema.leituras == 1)
        servico.setPrimaryClip(
            ClipData.newPlainText("", "um").apply { addItem(ClipData.Item("dois")) },
            "x",
            null,
            0,
            0,
        )
        check(sistema.ler() == "um\ndois" && servico.getPrimaryClip("x", null, 0, 0)!!.itemCount == 2)
        sistema.escrever(null)
        check(!servico.hasPrimaryClip("x", null, 0, 0) && servico.getPrimaryClipDescription("x", null, 0, 0) == null)
        println("ok área de transferência do sistema: o texto de outro app, lido só ao colar, e o do app para os outros")
        recusado("getPrimaryClipSource") { servico.getPrimaryClipSource("x", null, 0, 0) }
    }

    private fun digitarSemEditor() {
        val servico = ServicoDeEntradaDeTexto()
        val teclas = checkNotNull(servico.digitar("aB"))
        val esperadas =
            listOf(
                KeyEvent.ACTION_DOWN to KeyEvent.KEYCODE_A,
                KeyEvent.ACTION_UP to KeyEvent.KEYCODE_A,
                KeyEvent.ACTION_DOWN to KeyEvent.KEYCODE_SHIFT_LEFT,
                KeyEvent.ACTION_DOWN to KeyEvent.KEYCODE_B,
                KeyEvent.ACTION_UP to KeyEvent.KEYCODE_B,
                KeyEvent.ACTION_UP to KeyEvent.KEYCODE_SHIFT_LEFT,
            )
        check(teclas.map { it.action to it.keyCode } == esperadas) { teclas.contentToString() }
        check(teclas[3].unicodeChar == 'B'.code && teclas[3].displayLabel == 'B')
        @Suppress("DEPRECATION")
        check(checkNotNull(servico.digitar("é")).single().characters == "é")
        println("ok texto sem editor: as teclas do teclado virtual, ou um evento com os caracteres")
    }

    private fun modoDeInterface() {
        val configuracao = configuracao()
        val servico = ServicoDeModoDeInterface { configuracao }
        servico.addCallback(IUiModeManagerCallback.Stub.asInterface(Binder()))
        check(servico.currentModeType == Configuration.UI_MODE_TYPE_NORMAL)
        check(servico.contrast == 0f && servico.forceInvertState == UiModeManager.FORCE_INVERT_TYPE_OFF)
        println("ok getCurrentModeType, getContrast, getForceInvertState e addCallback: aparelho comum, nada muda")
        check(configuracao.uiMode == Configuration.UI_MODE_TYPE_NORMAL or Configuration.UI_MODE_NIGHT_NO)
        check(servico.nightMode == UiModeManager.MODE_NIGHT_NO)
        configuracao.uiMode = Configuration.UI_MODE_TYPE_NORMAL or Configuration.UI_MODE_NIGHT_YES
        check(servico.nightMode == UiModeManager.MODE_NIGHT_YES)
        println("ok getNightMode: o modo noturno da configuração")
        recusado("setNightMode") { servico.nightMode = UiModeManager.MODE_NIGHT_YES }
    }

    private fun audio() {
        val servico = ServicoDeAudio()
        servico.playSoundEffect(0, 0)
        println("ok playSoundEffect: os sons de toque estão desligados")
        recusado("getStreamVolume") { servico.getStreamVolume(0) }
    }

    private fun usuarios() {
        val servico = ServicoDeUsuarios()
        check(servico.isUserUnlockingOrUnlocked(0) && !servico.isUserUnlockingOrUnlocked(10))
        println("ok isUserUnlockingOrUnlocked: o usuário 0, sempre desbloqueado; outro, não")
        recusado("getPrimaryUser") { servico.primaryUser }
    }

    private fun entrada(registro: RegistroDeServicos) {
        val servico = ServicoDeEntrada()
        check(servico.inputDeviceIds.contentEquals(intArrayOf(KeyCharacterMap.VIRTUAL_KEYBOARD)))
        val teclado = servico.getInputDevice(KeyCharacterMap.VIRTUAL_KEYBOARD)
        check(teclado.isVirtual && teclado.keyboardType == InputDevice.KEYBOARD_TYPE_ALPHABETIC)
        println("ok getInputDeviceIds e getInputDevice: só o teclado virtual, alfabético")
        try {
            servico.getInputDevice(1)
            throw AssertionError("getInputDevice(1) foi atendido")
        } catch (e: IllegalArgumentException) {
            println("ok ${e.message}")
        }
        check(servico.velocityTrackerStrategy == null)
        servico.registerInputDevicesChangedListener(IInputDevicesChangedListener.Stub.asInterface(Binder()))
        println("ok getVelocityTrackerStrategy e registerInputDevicesChangedListener: a estratégia padrão, ouvinte guardado")
        check(!servico.setPointerIcon(PointerIcon.getSystemIcon(ContextWrapper(null), PointerIcon.TYPE_TEXT), 0, 2, 0, null))
        println("ok setPointerIcon: recusado, o ponteiro é o do sistema hospedeiro")
        recusado("isInTabletMode") { servico.isInTabletMode }

        registro.registrar(ServicoDeEntrada.NOME, servico)
        val mapa = KeyCharacterMap.load(KeyCharacterMap.VIRTUAL_KEYBOARD)
        check(mapa.keyboardType == KeyCharacterMap.FULL)
        val a = mapa.get(KeyEvent.KEYCODE_A, 0)
        val maiusculo = mapa.get(KeyEvent.KEYCODE_A, KeyEvent.META_SHIFT_ON or KeyEvent.META_SHIFT_LEFT_ON)
        check(a == 'a'.code && maiusculo == 'A'.code) { "KEYCODE_A: $a e $maiusculo" }
        println("ok KeyCharacterMap.load(VIRTUAL_KEYBOARD): tipo FULL do Virtual.kcm, KEYCODE_A dá a, e A com SHIFT")
        try {
            mapa.getMatch(KeyEvent.KEYCODE_A, charArrayOf('a'))
            throw AssertionError("getMatch foi atendido")
        } catch (e: UnsatisfiedLinkError) {
            check("nativeGetMatch" in e.message!!)
            println("ok nativo de KeyCharacterMap não atendido falha pelo nome: nativeGetMatch")
        }
        try {
            TecladoVirtual.carregarMapa("teste.kcm", "type FULL\nmap key 1 ESCAPE\n".toByteArray())
            throw AssertionError("mapa com 'map' foi aceito")
        } catch (e: IllegalArgumentException) {
            println("ok mapa recusado com o arquivo e a linha: ${e.message}")
        }
    }

    private fun atividadesEConfiguracoes(apk: ApkLido) {
        val atividades =
            ServicoDeAtividades(
                apk,
                configuracao(),
                ServicoDeTarefas(apk, configuracao(), Hospedeiro::abrirEndereco) { error("nenhuma Activity termina neste teste") },
            )
        val chamador = IApplicationThread.Stub.asInterface(Binder())
        check(atividades.getContentProvider(chamador, "x", "outro.provedor", 0, true) == null)
        val portador = checkNotNull(atividades.getContentProvider(chamador, "x", Settings.AUTHORITY, 0, true))
        check(portador.info.authority == Settings.AUTHORITY && portador.provider != null && portador.noReleaseNeeded)
        println("ok getContentProvider: o provedor das configurações do sistema; outra autoridade, nulo")
        val provedor = ProvedorDeConfiguracoes().apply { attachInfo(null, portador.info) }
        check(provedor.call(Settings.CALL_METHOD_GET_GLOBAL, "x", null)!!.getString(Settings.NameValueTable.VALUE) == null)
        val lista = provedor.call(Settings.CALL_METHOD_LIST_CONFIG, null, null)!!
        check((lista.getSerializable(Settings.NameValueTable.VALUE) as Map<*, *>).isEmpty())
        println("ok provedor settings: nenhuma configuração gravada, nenhuma flag")
        recusado("PUT_global") { provedor.call(Settings.CALL_METHOD_PUT_GLOBAL, "x", null) }
        val pacotes = ServicoDePacotes(apk, File(System.getenv("ANDROID_ROOT"), "etc/permissions"))
        check(pacotes.sdkSandboxPackageName == null)
        println("ok getSdkSandboxPackageName: o Runtime não tem sandbox de SDK")
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val raiz = RecursosDoSistema.instalar().parentFile.parentFile
        val registro = RegistroDeServicos.instalar()
        registro.registrar(ServicoDePermissoes.NOME, ServicoDePermissoes(File(raiz, "etc/permissions/platform.xml")))
        val apk = LeitorDeApk.ler(File(argumentos[0])).apply { aplicacao.uid = Process.myUid() }
        tarefasEAtividade(apk)
        janelas(apk)
        telas()
        entradaDeTexto()
        conteudo()
        areaDeTransferencia()
        modoDeInterface()
        audio()
        usuarios()
        entrada(registro)
        digitarSemEditor()
        atividadesEConfiguracoes(apk)
    }
}
