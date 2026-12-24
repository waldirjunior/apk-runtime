// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.webview

import apkruntime.servicos.NaoAtendido
import apkruntime.webview.gerado.WebSettingsNaoAtendido

/**
 * Os ajustes de um WebView. [mudou] roda quando muda um dos que a página recebe na criação; os outros
 * são só guardados, porque o que eles ligam ou desligam não existe no Runtime (rede, mídia, localização,
 * zoom, senhas), como a tabela da D4.1 diz de cada um. Os valores iniciais são os do Android para um app
 * que mira o Android 11 ou mais novo.
 */
internal class Ajustes(
    private val mudou: (Ajustes) -> Unit,
    private val mudouAgente: (String) -> Unit,
) : WebSettingsNaoAtendido() {
    var javascript = false
        private set
    var armazenamento = false
        private set
    var janelas = false
        private set
    private var agente = Fabrica.AGENTE
    private var menorLetra = MENOR_LETRA

    /** Depois da primeira carga, o que a página recebeu na criação não muda mais. */
    var fixados = false

    private fun daCriacao(
        nome: String,
        igual: Boolean,
        gravar: () -> Unit,
    ) {
        if (igual) return
        if (fixados) throw NaoAtendido.falha(NOME, "$nome depois da primeira carga")
        gravar()
        mudou(this)
    }

    override fun setJavaScriptEnabled(flag: Boolean) = daCriacao("setJavaScriptEnabled", flag == javascript) { javascript = flag }

    override fun getJavaScriptEnabled() = javascript

    override fun setDomStorageEnabled(flag: Boolean) = daCriacao("setDomStorageEnabled", flag == armazenamento) { armazenamento = flag }

    override fun getDomStorageEnabled() = armazenamento

    /** O Chromium tem um mínimo só, do processo: o último que um WebView pede vale para todos. */
    override fun setMinimumFontSize(size: Int) {
        val limitado = size.coerceIn(1, MAIOR_LETRA_MINIMA)
        if (limitado == menorLetra) return
        menorLetra = limitado
        Motor.nativeDefinirMenorLetra(limitado)
    }

    override fun getMinimumFontSize() = menorLetra

    override fun setUserAgentString(ua: String?) {
        agente = if (ua.isNullOrEmpty()) Fabrica.AGENTE else ua
        mudouAgente(agente)
    }

    override fun getUserAgentString() = agente

    override fun setSupportMultipleWindows(support: Boolean) {
        janelas = support
    }

    override fun supportMultipleWindows() = janelas

    // O que a página não pode fazer: ler arquivos do hospedeiro e do app.

    private fun soDesligado(
        nome: String,
        valor: Boolean,
    ) {
        if (valor) throw NaoAtendido.falha(NOME, "$nome(true)")
    }

    override fun setAllowFileAccess(allow: Boolean) = soDesligado("setAllowFileAccess", allow)

    override fun getAllowFileAccess() = false

    override fun setAllowContentAccess(allow: Boolean) = soDesligado("setAllowContentAccess", allow)

    override fun getAllowContentAccess() = false

    override fun setAllowFileAccessFromFileURLs(flag: Boolean) = soDesligado("setAllowFileAccessFromFileURLs", flag)

    override fun getAllowFileAccessFromFileURLs() = false

    override fun setAllowUniversalAccessFromFileURLs(flag: Boolean) = soDesligado("setAllowUniversalAccessFromFileURLs", flag)

    override fun getAllowUniversalAccessFromFileURLs() = false

    override fun setTextZoom(textZoom: Int) {
        if (textZoom != SEM_ZOOM) throw NaoAtendido.falha(NOME, "setTextZoom($textZoom)")
    }

    override fun getTextZoom() = SEM_ZOOM

    // Os que só se guardam.

    private var bancoDeDados = false
    private var misto = MIXED_CONTENT_NEVER_ALLOW
    private var cache = LOAD_DEFAULT
    private var redeBloqueada = false
    private var janelasPorScript = false
    private var midiaPedeGesto = true
    private var zoomEmbutido = false
    private var botoesDeZoom = true
    private var visaoGeral = false
    private var telaLarga = false
    private var senhas = false
    private var formularios = true
    private var escuro = FORCE_DARK_AUTO

    override fun setDatabaseEnabled(flag: Boolean) {
        bancoDeDados = flag
    }

    override fun getDatabaseEnabled() = bancoDeDados

    override fun setMixedContentMode(mode: Int) {
        misto = mode
    }

    override fun getMixedContentMode() = misto

    override fun setCacheMode(mode: Int) {
        cache = mode
    }

    override fun getCacheMode() = cache

    override fun setBlockNetworkLoads(flag: Boolean) {
        redeBloqueada = flag
    }

    override fun getBlockNetworkLoads() = redeBloqueada

    override fun setJavaScriptCanOpenWindowsAutomatically(flag: Boolean) {
        janelasPorScript = flag
    }

    override fun getJavaScriptCanOpenWindowsAutomatically() = janelasPorScript

    override fun setMediaPlaybackRequiresUserGesture(require: Boolean) {
        midiaPedeGesto = require
    }

    override fun getMediaPlaybackRequiresUserGesture() = midiaPedeGesto

    /** Não tem leitura no Android. A página recebe sempre a recusa. */
    override fun setGeolocationEnabled(flag: Boolean) = Unit

    override fun setBuiltInZoomControls(enabled: Boolean) {
        zoomEmbutido = enabled
    }

    override fun getBuiltInZoomControls() = zoomEmbutido

    override fun setDisplayZoomControls(enabled: Boolean) {
        botoesDeZoom = enabled
    }

    override fun getDisplayZoomControls() = botoesDeZoom

    override fun setLoadWithOverviewMode(overview: Boolean) {
        visaoGeral = overview
    }

    override fun getLoadWithOverviewMode() = visaoGeral

    override fun setUseWideViewPort(use: Boolean) {
        telaLarga = use
    }

    override fun getUseWideViewPort() = telaLarga

    override fun setSavePassword(save: Boolean) {
        senhas = save
    }

    override fun getSavePassword() = senhas

    override fun setSaveFormData(save: Boolean) {
        formularios = save
    }

    override fun getSaveFormData() = formularios

    @Deprecated("Deprecated in Java")
    override fun setForceDark(forceDark: Int) {
        escuro = forceDark
    }

    @Deprecated("Deprecated in Java")
    override fun getForceDark() = escuro

    private companion object {
        const val NOME = "android.webkit.WebSettings"
        const val MENOR_LETRA = 8
        const val MAIOR_LETRA_MINIMA = 72
        const val SEM_ZOOM = 100
    }
}
