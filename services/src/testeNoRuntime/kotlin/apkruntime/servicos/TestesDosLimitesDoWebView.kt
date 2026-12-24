// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.view.View
import android.view.ViewGroup
import android.webkit.WebSettings
import android.webkit.WebView
import java.io.File
import java.io.InputStream
import java.util.concurrent.CompletableFuture
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * O WebView (Degrau 4) onde ele se afasta do caminho comum, contra o que o WebView do Android faz: os
 * atalhos de edição numa página que consome as teclas, respostas do app que não acabam, os arquivos do
 * próprio APK, janelas que a página pede, o histórico de documentos dados prontos e o WebView fora da
 * janela. Todos os casos rodam, e os que falham saem juntos no fim.
 *
 * Argumento: o APK da Instalação, o do hello-webview.
 */
object TestesDosLimitesDoWebView {
    private const val A = "https://a.invalid"
    private const val B = "https://b.invalid"
    private const val VIVAS = 12
    private const val PRESAS = 40

    /** Posições do teclado do macOS. */
    private const val TECLA_C = 0x08
    private const val TECLA_V = 0x09
    private const val TECLA_Z = 0x06

    private val falhas = mutableListOf<String>()

    private fun caso(
        nome: String,
        conferir: () -> Unit,
    ) {
        val falha = runCatching(conferir).exceptionOrNull()
        println(if (falha == null) "ok $nome" else "falhou $nome: ${falha.message}")
        if (falha != null) falhas += nome
    }

