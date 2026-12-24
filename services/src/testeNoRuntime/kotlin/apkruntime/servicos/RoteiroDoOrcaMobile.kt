// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.graphics.Rect
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.view.inspector.WindowInspector
import android.webkit.WebView
import android.widget.TextView
import java.io.File

/**
 * O roteiro do teste de integração do Degrau 5, com o APK oficial do Orca Mobile, sem pareamento:
 * confere a tela inicial contra a imagem de referência, passa por todas as telas que não dependem de
 * pareamento e volta de cada uma, e muda o tema para o escuro. Numa segunda execução da mesma
 * Instalação, confere que o tema escuro ficou, contra uma imagem própria: aberta já no escuro, a borda
 * da barra de abas tem um pixel a menos do que quando o tema muda com ela na tela. As Views são achadas pelo que o usuário lê nelas: o
 * texto ou a descrição de acessibilidade.
 *
 * Argumentos: o APK da Instalação, a pasta das imagens de referência, a pasta onde gravar as fotos,
 * `escura`, que abre o app com o sistema na aparência escura, `primeira` ou `segunda`, e a versão do app.
 */
object RoteiroDoOrcaMobile {
    /**
     * A animação de uma tela que entra acaba, e o texto da tela já é o dela. É menos que os 500 ms em que
     * o cursor de um campo de texto pisca: ele também desenha um quadro.
     */
    private const val PARADA_MS = 400L
    private const val PONTOS_POR_PASSO = 20.0
    private const val PASSO_MS = 16L

    private val COLUNAS = Regex("\\d+ columns")

    /** Uma aba, o que só ela mostra e se ela abre pela gaveta de More, e não pela barra. */
    private class Aba(
        val nome: String,
        val marca: String,
        val emMore: Boolean = false,
    )

    /** As abas de cada versão. Em Bots a versão 0.0.78 desenha o texto com altura zero. */
    private val ABAS =
        mapOf(
            "0.0.78" to
                listOf(
                    Aba("Bots", "No bots yet"),
                    Aba("Agents", "No agents running"),
                    Aba("Usage", "No usage yet"),
                    Aba("Automations", "Schedule agent work"),
                ),
            "0.0.82" to
                listOf(
                    Aba("Bots", "Bots on your phone"),
                    Aba("Sessions", "No sessions yet"),
                    Aba("Activity", "Pair a computer to see its activity here."),
                    Aba("Usage", "No usage yet", emMore = true),
                    Aba("Automations", "Schedule agent work", emMore = true),
                ),
        )

    /** Cada página de Settings e o que só ela mostra. */
    private val PAGINAS =
        listOf(
            "Appearance" to "Usage percentages",
            "Notifications" to "Enable notifications",
            "Voice" to "Transcribe on",
            "Terminal" to "Font and size",
            "Chat" to "Line spacing",
            "Browser" to "Open links",
            "Troubleshooting" to "Run check",
            "About" to "Open-source agent IDE for 100x builders",
        )

    /** As páginas de Settings que só a versão tem. */
    private val PAGINAS_NOVAS = mapOf("0.0.78" to emptyList(), "0.0.82" to listOf("Hosts" to "No computers paired yet."))

    private fun rotulo(vista: View): String? =
        (vista as? TextView)?.text?.toString()?.takeIf(String::isNotEmpty) ?: vista.contentDescription?.toString()

    private fun percorrer(
        vista: View,
        visitar: (View) -> Unit,
    ) {
        if (!vista.isShown) return
        visitar(vista)
        if (vista is ViewGroup) (0 until vista.childCount).forEach { percorrer(vista.getChildAt(it), visitar) }
    }

    /**
     * As Views visíveis na janela, da que está por cima à que está por baixo: a tela de cima cobre a
     * anterior, que continua montada.
     */
    private fun visiveis(): List<View> {
        val todas = mutableListOf<View>()
        WindowInspector.getGlobalWindowViews().forEach { janela -> percorrer(janela) { todas += it } }
        return todas
            .filter { vista ->
                val lugar = IntArray(2).also(vista::getLocationInWindow)
                lugar[0] >= 0 && lugar[0] < Tela.larguraPx && lugar[1] >= 0 && lugar[1] < Tela.alturaPx
            }.asReversed()
    }

    /** A View com o rótulo, ou com ele antes de uma vírgula, como em "Appearance, System". */
    private fun achar(texto: String): View? = visiveis().find { rotulo(it).let { r -> r == texto || r?.startsWith("$texto, ") == true } }

    fun AppEmTeste.esperarTexto(texto: String) = esperar("\"$texto\" na tela") { achar(texto) != null }

