// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.app.ActivityThread
import android.os.IBinder
import android.os.ResultReceiver
import android.os.SystemClock
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.ImeTracker
import android.view.inputmethod.InputMethodManager
import android.window.ImeOnBackInvokedDispatcher
import apkruntime.servicos.gerado.IInputMethodManagerNaoAtendido
import com.android.internal.inputmethod.IImeTracker
import com.android.internal.inputmethod.IInputMethodClient
import com.android.internal.inputmethod.IRemoteAccessibilityInputConnection
import com.android.internal.inputmethod.IRemoteInputConnection
import com.android.internal.inputmethod.InputBindResult
import com.android.internal.inputmethod.InputConnectionCommandHeader
import com.android.internal.inputmethod.StartInputReason

/**
 * O gerente de métodos de entrada falso (serviço "input_method", Degrau B, B.6), no lugar do
 * InputMethodManagerService do system_server. Registra o cliente de cada InputMethodManager do
 * processo do app, por display. O Runtime não tem teclado na tela nem método de entrada do Android,
 * e responde isso a cada início de entrada; quem compõe o texto é o sistema do hospedeiro (Degrau 1,
 * D1.7), e o texto pronto chega por aqui à View com o foco, pela InputConnection dela, como o de um
 * método de entrada. Sem InputConnection, ele chega como teclas. Os demais métodos falham com o
 * nome, pela classe gerada.
 */
class ServicoDeEntradaDeTexto : IInputMethodManagerNaoAtendido(ChecagemDePermissaoNaoAtendida) {
    private val clientes = mutableMapOf<IInputMethodClient, Int>()

    /** A última conexão que o app abriu, ou nula se a View que ganhou o foco não é um editor de texto. */
    private var conexao: IRemoteInputConnection? = null

    @Synchronized
    override fun addClient(
        client: IInputMethodClient,
        inputConnection: IRemoteInputConnection,
        selfReportedDisplayId: Int,
    ) {
        clientes[client] = selfReportedDisplayId
    }

    /**
     * O acompanhamento dos pedidos de mostrar o teclado na tela, que o Android usa em métricas; nulo,
     * o que o framework aceita, porque não há esse teclado.
     */
    override fun getImeTrackerService(): IImeTracker? = null

    /**
     * A View com o foco mudou, ou a janela ganhou o foco: a conexão nova, se houver, toma o lugar da
     * anterior. O motivo WINDOW_FOCUS_GAIN_REPORT_ONLY só avisa o foco da janela, sem trocar a View.
     */
    override fun startInputOrWindowGainedFocusAsync(
        startInputReason: Int,
        client: IInputMethodClient,
        windowToken: IBinder?,
        startInputFlags: Int,
        softInputMode: Int,
        windowFlags: Int,
        editorInfo: EditorInfo?,
        inputConnection: IRemoteInputConnection?,
        remoteAccessibilityInputConnection: IRemoteAccessibilityInputConnection?,
        unverifiedTargetSdkVersion: Int,
        userId: Int,
        imeDispatcher: ImeOnBackInvokedDispatcher,
        imeRequestedVisible: Boolean,
        startInputSeq: Int,
        useAsyncShowHideMethod: Boolean,
    ) {
        if (startInputReason != StartInputReason.WINDOW_FOCUS_GAIN_REPORT_ONLY) {
            synchronized(this) { conexao = inputConnection }
        }
        client.onStartInputResult(InputBindResult.NO_IME, startInputSeq)
    }

    /**
     * O app pede o teclado na tela, que o Runtime não tem: ele continua escondido, e o pedido volta
     * recusado, como num Android sem método de entrada. Digitar não depende dele.
     */
    override fun showSoftInput(
        client: IInputMethodClient,
        windowToken: IBinder?,
        statsToken: ImeTracker.Token,
        flags: Int,
        lastClickToolType: Int,
        resultReceiver: ResultReceiver?,
        reason: Int,
        async: Boolean,
    ): Boolean = recusarTeclado(resultReceiver)

    override fun hideSoftInput(
        client: IInputMethodClient,
        windowToken: IBinder?,
        statsToken: ImeTracker.Token,
        flags: Int,
        resultReceiver: ResultReceiver?,
        reason: Int,
        async: Boolean,
    ): Boolean = recusarTeclado(resultReceiver)

    private fun recusarTeclado(resposta: ResultReceiver?): Boolean {
        resposta?.send(InputMethodManager.RESULT_UNCHANGED_HIDDEN, null)
        return false
    }

    /**
     * Entrega o texto que o teclado produziu à View com o foco, na thread de interface, e devolve
     * nulo. Se ela não é um editor, devolve o texto como teclas, para a janela, como o
     * BaseInputConnection faz: as do teclado virtual, se ele as tem, ou um evento só com os
     * caracteres.
     */
    fun digitar(texto: String): Array<KeyEvent>? {
        val editor = editor()
        if (editor != null) {
            editor.commitText(InputConnectionCommandHeader(0), texto, 1)
            return null
        }
        return KeyCharacterMap.load(KeyCharacterMap.VIRTUAL_KEYBOARD).getEvents(texto.toCharArray())
            ?: arrayOf(KeyEvent(SystemClock.uptimeMillis(), texto, KeyCharacterMap.VIRTUAL_KEYBOARD, 0))
    }

    /**
     * A conexão, se ela ainda vale: o InputMethodManager do app a fecha sem avisar quando uma janela sem
     * editor toma o foco, como a de um diálogo; e, quando o app troca o texto do campo (um app de
     * mensagens que o limpa ao enviar), ela descarta o que receber até a conexão nova chegar.
     */
    private fun editor(): IRemoteInputConnection? {
        if (synchronized(this) { conexao } == null) return null
        val gerente = ActivityThread.currentApplication().getSystemService(InputMethodManager::class.java)
        // A pergunta trata antes a mudança de foco pendente, que pode trocar a conexão.
        return if (gerente.isAcceptingText) synchronized(this) { conexao }?.takeUnless(::emTroca) else null
    }

    private fun emTroca(conexao: IRemoteInputConnection): Boolean = TROCA_PENDENTE.invoke(conexao) as Boolean

    @Synchronized
    fun clientes(): Map<IInputMethodClient, Int> = clientes.toMap()

    companion object {
        const val NOME = "input_method"

        /** Se o campo mudou e a conexão nova ainda não chegou; a classe da conexão é só do pacote dela. */
        private val TROCA_PENDENTE =
            Class
                .forName("android.view.inputmethod.RemoteInputConnectionImpl")
                .getMethod("hasPendingInvalidation")
                .apply { isAccessible = true }
    }
}
