// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.graphics.Bitmap
import android.graphics.Rect
import android.view.View
import android.view.ViewGroup
import android.view.inspector.WindowInspector
import android.webkit.WebView
import android.widget.EditText
import android.widget.TextView
import apkruntime.servicos.Hospedeiro.Modificadora
import apkruntime.servicos.RoteiroDoOrcaMobile.areaComAJanelaAnimada
import apkruntime.servicos.RoteiroDoOrcaMobile.areaDe
import apkruntime.servicos.RoteiroDoOrcaMobile.esperarTexto
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

/**
 * Um app dirigido de fora do Runtime, para o teste que precisa mexer no que está do outro lado da rede
 * entre um passo e outro. O teste escreve uma linha por comando no pipe `comandos`, na pasta dos dados do
 * app que o argumento diz, e cada uma recebe uma linha de resposta na saída padrão: `ok`, com o que o
 * comando devolve, ou `falhou`, com o motivo. Entre os comandos ele não acorda, e não entra na medida da
 * CPU do app parado. O que está escrito num campo de texto nunca sai
 * na resposta: pode ser um segredo.
 *
 * Argumentos: o APK da Instalação e a pasta dos comandos.
 */
object AppPorComandos {
    private const val PARADA_MS = 300L
    private const val INTERVALO_MS = 20L

    /** As teclas que não escrevem: o código virtual do macOS e o texto que ele dá com elas. */
    private val TECLAS =
        mapOf(
            "enter" to (0x24 to "\r"),
            "tab" to (0x30 to "\t"),
            "backspace" to (0x33 to "\u007f"),
            "esc" to (0x35 to "\u001b"),
            "esquerda" to (0x7b to "\uf702"),
            "direita" to (0x7c to "\uf703"),
            "baixo" to (0x7d to "\uf701"),
            "cima" to (0x7e to "\uf700"),
        )

    /** O código virtual das letras dos atalhos, no teclado americano. */
    private val LETRAS = mapOf('a' to 0x00, 'c' to 0x08, 'd' to 0x02, 'v' to 0x09, 'z' to 0x06)

    /**
     * O elemento de cima com o texto ou o rótulo: o meio dele, em frações da página, e se ela desenhou um
     * quadro inteiro desde a leitura anterior; nulo se não há. Guarda o que está nesse ponto, e o próximo
     * clique diz em `caiuNoTeste` se foi nele ou, se não, onde.
     */
    private const val ACHAR_NA_PAGINA = """
        (function (texto) {
          const rotulo = (e) => e.getAttribute('aria-label') || e.textContent.trim();
          if (!('caiuNoTeste' in window)) {
            addEventListener('click', ({ target }) => {
              const lido = window.lidoNoTeste;
              window.caiuNoTeste = target === lido || rotulo(target) === rotulo(lido) || rotulo(target);
            }, true);
          }
          window.caiuNoTeste = null;
          const desenhou = window.leituraNoTeste?.desenhou === true;
          const leitura = (window.leituraNoTeste = { desenhou: false });
          requestAnimationFrame(() => requestAnimationFrame(() => (leitura.desenhou = true)));
          const achados = [...document.querySelectorAll('*')].filter((e) =>
            e.getAttribute('aria-label') === texto ||
            (e.childElementCount === 0 && e.textContent.trim() === texto));
          for (const e of achados.reverse()) {
            const r = e.getBoundingClientRect();
            const x = r.left + r.width / 2, y = r.top + r.height / 2;
            const visto = document.elementFromPoint(x, y);
            if (visto && (e.contains(visto) || visto.contains(e))) {
              window.lidoNoTeste = visto;
              return [x / innerWidth, y / innerHeight, desenhou];
            }
          }
          return null;
        })"""

    /** Quantas vezes as Views se desenharam: o comando `quadros` o dá entre os quadros entregues e os pixels repintados. */
    private val desenhos = AtomicInteger()

    private fun <T : View> visiveis(tipo: Class<T>): List<T> {
        val achadas = mutableListOf<T>()

        fun ver(vista: View) {
            if (!vista.isShown) return
            if (tipo.isInstance(vista)) achadas += tipo.cast(vista)!!
            if (vista is ViewGroup) (0 until vista.childCount).forEach { ver(vista.getChildAt(it)) }
        }
        WindowInspector.getGlobalWindowViews().forEach(::ver)
        return achadas
    }

    private fun AppEmTeste.naPagina(script: String): Pair<WebView, String>? {
        val pagina = naPrincipal { visiveis(WebView::class.java).lastOrNull() } ?: return null
        val resposta = LinkedBlockingQueue<String>()
        naPrincipal { pagina.evaluateJavascript(script) { resposta.put(it ?: "null") } }
        return resposta.poll(AppEmTeste.PRAZO_MS, TimeUnit.MILLISECONDS)?.let { pagina to it }
    }

    /**
     * O meio do elemento na janela, quando ele para de mudar de lugar: a página ainda pode estar chegando. Sem
     * um quadro entre duas leituras, a posição igual não diz nada: a página ocupada para no meio da animação.
     */
    private fun AppEmTeste.areaNaPagina(texto: String): Rect {
        var anterior: Pair<Double, Double>? = null
        val limite = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(AppEmTeste.PRAZO_MS)
        while (true) {
            val (pagina, onde) = naPagina("$ACHAR_NA_PAGINA(${JSONObject.quote(texto)})") ?: (null to "null")
            val lido = if (onde == "null") null else JSONArray(onde)
            val meio = lido?.let { it.getDouble(0) to it.getDouble(1) }
            if (pagina != null && meio != null && meio == anterior && lido.getBoolean(2)) {
                val area = caixa(pagina)
                val x = area.left + (meio.first * area.width()).toInt()
                val y = area.top + (meio.second * area.height()).toInt()
                return Rect(x, y, x, y)
            }
            anterior = meio
            check(System.nanoTime() < limite) { "\"$texto\" não apareceu na página" }
            Thread.sleep(PARADA_MS)
        }
    }

