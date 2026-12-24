// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.graphics.Rect
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.TextView
import apkruntime.servicos.Hospedeiro.Modificadora
import java.io.File

/**
 * O uso do rn-template pelo usuário, do começo ao fim, para o teste de integração do Degrau 3
 * (tests/degrau-3-react-native/integracao.sh), que o abre pelo Instalador. As entradas são feitas pelo
 * próprio processo, pelo caminho das do sistema, e a área de transferência é a dos testes. Cada passo
 * espera o efeito na View que o React Native montou, achada pelo testID dela; os marcadores do
 * JavaScript, quem confere é o teste, no log. O processo termina porque o app terminou.
 *
 * Argumentos: o APK da Instalação, a pasta das imagens de referência e a pasta onde gravar as fotos.
 */
object RoteiroDoRnTemplate {
    private const val TEXTO = "ação é útil"
    private const val CLIQUES = 3
    private const val ITENS = 200
    private const val PASSO_DO_TRACKPAD_PT = 60.0
    private const val LINHAS_DA_RODA = 5.0
    private const val ANIMACAO_MS = 2_000L
    private const val PARADA_MS = 3_000L

    /**
     * Com a animação ligada e a janela à vista, mais quadros do que a batida lenta da janela coberta
     * daria no mesmo tempo. Quantos por segundo é da medição da fluidez, com a máquina livre: aqui, com
     * a prioridade reduzida dos testes, eles variam com a carga.
     */
    private const val QUADROS_DA_ANIMACAO = 10

    private const val BACKSPACE = 0x33
    private const val SETA_ESQUERDA = 0x7b
    private val COMANDO = setOf(Modificadora.COMANDO)

    /** Os códigos virtuais do macOS das letras dos atalhos. */
    private val POSICAO = mapOf('a' to 0x00, 'x' to 0x07, 'c' to 0x08, 'v' to 0x09)

    fun AppEmTeste.vista(testId: String): View =
        checkNotNull(naPrincipal { atividade.window.decorView.findViewWithTag<View>(testId) }) { "sem a View $testId" }

    private fun texto(vista: View): String {
        if (vista is TextView) return vista.text.toString()
        val grupo = vista as ViewGroup
        return (0 until grupo.childCount).joinToString("") { texto(grupo.getChildAt(it)) }
    }

    fun AppEmTeste.esperarTela() =
        esperar("a tela do React Native com a lista") {
            val raiz = atividade.window.decorView
            raiz.findViewWithTag<View>("lista")?.canScrollVertically(1) == true && raiz.findViewWithTag<View>("contador")!!.isLaidOut
        }

    private fun AppEmTeste.atalho(letra: Char) = tecla(POSICAO.getValue(letra), letra.toString(), COMANDO)

    /**
     * O campo é do JavaScript: ele responde a cada mudança com o texto, que o React Native regrava, e
     * uma seleção feita antes da resposta se desfaz. A tecla seguinte espera a tela parar.
     */
    private fun AppEmTeste.tecla(
        codigo: Int,
        texto: String,
        modificadoras: Set<Modificadora> = emptySet(),
    ) {
        esperarParada(0)
        Hospedeiro.sintetizarModificadoras(*modificadoras.toTypedArray())
        for (apertada in listOf(true, false)) {
            Hospedeiro.sintetizarTecla(apertada, codigo, texto, modificadoras = modificadoras)
        }
        Hospedeiro.sintetizarModificadoras()
    }

    private fun AppEmTeste.digitacao() {
        val campo = vista("campo") as EditText
        clicar(caixa(campo))
        esperar("o campo com o foco") { campo.isFocused }
        digitar(TEXTO)
        esperar("o texto no campo") { campo.text.toString() == TEXTO }
        tecla(BACKSPACE, "\u007f")
        esperar("a última letra apagada") { campo.text.toString() == TEXTO.dropLast(1) }
        repeat(2) { tecla(SETA_ESQUERDA, "\uf702", setOf(Modificadora.SHIFT)) }
        esperar("duas letras selecionadas") { campo.selectionEnd == TEXTO.length - 3 && campo.selectionStart == TEXTO.length - 1 }
        esperarParada(0)
        digitar("IL")
        esperar("a seleção trocada") { campo.text.toString() == "ação é úIL" }
        println("ok digitação: acentos, apagar, selecionar e trocar a seleção")
    }