    /** Onde está na janela a View com o texto, com a janela já parada. */
    fun AppEmTeste.areaDe(texto: String): Rect {
        esperarTexto(texto)
        esperarParada(0, PARADA_MS)
        return checkNotNull(areaAgora(texto))
    }

    /** O mesmo numa janela que nunca para de se desenhar: espera a View com o texto parar de mudar de lugar. */
    fun AppEmTeste.areaComAJanelaAnimada(texto: String): Rect {
        esperarTexto(texto)
        val limite = SystemClock.uptimeMillis() + AppEmTeste.PRAZO_MS
        var anterior: Rect? = null
        while (true) {
            val area = areaAgora(texto)
            if (area != null && area == anterior) return area
            check(SystemClock.uptimeMillis() < limite) { "\"$texto\" não parou de mudar de lugar" }
            anterior = area
            Thread.sleep(PARADA_MS)
        }
    }

    private fun AppEmTeste.areaAgora(texto: String): Rect? =
        naPrincipal { achar(texto)?.let { vista -> Rect().also(vista::getGlobalVisibleRect) } }

    fun AppEmTeste.tocar(texto: String) = clicar(areaDe(texto))

    private fun AppEmTeste.semErroNaTela(onde: String) {
        val erros = naPrincipal { visiveis().mapNotNull(::rotulo).filter { "Could not" in it || "Something went wrong" in it } }
        check(erros.isEmpty()) { "$onde: $erros" }
    }

    fun AppEmTeste.voltarDe(
        tela: String,
        para: String,
    ) {
        tocar("Back")
        esperar("a volta de $tela para $para") { achar("Back") == null || achar(para) != null }
        esperarTexto(para)
    }

    private fun AppEmTeste.foto(
        nome: String,
        referencias: File,
        saida: File,
    ): String {
        esperarParada(0, PARADA_MS)
        return TestesDaJanelaNativa.comparar(Hospedeiro.fotografar(), referencias, nome, saida)
    }

    private fun AppEmTeste.abas(versao: String) {
        for (aba in ABAS.getValue(versao)) {
            if (aba.emMore) {
                tocar("More")
                esperarTexto("In More")
            }
            tocar(aba.nome)
            esperarTexto(aba.marca)
            esperarParada(0, PARADA_MS)
            semErroNaTela(aba.nome)
            println("ok aba ${aba.nome}: \"${aba.marca}\"")
        }
        tocar("Feed")
        esperarTexto("Connect your computer")
        println("ok de volta à aba Feed")
    }

    private fun AppEmTeste.pareamento() {
        tocar("Scan code")
        esperarTexto("Camera is off")
        println("ok Scan code: a câmera negada, sem erro")
        voltarDe("Scan code", "Connect your computer")
        tocar("Paste code")
        esperarTexto("Paste pairing code")
        esperarParada(0, PARADA_MS)
        println("ok Paste code: a gaveta para colar o código")
        tocar("Cancel")
        esperar("a gaveta fechada") { achar("Paste pairing code") == null }
    }

    /** Rola a lista de Settings até o item, que numa janela baixa pode estar além do fundo dela. */
    private fun AppEmTeste.rolarAte(
        item: String,
        passo: Double = -PONTOS_POR_PASSO,
    ) {
        val ponto = Tela.densidadeDpi / 160.0
        val limite = SystemClock.uptimeMillis() + AppEmTeste.PRAZO_MS
        while (naPrincipal { achar(item) } == null) {
            check(SystemClock.uptimeMillis() < limite) { "\"$item\" não apareceu na lista" }
            Hospedeiro.sintetizarRolagem(
                Tela.larguraPx / 2 / ponto,
                Tela.alturaPx / 2 / ponto,
                0.0,
                passo,
                trackpad = true,
            )
            Thread.sleep(PASSO_MS)
        }
    }

    private fun AppEmTeste.abrirPagina(pagina: String) {
        rolarAte(pagina)
        tocar(pagina)
    }

    private fun AppEmTeste.configuracoes(versao: String) {
        tocar("Settings")
        esperarTexto("Default agent view")
        for ((pagina, marca) in PAGINAS_NOVAS.getValue(versao) + PAGINAS) {
            abrirPagina(pagina)
            esperarTexto(marca)
            esperarParada(0, PARADA_MS)
            semErroNaTela(pagina)
            println("ok $pagina: \"$marca\"")
            voltarDe(pagina, "Default agent view")
        }
    }