    private fun igual(
        obtido: Any?,
        esperado: Any?,
        oQue: String,
    ) = check(obtido == esperado) { "$oQue: $obtido, esperava $esperado" }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        AppEmTeste.rodar(File(argumentos[0])) {
            Hospedeiro.sintetizarFoco(true)
            val pagina = PaginaDeTeste(this)
            pagina.servir("$A/", "<title>a</title>")
            pagina.servir("$B/", "<title>b</title>")
            // Com o outro WebView vivo, a página de erro espera um processo novo, e entra depois da carga seguinte.
            caso("a página de erro que outra já trocou não avisa que terminou") { conferirErroTrocado(pagina) }
            naPrincipal { webViewDoApp().destroy() }
            caso("Cmd+C e Cmd+V num terminal copiam e colam, e Ctrl+C é a tecla") { conferirTerminal(pagina) }
            caso("$VIVAS respostas que não acabam não param as outras da mesma página") { conferirVivas(pagina) }
            caso("$PRESAS respostas presas não param as outras páginas") { conferirPresas(this, pagina) { it.await() } }
            caso("nem as que ignoram o cancelamento") { conferirPresas(this, pagina, ::esperarSemCancelar) }
            caso("file:///android_asset/ carrega, e nenhum outro arquivo") { conferirArquivosDoApk(pagina) }
            caso("window.open e target=_blank sem outras janelas navegam no próprio WebView") { conferirJanelas(pagina) }
            caso("onCreateWindow aceito com um WebView novo é erro com o nome") { conferirJanelaNova(pagina) }
            caso("setForceDark guardado, e removeJavascriptInterface sem nada a tirar") { conferirGuardados(pagina) }
            caso("voltar a um documento dado pronto mostra o documento") { conferirVolta(pagina) }
            caso("no fim de cada carga, o título já é o da página") { conferirTitulos(pagina) }
            caso("sem ninguém ver, a página desenha devagar") { conferirRitmo(pagina) }
            caso("fora da janela a página continua visível, como no Android") { conferirForaDaJanela(pagina) }
            pagina.fechar()
            check(falhas.isEmpty()) { falhas.joinToString("\n", prefix = "falharam ${falhas.size} casos:\n") }
        }
    }

    private fun AppEmTeste.webViewDoApp() = layout.getChildAt(0) as WebView

    private const val TERMINAL = """<!doctype html><title>terminal</title><textarea id="t" style="position:fixed;inset:0">xyz</textarea><script>
const visto = [];
const segurar = (e, texto) => { visto.push(texto); e.preventDefault(); };
t.addEventListener('keydown', (e) => {
  if (e.key === 'Control') return;
  const tecla = (e.metaKey ? 'cmd+' : '') + (e.ctrlKey ? 'ctrl+' : '') + e.key;
  if (e.metaKey || e.key.length > 1) visto.push(tecla); else segurar(e, tecla);
});
document.addEventListener('copy', (e) => { e.clipboardData.setData('text/plain', 'do terminal'); segurar(e, 'copy'); });
document.addEventListener('paste', (e) => segurar(e, 'paste:' + e.clipboardData.getData('text/plain')));
const lido = () => visto.splice(0).join();
</script>"""

    private fun conferirTerminal(pagina: PaginaDeTeste) {
        pagina.servir("$A/terminal", TERMINAL)
        pagina.carregar("$A/terminal")
        pagina.clicar()
        pagina.esperarNaPagina("document.activeElement === t", "true")
        val atalho = { codigo: Int, letra: String, com: Hospedeiro.Modificadora ->
            pagina.avaliar("lido()")
            Hospedeiro.sintetizarModificadoras(com)
            for (apertada in listOf(true, false)) Hospedeiro.sintetizarTecla(apertada, codigo, "", letra, setOf(com))
            Hospedeiro.sintetizarModificadoras()
            Thread.sleep(EFEITO_MS)
            pagina.avaliar("lido()")
        }
        val area = checkNotNull(Hospedeiro.areaDeTransferencia)
        area.escrever("de fora")
        igual(atalho(TECLA_C, "c", Hospedeiro.Modificadora.CTRL), "\"ctrl+c\"", "Ctrl+C")
        igual(area.ler(), "de fora", "a área depois de Ctrl+C")
        igual(atalho(TECLA_V, "v", Hospedeiro.Modificadora.COMANDO), "\"cmd+v,paste:de fora\"", "Cmd+V")
        igual(atalho(TECLA_C, "c", Hospedeiro.Modificadora.COMANDO), "\"cmd+c,copy\"", "Cmd+C")
        igual(area.ler(), "do terminal", "a área depois de Cmd+C")
        igual(atalho(TECLA_Z, "z", Hospedeiro.Modificadora.COMANDO), "\"cmd+z\"", "Cmd+Z")
    }

    private fun esperarSemCancelar(soltar: CountDownLatch) {
        while (soltar.count > 0) runCatching { soltar.await() }
    }

    /** A página pede [quantas] respostas, e o corpo de cada uma fica preso na leitura até [comElas] acabar. */
    private fun prender(
        pagina: PaginaDeTeste,
        quantas: Int,
        esperar: (CountDownLatch) -> Unit,
        comElas: () -> Unit,
    ) {
        val lendo = CountDownLatch(VIVAS)
        val soltar = CountDownLatch(1)
        for (i in 1..quantas) {
            pagina.respostas["$A/presa/$i"] = {
                PaginaDeTeste.resposta(
                    object : InputStream() {
                        override fun read(): Int {
                            lendo.countDown()
                            esperar(soltar)
                            return -1
                        }
                    },
                )
            }
        }
        pagina.servir("$A/que-pede", "<title>pede</title><script>for (let i = 1; i <= $quantas; i++) fetch('/presa/' + i)</script>")
        try {
            pagina.carregar("$A/que-pede")
            check(lendo.await(AppEmTeste.PRAZO_MS, TimeUnit.MILLISECONDS)) { "as respostas não foram lidas" }
            comElas()
        } finally {
            soltar.countDown()
        }
    }

    private fun conferirVivas(pagina: PaginaDeTeste) =
        prender(pagina, VIVAS, CountDownLatch::await) {
            pagina.servir("$A/outra", "chegou")
            pagina.avaliar("fetch('/outra').then((r) => r.text()).then((t) => { window.outra = t }); 0")
            pagina.esperarNaPagina("window.outra", "\"chegou\"")
        }

    /** A página que as pediu dá lugar a outra. */
    private fun conferirPresas(
        app: AppEmTeste,
        pagina: PaginaDeTeste,
        esperar: (CountDownLatch) -> Unit,
    ) = prender(pagina, PRESAS, esperar) {
        pagina.carregar("$A/")
        val outra = PaginaDeTeste(app)
        outra.servir("$B/", "<title>b</title>")
        outra.carregar("$B/")
        outra.fechar()
    }

    private fun conferirArquivosDoApk(pagina: PaginaDeTeste) {
        pagina.carregar("file:///android_asset/index.html")
        igual(pagina.naPrincipal { title }, "Grade de texto", "o título")
        igual(pagina.avaliar("document.styleSheets.length > 0 && getComputedStyle(document.body).margin === '0px'"), "true", "o estilo")
        pagina.esperarNaPagina("document.getElementById('marca').naturalWidth > 0", "true")
        pagina.naPrincipal {
            loadDataWithBaseURL("file:///android_asset/", "<title>dado</title><img id=m src=marca.svg>", "text/html", null, null)
        }
        pagina.esperar("terminou file:///android_asset/")
        pagina.esperarNaPagina("document.getElementById('m').naturalWidth > 0", "true")
        for (arquivo in listOf("file:///android_asset/nao-existe.html", "file:///etc/hosts", "file:///android_asset/../classes.dex")) {
            pagina.retornosPendentes()
            pagina.naPrincipal { loadUrl(arquivo) }
            pagina.esperar("erro")
        }
    }

    private fun conferirJanelas(pagina: PaginaDeTeste) {
        pagina.servir("$A/abre", "<body style='margin:0' onclick=\"window.open('$B/')\"><p style='height:100vh'>texto")
        pagina.servir("$A/liga", "<body style='margin:0'><a target=_blank href='$B/' style='display:block;height:100vh'>b</a>")
        for (endereco in listOf("$A/abre", "$A/liga")) {
            pagina.carregar(endereco)
            pagina.retornosPendentes()
            pagina.clicar()
            pagina.esperar("navegar $B/ gesto=true principal=true")
            pagina.esperar("terminou $B/")
        }
    }

    private fun conferirJanelaNova(pagina: PaginaDeTeste) {
        pagina.naPrincipal { settings.setSupportMultipleWindows(true) }
        val pedida = CompletableFuture<android.os.Message>()
        pagina.aoPedirJanela = { pedida.complete(it) }
        pagina.carregar("$A/abre")
        pagina.clicar()
        val resposta = pedida.get(AppEmTeste.PRAZO_MS, TimeUnit.MILLISECONDS)
        val erro = pagina.naPrincipal { runCatching { resposta.target.dispatchMessage(resposta) }.exceptionOrNull() }
        check(erro is MetodoNaoAtendido && "onCreateWindow" in erro.message.orEmpty()) { "$erro" }
        pagina.naPrincipal { settings.setSupportMultipleWindows(false) }
    }

    @Suppress("DEPRECATION")
    private fun conferirGuardados(pagina: PaginaDeTeste) =
        pagina.naPrincipal {
            igual(settings.forceDark, WebSettings.FORCE_DARK_AUTO, "o padrão")
            settings.forceDark = WebSettings.FORCE_DARK_OFF
            igual(settings.forceDark, WebSettings.FORCE_DARK_OFF, "o guardado")
            removeJavascriptInterface("ReactNativeWebView")
        }

    private fun conferirVolta(pagina: PaginaDeTeste) {
        pagina.naPrincipal { loadDataWithBaseURL("$A/doc", "<title>dado pronto</title>", "text/html", null, "$A/doc") }
        pagina.esperar("terminou $A/doc")
        pagina.servir("$A/doc", "<title>do app</title>")
        pagina.carregar("$B/")
        pagina.naPrincipal { goBack() }
        pagina.esperar("terminou $A/doc")
        igual(pagina.naPrincipal { title }, "dado pronto", "o documento ao voltar")
        pagina.carregar("$A/doc")
        igual(pagina.naPrincipal { title }, "do app", "o mesmo endereço por loadUrl")
        pagina.carregar("$B/")
        pagina.naPrincipal { goBack() }
        pagina.esperar("terminou $A/doc")
        igual(pagina.naPrincipal { title }, "do app", "voltar ao que veio por loadUrl")
    }

    private fun conferirTitulos(pagina: PaginaDeTeste) {
        pagina.carregar("$A/")
        igual(pagina.tituloNoFim, "a", "a primeira página")
        pagina.carregar("$B/")
        igual(pagina.tituloNoFim, "b", "a segunda página")
        val errados =
            (1..VOLTAS).flatMap {
                pagina.naPrincipal { goBack() }
                pagina.esperar("terminou $A/")
                val naVolta = pagina.tituloNoFim
                pagina.naPrincipal { goForward() }
                pagina.esperar("terminou $B/")
                listOf(naVolta to "a", pagina.tituloNoFim to "b").filter { (obtido, esperado) -> obtido != esperado }
            }
        check(errados.isEmpty()) { "${errados.size} de ${2 * VOLTAS}: ${errados.take(3)}" }
    }

    private fun conferirForaDaJanela(pagina: PaginaDeTeste) {
        pagina.carregar("$A/")
        val pai = pagina.naPrincipal { parent as ViewGroup }
        pagina.naPrincipal { pai.removeView(this) }
        pagina.esperarNaPagina("document.visibilityState", "\"visible\"")
        pagina.naPrincipal { pai.addView(this) }
        pagina.esperarNaPagina("document.visibilityState", "\"visible\"")
    }

    private fun conferirErroTrocado(pagina: PaginaDeTeste) {
        repeat(TROCAS) {
            pagina.carregar("$A/")
            pagina.naPrincipal { loadUrl("$A/falha") }
            pagina.esperar("erro -2 $A/falha")
            pagina.naPrincipal { loadUrl("$B/") }
            pagina.esperar("começou $B/")
            Thread.sleep(EFEITO_MS)
            val depois = pagina.retornosPendentes().filter { it.startsWith("terminou") }
            igual(depois, listOf("terminou $B/"), "o que terminou depois de a outra começar")
        }
        pagina.naPrincipal { loadUrl("$A/falha") }
        pagina.esperar("terminou $A/falha")
    }

    /**
     * Com a janela coberta ou o WebView escondido, o ritmo é o do app coberto (ADR 0032). À vista, basta passar
     * dele: a taxa cheia depende da prioridade do processo, que nos testes é baixa, e com ela o macOS atrasa os
     * temporizadores curtos.
     */
    private fun conferirRitmo(pagina: PaginaDeTeste) {
        pagina.servir("$A/anima", "<p>texto<script>let q = 0; const f = () => { q++; requestAnimationFrame(f) }; f()</script>")
        pagina.carregar("$A/anima")
        val quadros = {
            Thread.sleep(EFEITO_MS)
            val antes = pagina.avaliar("q").toInt()
            Thread.sleep(MEDIR_MS)
            pagina.avaliar("q").toInt() - antes
        }
        val aVista = { generateSequence(quadros).take(TENTATIVAS).firstOrNull { it > POUCOS } ?: error("à vista, devagar como coberta") }
        val medidos = mutableListOf("à vista ${aVista()}")
        val semVer = { como: String ->
            val contados = quadros()
            medidos += "$como $contados"
            check(contados in 1..POUCOS) { "$medidos" }
        }
        Hospedeiro.sintetizarCoberta(true)
        semVer("coberta")
        Hospedeiro.sintetizarCoberta(false)
        medidos += "de volta ${aVista()}"
        pagina.naPrincipal { visibility = View.GONE }
        semVer("escondida")
        pagina.naPrincipal { visibility = View.VISIBLE }
        System.err.println("medida: quadros da página em $MEDIR_MS ms: ${medidos.joinToString()}")
    }

    private const val EFEITO_MS = 250L
    private const val TROCAS = 5
    private const val VOLTAS = 20
    private const val MEDIR_MS = 2_000L
    private const val TENTATIVAS = 10

    /** Quatro por segundo, com folga para o quadro em curso. */
    private const val POUCOS = 10
}
