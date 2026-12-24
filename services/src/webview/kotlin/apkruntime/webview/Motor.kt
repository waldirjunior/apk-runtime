// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.webview

import android.util.Log
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicLong

/**
 * O motor das páginas (glue/cef, ADR 0022), do lado do app: um só no processo, iniciado pelo primeiro
 * WebView. Os pedidos não esperam; o que acontece nas páginas chega numa thread só daqui, que o entrega
 * ao [Ouvinte] da página. Os nativos são de glue/cef/jni.cc.
 */
internal object Motor {
    /** O que aconteceu numa página, com os números de webview::Tipo (glue/cef/motor.h). */
    class Evento(
        val tipo: Int,
        val id: Long,
        val numero: Long,
        val marca: Boolean,
        val textos: Array<String>,
    )

    fun interface Ouvinte {
        /** Na thread dos eventos, que não pode esperar pela de interface. */
        fun aconteceu(evento: Evento)
    }

    const val FALHA = 0
    const val INICIO = 1
    const val FIM = 2
    const val ERRO = 3
    const val CARREGANDO = 4
    const val PROGRESSO = 5
    const val TITULO = 6
    const val ENDERECO = 7
    const val REQUISICAO = 8
    const val NAVEGACAO = 9
    const val MENSAGEM = 10
    const val RESULTADO = 11
    const val CONSOLE = 12
    const val JANELA = 13
    const val DOWNLOAD = 14
    const val PROCESSO_ACABOU = 15
    const val EDITOR = 16
    const val ROLAGEM = 17
    const val FECHADA = 18
    private const val COOKIES = 19

    private const val PASTA_DO_CEF = "/system/bin/cef"
    private const val ENOTSUP = 95
    private const val ETIQUETA = "WebView"

    private val ouvintes = ConcurrentHashMap<Int, Ouvinte>()

    init {
        System.loadLibrary("webview_cef")
    }

    /** Inicia o motor com a pasta de dados do WebView no app, o User-Agent e os idiomas das páginas. */
    fun iniciar(
        pastaDeDados: String,
        agente: String,
        idiomas: String,
    ) {
        val erro = nativeIniciar(PASTA_DO_CEF, pastaDeDados, agente, idiomas)
        check(erro != ENOTSUP) { "o WebView precisa da janela do macOS: o processo do app está sem janela" }
        check(erro == 0) { "o motor do WebView não iniciou: errno $erro" }
        Thread(::entregarEventos, "WebView-eventos").apply { isDaemon = true }.start()
    }

    fun novaPagina(ouvinte: Ouvinte): Int {
        // Nenhum evento da página vem antes da primeira carga, que é pedida depois de ela ter ouvinte.
        val id = nativeNovaPagina()
        ouvintes[id] = ouvinte
        return id
    }

    private fun entregarEventos() {
        val numeros = LongArray(CAMPOS)
        while (true) {
            val textos = nativeEsperarEvento(numeros) ?: break
            val (tipo, pagina, id, numero, marca) = numeros
            val evento = Evento(tipo.toInt(), id, numero, marca != 0L, textos)
            if (evento.tipo == FALHA) error("o motor do WebView não iniciou: ${textos[0]}")
            if (evento.tipo == COOKIES) pedidosDeCookies.remove(id)?.complete(evento)
            ouvintes[pagina.toInt()]?.aconteceu(evento)
            if (evento.tipo == FECHADA) ouvintes.remove(pagina.toInt())
        }
        Log.i(ETIQUETA, "o motor do WebView encerrou")
    }

    private val pedidosDeCookies = ConcurrentHashMap<Long, CompletableFuture<Evento>>()
    private val proximoPedido = AtomicLong()

    private fun pedirCookies(pedir: (Long) -> Unit): CompletableFuture<Evento> {
        val id = proximoPedido.incrementAndGet()
        return CompletableFuture<Evento>().also {
            pedidosDeCookies[id] = it
            pedir(id)
        }
    }

    /** Os cookies que o endereço recebe, como no cabeçalho Cookie; vazio sem nenhum. */
    fun lerCookies(endereco: String): CompletableFuture<String> = pedirCookies { nativeLerCookies(it, endereco) }.thenApply { it.textos[0] }

    /** Quantos cookies saíram. */
    fun apagarCookies(): CompletableFuture<Long> = pedirCookies(::nativeApagarCookies).thenApply { it.numero }

    /** Grava no disco os cookies que ainda estão só na memória. */
    fun esvaziarCookies(): CompletableFuture<Unit> = pedirCookies(::nativeEsvaziarCookies).thenApply { }

    private const val CAMPOS = 5

    @JvmStatic private external fun nativeIniciar(
        pastaDoCef: String,
        pastaDeDados: String,
        agente: String,
        idiomas: String,
    ): Int