    private fun AppEmTeste.areaDeTransferencia() {
        val campo = vista("campo") as EditText
        val area = checkNotNull(Hospedeiro.areaDeTransferencia)
        atalho('a')
        esperar("tudo selecionado") { campo.selectionStart == 0 && campo.selectionEnd == campo.length() }
        atalho('c')
        esperar("o texto do campo na área de transferência") { area.ler() == "ação é úIL" }
        atalho('x')
        esperar("o campo vazio") { campo.length() == 0 }
        atalho('v')
        esperar("o texto recortado de volta") { campo.text.toString() == "ação é úIL" }
        Hospedeiro.sintetizarCopiado("de outro app: ç 🎉")
        clicar(caixa(vista("colar")))
        esperar("o texto de outro app no campo") { campo.text.toString() == "de outro app: ç 🎉" }
        println("ok área de transferência: Cmd+A, Cmd+C, Cmd+X, Cmd+V, e o texto de outro app pelo botão")
        naPrincipal { campo.clearFocus() }
    }

    /** Se o item, que a lista só monta perto da tela, aparece inteiro. */
    private fun itemInteiroNaTela(
        lista: View,
        titulo: String,
    ): Boolean {
        val itens = (lista as ViewGroup).getChildAt(0) as ViewGroup
        val item = (0 until itens.childCount).map(itens::getChildAt).find { texto(it) == titulo } ?: return false
        val visivel = Rect()
        return item.height > 0 && item.getGlobalVisibleRect(visivel) && visivel.height() == item.height
    }

    private fun AppEmTeste.rolagem() {
        val lista = vista("lista")
        val alvo = caixa(lista)
        val ponto = Tela.densidadeDpi / 160.0
        val (x, y) = alvo.exactCenterX() / ponto to alvo.exactCenterY() / ponto

        fun rolarAte(
            fim: () -> Boolean,
            deslocamento: Double,
            trackpad: Boolean,
        ) {
            val limite = SystemClock.uptimeMillis() + AppEmTeste.PRAZO_MS
            while (!naPrincipal(fim)) {
                check(SystemClock.uptimeMillis() < limite) { "a lista não chegou ao fim: ${naPrincipal { lista.scrollY }}" }
                Hospedeiro.sintetizarRolagem(x, y, 0.0, deslocamento, trackpad)
                Thread.sleep(PASSO_MS)
            }
        }
        rolarAte({ itemInteiroNaTela(lista, "Item $ITENS") }, -PASSO_DO_TRACKPAD_PT, trackpad = true)
        esperarParada(0)
        rolarAte({ lista.scrollY == 0 }, LINHAS_DA_RODA, trackpad = false)
        esperarParada(0)
        println("ok rolagem: até o último item pelo trackpad e de volta ao primeiro pela roda")
    }

    private fun AppEmTeste.animacao() {
        val botao = vista("animacao")
        clicar(caixa(botao))
        esperar("a animação ligada") { texto(botao) == "Parar animação" }
        val antes = Hospedeiro.quadrosEntregues()
        Thread.sleep(ANIMACAO_MS)
        val quadros = Hospedeiro.quadrosEntregues() - antes
        check(quadros >= QUADROS_DA_ANIMACAO) { "$quadros quadros em $ANIMACAO_MS ms de animação" }
        clicar(caixa(botao))
        esperar("a animação desligada") { texto(botao) == "Ligar animação" }
        esperarParada(0)
        val parada = Hospedeiro.quadrosEntregues()
        Thread.sleep(PARADA_MS)
        check(Hospedeiro.quadrosEntregues() == parada) { "quadros com a animação desligada" }
        println("ok animação: quadros com ela ligada e nenhum em $PARADA_MS ms com ela desligada")
        System.err
            .println("medida: $quadros quadros em $ANIMACAO_MS ms de animação")
    }