    /**
     * A amostra do terminal é uma página no WebView, e quantas colunas cabem é ela quem diz ao app. A
     * preferência dela é o tema da Activity, que o app só monta ao abrir.
     */
    private fun AppEmTeste.amostraDoTerminal(escura: Boolean) {
        tocar("Terminal")
        tocar("Font and size")
        esperar("a amostra do terminal no WebView") { visiveis().any { COLUNAS.matches(rotulo(it).orEmpty()) } }
        semErroNaTela("Font and size")
        println("ok Font and size: a amostra do terminal, no WebView")
        val pagina = naPrincipal { visiveis().filterIsInstance<WebView>().single() }
        esperarNaPagina(pagina, "matchMedia('(prefers-color-scheme: dark)').matches", "$escura")
        println("ok prefers-color-scheme: a página do terminal é ${if (escura) "escura" else "clara"}, como o app abriu")
        voltarDe("Font and size", "Key row")
        voltarDe("Terminal", "Default agent view")
    }

    /** O que o app diz quando a busca de versão nova não acha a rede, e o link que ele manda ao navegador. */
    private fun AppEmTeste.sobreOApp() {
        abrirPagina("About")
        tocar("Check for updates")
        esperarTexto("Couldn't check")
        println("ok Check for updates sem rede: \"Couldn't check\"")
        tocar("orca.dev")
        esperar("o endereço mandado ao navegador") { Hospedeiro.ultimoEndereco().isNotEmpty() }
        println("ok link externo no navegador: ${Hospedeiro.ultimoEndereco()}")
        semErroNaTela("About")
        voltarDe("About", "Default agent view")
    }

    private fun AppEmTeste.temaEscuro() {
        rolarAte("Appearance", PONTOS_POR_PASSO)
        tocar("Appearance")
        tocar("Dark")
        voltarDe("Appearance", "Default agent view")
        esperarTexto("Dark")
        voltarDe("Settings", "Connect your computer")
    }

    /** O WebView precisa da janela do macOS. */
    private fun comWebView() = Hospedeiro.descreverJanela().startsWith("janela do macOS")

    private fun AppEmTeste.escura(
        referencias: File,
        saida: File,
    ) {
        println("ok aberto com o sistema escuro: ${foto("orca-aberto-escuro", referencias, saida)}")
        if (!comWebView()) return
        Hospedeiro.sintetizarFoco(true)
        esperar("a janela com o foco") { atividade.hasWindowFocus() }
        tocar("Settings")
        esperarTexto("Default agent view")
        amostraDoTerminal(escura = true)
    }

    private fun AppEmTeste.primeira(
        referencias: File,
        saida: File,
        versao: String,
    ) {
        println("ok tela inicial: ${foto("orca-inicial", referencias, saida)}")
        seguirOSistema(referencias, saida)
        seguirOIdioma()
        Hospedeiro.sintetizarFoco(true)
        esperar("a janela com o foco") { atividade.hasWindowFocus() }
        abas(versao)
        pareamento()
        configuracoes(versao)
        if (comWebView()) amostraDoTerminal(escura = false)
        sobreOApp()
        temaEscuro()
        println("ok tema escuro: ${foto("orca-escuro", referencias, saida)}")
    }

    /** O app segue a aparência do sistema com a Activity de pé, porque o manifesto dele trata uiMode. */
    private fun AppEmTeste.seguirOSistema(
        referencias: File,
        saida: File,
    ) {
        val antes = atividade
        for ((escura, nome) in listOf(true to "orca-escuro", false to "orca-inicial")) {
            val quadros = Hospedeiro.quadrosEntregues()
            Hospedeiro.sintetizarEscura(escura)
            esperarParada(quadros + 1, PARADA_MS)
            println("ok sistema ${if (escura) "escuro" else "claro"} com o app aberto: ${foto(nome, referencias, saida)}")
        }
        check(atividade === antes) { "a Activity foi recriada" }
    }

    /** O app troca o próprio texto com a Activity de pé, porque o manifesto dele também trata locale. */
    private fun AppEmTeste.seguirOIdioma() {
        val antes = atividade
        Idioma.sintetizar("pt-BR,en-US")
        esperarTexto("Conecte seu computador")
        Idioma.sintetizar("en-US")
        esperarTexto("Connect your computer")
        check(atividade === antes) { "a Activity foi recriada" }
        println("ok português com o app aberto: \"Conecte seu computador\", e de volta ao inglês")
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val referencias = File(argumentos[1])
        val saida = File(argumentos[2])
        if (argumentos[3] == "escura") Hospedeiro.sintetizarEscura(true)
        AppEmTeste.rodar(File(argumentos[0])) {
            esperarTexto("Connect your computer")
            when (argumentos[3]) {
                "escura" -> escura(referencias, saida)
                "primeira" -> primeira(referencias, saida, argumentos[4])
                "segunda" -> println("ok tema escuro guardado: ${foto("orca-aberto-escuro", referencias, saida)}")
                else -> error("execução desconhecida: ${argumentos[3]}")
            }
            Hospedeiro.sintetizarFechar(sair = false)
            Thread.sleep(Long.MAX_VALUE)
        }
    }
}