    /** Espera o próximo evento: os números em [numeros] (tipo, página, id, número, marca) e os textos. */
    @JvmStatic private external fun nativeEsperarEvento(numeros: LongArray): Array<String>?

    @JvmStatic private external fun nativeNovaPagina(): Int

    @JvmStatic external fun nativeFechar(pagina: Int)

    @JvmStatic external fun nativeAjustar(
        pagina: Int,
        javascript: Boolean,
        armazenamento: Boolean,
    )

    @JvmStatic external fun nativeDimensionar(
        pagina: Int,
        largura: Int,
        altura: Int,
        densidadeDpi: Int,
        quadrosPorSegundo: Int,
    )

    /** O lugar na janela: a camada dona, a área e o recorte (esquerda, topo, direita, fundo); nulo esconde. */
    @JvmStatic external fun nativePorNoLugar(
        pagina: Int,
        lugar: LongArray?,
    )

    /**
     * As regras dos próximos documentos: o nome de cada objeto de mensagem e o texto de cada script de
     * início, com as origens de cada um.
     */
    @JvmStatic external fun nativeConfigurarRegras(
        pagina: Int,
        objetos: Array<String>,
        origensDosObjetos: Array<Array<String>>,
        scripts: Array<String>,
        origensDosScripts: Array<Array<String>>,
    )

    @JvmStatic external fun nativeRegraValida(regra: String): Boolean

    @JvmStatic external fun nativeCarregar(
        pagina: Int,
        endereco: String,
    )

    @JvmStatic external fun nativeAvaliar(
        pagina: Int,
        id: Int,
        script: String,
    )

    @JvmStatic external fun nativeResponderMensagem(
        pagina: Int,
        objeto: String,
        remetente: String,
        texto: String,
    )

    /** O que se pede ao histórico e à carga, na ordem de nativeComandar. */
    enum class Comando { VOLTAR, AVANCAR, RECARREGAR, PARAR, LIMPAR_HISTORICO, LIMPAR_CACHE }

    fun comandar(
        pagina: Int,
        comando: Comando,
    ) = nativeComandar(pagina, comando.ordinal)

    @JvmStatic private external fun nativeComandar(
        pagina: Int,
        comando: Int,
    )

    @JvmStatic external fun nativeDefinirAgente(
        pagina: Int,
        agente: String,
    )

    @JvmStatic external fun nativePreferirEscuro(
        pagina: Int,
        escuro: Boolean,
    )

    @JvmStatic external fun nativeMostrar(
        pagina: Int,
        visivel: Boolean,
    )

    @JvmStatic external fun nativeFocar(
        pagina: Int,
        foco: Boolean,
    )

    @JvmStatic private external fun nativeLerCookies(
        pedido: Long,
        endereco: String,
    )

    @JvmStatic private external fun nativeApagarCookies(pedido: Long)

    @JvmStatic private external fun nativeEsvaziarCookies(pedido: Long)

    @JvmStatic external fun nativeAceitarCookiesDeTerceiros(aceitar: Boolean)

    /** O menor tamanho de letra de todas as páginas, também as abertas. */
    @JvmStatic external fun nativeDefinirMenorLetra(pontos: Int)

    @JvmStatic external fun nativeTocar(
        pagina: Int,
        acao: Int,
        x: Float,
        y: Float,
    )

    @JvmStatic external fun nativeRolar(
        pagina: Int,
        x: Float,
        y: Float,
        deltaX: Float,
        deltaY: Float,
    )

    @JvmStatic external fun nativeTeclar(
        pagina: Int,
        acao: Int,
        codigo: Int,
        modificadoras: Int,
        repeticao: Int,
        caractere: Int,
    )

    @JvmStatic external fun nativeEscrever(
        pagina: Int,
        texto: String,
    )

    /** Os cabeçalhos são nome e valor, um depois do outro. */
    @JvmStatic external fun nativeResponder(
        requisicao: Long,
        status: Int,
        motivo: String,
        tipo: String,
        codificacao: String,
        cabecalhos: Array<String>,
    )

    /** Espera a página ler o que já foi entregue; falso se ela desistiu da requisição. */
    @JvmStatic external fun nativeEntregarCorpo(
        requisicao: Long,
        dados: ByteArray,
        tamanho: Int,
    ): Boolean

    @JvmStatic external fun nativeFimDoCorpo(
        requisicao: Long,
        comErro: Boolean,
    )

    /** O erro é um dos do Chromium. */
    @JvmStatic external fun nativeNaoInterceptar(
        requisicao: Long,
        erro: Int,
    )

    @JvmStatic external fun nativeDecidirNavegacao(
        navegacao: Long,
        cancelar: Boolean,
    )
}