    /**
     * A janela toda coberta, com a animação ligada: os quadros caem para a batida lenta, o
     * temporizador do JavaScript dispara (o atraso, quem confere é o teste, no log), o app não é
     * pausado, e descoberta a janela os quadros voltam ao ritmo da tela e ela mostra o último.
     */
    private fun AppEmTeste.janelaCoberta() {
        val botao = vista("animacao")
        val contador = vista("contador")
        clicar(caixa(botao))
        esperar("a animação ligada") { texto(botao) == "Parar animação" }
        Hospedeiro.sintetizarCoberta(true)
        clicar(caixa(contador))
        esperar("o contador em ${CLIQUES + 1}") { texto(contador) == "Cliques: ${CLIQUES + 1}" }
        val antes = Hospedeiro.quadrosEntregues()
        Thread.sleep(COBERTA_MS)
        val cobertos = Hospedeiro.quadrosEntregues() - antes
        check(cobertos in 1..QUADROS_COBERTA * COBERTA_MS / 1000 + 1) { "$cobertos quadros em $COBERTA_MS ms com a janela coberta" }
        check(naPrincipal { atividade.hasWindowFocus() }) { "o app perdeu o foco ao ser coberto" }

        Hospedeiro.sintetizarCoberta(false)
        val descoberta = Hospedeiro.quadrosEntregues()
        val inicio = SystemClock.uptimeMillis()
        while (Hospedeiro.quadrosEntregues() == descoberta) Thread.sleep(1)
        val volta = SystemClock.uptimeMillis() - inicio
        val visivel = Hospedeiro.quadrosEntregues()
        Thread.sleep(ANIMACAO_MS)
        val quadros = Hospedeiro.quadrosEntregues() - visivel
        check(quadros >= QUADROS_DA_ANIMACAO) { "$quadros quadros em $ANIMACAO_MS ms depois de descoberta" }
        clicar(caixa(botao))
        esperar("a animação desligada") { texto(botao) == "Ligar animação" }
        conferirFoto()
        println("ok janela coberta: batida lenta, sem pausar o app, e o ritmo da tela de volta ao descobrir")
        System.err.println("medida: $cobertos quadros em $COBERTA_MS ms coberta; o primeiro depois de descoberta em $volta ms")
    }

    private const val COBERTA_MS = 3_000L

    /** As batidas por segundo com a janela coberta (crates/host, INTERVALO_COBERTA_NS). */
    private const val QUADROS_COBERTA = 4

    private const val PASSO_MS = 16L

    /** Uma lista mostra a barra de rolagem ao aparecer e a apaga depois de 1,2 s: a foto é sem ela. */
    private const val BARRA_DE_ROLAGEM_MS = 1_500L

    /** No primeiro quadro a barra aparece, com o tamanho que os itens já montados lhe dão. */
    private const val LARGURA_DA_BARRA_DP = 4

    private val primeiroQuadro = PrimeiroQuadroDoReactNative()

    private fun AppEmTeste.roteiro(
        referencias: File,
        saida: File,
    ) {
        val primeiro = primeiroQuadro.esperar()
        esperarTela()
        val barra = caixa(vista("lista")).apply { left = right - LARGURA_DA_BARRA_DP * Tela.densidadeDpi / 160 }
        println(
            "ok primeiro quadro com o React Native, o ${primeiro.numero}º da janela: " +
                TestesDaJanelaNativa.comparar(primeiro.quadro, referencias, "rn-template", saida, ignorada = barra),
        )
        esperarParada(0, BARRA_DE_ROLAGEM_MS)
        println("ok primeira tela: ${TestesDaJanelaNativa.comparar(Hospedeiro.fotografar(), referencias, "rn-template", saida)}")
        Hospedeiro.sintetizarFoco(true)
        esperar("a janela com o foco") { atividade.hasWindowFocus() }
        val contador = vista("contador")
        for (vez in 1..CLIQUES) {
            clicar(caixa(contador))
            esperar("o contador em $vez") { texto(contador) == "Cliques: $vez" }
        }
        println("ok $CLIQUES cliques: \"${naPrincipal { texto(contador) }}\"")
        digitacao()
        areaDeTransferencia()
        rolagem()
        // Antes da animação: o quadrado fica no ângulo em que ela é parada.
        esperarParada(0, BARRA_DE_ROLAGEM_MS)
        println("ok depois de usada: ${TestesDaJanelaNativa.comparar(Hospedeiro.fotografar(), referencias, "rn-template-usado", saida)}")
        animacao()
        janelaCoberta()
        Hospedeiro.sintetizarFechar(sair = false)
        Thread.sleep(Long.MAX_VALUE)
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        AppEmTeste.rodar(File(argumentos[0]), primeiroQuadro::observar) { roteiro(File(argumentos[1]), File(argumentos[2])) }
    }
}