    /** Toca no elemento e confere que o toque caiu nele: a página pode se mover entre a leitura e o toque. */
    private fun AppEmTeste.tocarNaPagina(texto: String) {
        clicar(areaNaPagina(texto))
        val limite = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(AppEmTeste.PRAZO_MS)
        while (true) {
            val caiu = naPagina("window.caiuNoTeste")?.second ?: "null"
            if (caiu == "true") return
            check(caiu == "null") { "o toque em \"$texto\" caiu em $caiu" }
            check(System.nanoTime() < limite) { "o toque em \"$texto\" não chegou à página" }
            Thread.sleep(INTERVALO_MS)
        }
    }

    private fun apertar(
        codigo: Int,
        texto: String,
        semModificadoras: String = texto,
        vararg modificadoras: Modificadora,
    ) {
        Hospedeiro.sintetizarModificadoras(*modificadoras)
        for (apertada in listOf(true, false)) {
            Hospedeiro.sintetizarTecla(apertada, codigo, texto, semModificadoras, modificadoras.toSet())
        }
        Hospedeiro.sintetizarModificadoras()
    }

    private fun quantosPixels(cor: Int): Int {
        val foto = Hospedeiro.fotografar()
        val pixels = IntArray(foto.width * foto.height)
        foto.getPixels(pixels, 0, foto.width, 0, 0, foto.width, foto.height)
        return pixels.count { it == cor }
    }

    private fun textosNaTela(): List<String> =
        visiveis(TextView::class.java).filter { it !is EditText }.map { it.text.toString() }.filter(String::isNotEmpty)

    private fun AppEmTeste.fazer(
        comando: String,
        valor: String,
        pasta: File,
    ): Any {
        when (comando) {
            "esperar" -> esperarTexto(valor)
            "tocar" -> clicar(areaDe(valor))
            "tocar-animada" -> clicar(areaComAJanelaAnimada(valor))
            "esperar-na-pagina" -> areaNaPagina(valor)
            "tocar-na-pagina" -> tocarNaPagina(valor)
            "tocar-no-meio" -> clicar(Tela.larguraPx * valor.toInt() / 100, Tela.alturaPx / 2)
            "tocar-no-campo" -> clicar(caixa(naPrincipal { visiveis(EditText::class.java).last() }))
            "copiar" -> Hospedeiro.sintetizarCopiado(File(pasta, valor).readText())
            "digitar" -> digitar(valor)
            "tecla" -> TECLAS.getValue(valor).let { (codigo, texto) -> apertar(codigo, texto) }
            "ctrl" -> apertar(LETRAS.getValue(valor[0]), (valor[0] - 'a' + 1).toChar().toString(), valor, Modificadora.CTRL)
            "comando" -> apertar(LETRAS.getValue(valor[0]), valor, valor, Modificadora.COMANDO)
            "tamanho" -> valor.split('x').map(String::toDouble).let { (largura, altura) -> Hospedeiro.sintetizarTamanho(largura, altura) }
            "escala" -> Hospedeiro.sintetizarEscala(valor.toDouble())
            "foto" -> File(pasta, valor).outputStream().use { Hospedeiro.fotografar().compress(Bitmap.CompressFormat.PNG, 100, it) }
            "pixels" -> return quantosPixels(valor.toLong(16).toInt())
            "quadros" -> return "${Hospedeiro.quadrosEntregues()} ${desenhos.get()} ${Hospedeiro.pixelsRepintados()}"
            "script" -> return checkNotNull(naPagina(File(pasta, valor).readText())) { "não há página" }.second
            "rede" -> mudarRede(valor)
            "cobrir" -> Hospedeiro.sintetizarCoberta(valor == "sim")
            "fechar" -> Hospedeiro.sintetizarFechar(sair = false)
            else -> error("comando desconhecido: $comando")
        }
        return ""
    }

    /** Derruba a rede dos testes, a devolve ou a troca por outra, com outro endereço. */
    private fun mudarRede(como: String) {
        when (como) {
            "cai" -> Rede.sintetizarQueda()
            "volta" -> Rede.sintetizar("lo0", Rede.Transporte.WIFI, tarifada = false)
            "troca" -> Rede.sintetizar("lo0", Rede.Transporte.WIFI, tarifada = false, listOf("192.0.2.7/24"))
            else -> error("rede desconhecida: $como")
        }
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val pasta = File(argumentos[1])
        val comandos = File(pasta, "comandos").bufferedReader()
        AppEmTeste.rodar(File(argumentos[0])) {
            Hospedeiro.sintetizarFoco(true)
            naPrincipal {
                atividade.window.decorView.viewTreeObserver
                    .addOnDrawListener(desenhos::incrementAndGet)
            }
            println("ok pronto")
            comandos.forEachLine { linha ->
                val resposta = runCatching { fazer(linha.substringBefore(' '), linha.substringAfter(' ', ""), pasta) }
                val falha = resposta.exceptionOrNull()
                if (falha == null) {
                    println("ok ${resposta.getOrNull()}")
                } else {
                    println("falhou ${falha.message?.lines()?.first()}; na tela: ${naPrincipal(::textosNaTela)}")
                }
                System.out.flush()
            }
        }
    }
}
