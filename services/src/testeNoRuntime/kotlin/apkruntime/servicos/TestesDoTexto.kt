// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.ClipboardManager
import android.graphics.Bitmap
import android.graphics.Rect
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.Window
import android.widget.EditText
import apkruntime.servicos.Hospedeiro.Modificadora
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList

/**
 * Teste do teclado (Degrau 1, D1.7), dentro do Runtime, com o hospedeiro de janela. As teclas são
 * feitas pelo próprio processo: sem janela, na fila de eventos do hospedeiro; com a janela nativa,
 * como NSEvent entregue à janela, que o sistema de entrada de texto do macOS transforma em texto.
 * Confere: o texto com acentos no campo, sem nenhuma letra chegar também como tecla; Backspace,
 * setas, Enter, Tab e Esc como KeyEvent; Ctrl+A, Ctrl+C e Ctrl+V no campo; sem editor com o foco, a
 * letra como KeyEvent com o caractere; e, com o campo focado e nada mudando, só o cursor piscando:
 * no máximo dois quadros por segundo, com só a área dele redesenhada.
 *
 * Argumentos: o APK da Instalação, os segundos com o campo focado e, com a janela nativa, uma tecla
 * morta do layout em uso: o código virtual dela, as modificadoras e o texto que ela dá com a tecla de
 * código 0.
 */
object TestesDoTexto {
    private const val TEXTO = "ação é útil"
    private const val TROCAS = 5
    private const val EMOJI = "\ud83d\udc4d\ud83c\udffd"

    /** O código virtual da tecla no macOS, que só importa para as que não produzem texto. */
    private enum class Tecla(
        val codigo: Int,
        val texto: String,
    ) {
        BACKSPACE(0x33, "\u007f"),
        ESQUERDA(0x7b, "\uf702"),
        DIREITA(0x7c, "\uf703"),
        ENTER(0x24, "\r"),
        TAB(0x30, "\t"),
        ESC(0x35, "\u001b"),
    }

    private val TECLAS_DE_COMANDO =
        listOf(
            Tecla.ENTER to KeyEvent.KEYCODE_ENTER,
            Tecla.TAB to KeyEvent.KEYCODE_TAB,
            Tecla.ESQUERDA to KeyEvent.KEYCODE_DPAD_LEFT,
            Tecla.BACKSPACE to KeyEvent.KEYCODE_DEL,
        )

    private val teclas = CopyOnWriteArrayList<KeyEvent>()

    /** O que fazer na descida de uma tecla, antes de o app a tratar. */
    private var aoDescer: () -> Unit = {}

    private fun digitar(tecla: Tecla) {
        Hospedeiro.sintetizarTecla(true, tecla.codigo, tecla.texto)
        Hospedeiro.sintetizarTecla(false, tecla.codigo, tecla.texto)
    }

    private fun atalho(letra: Char) {
        val comCtrl = (letra.code - 'a'.code + 1).toChar().toString()
        for (apertada in listOf(true, false)) {
            Hospedeiro.sintetizarTecla(apertada, CODIGOS.getValue(letra), comCtrl, letra.toString(), setOf(Modificadora.CTRL))
        }
    }

    /** O código virtual do macOS de algumas letras, no teclado americano. */
    private val CODIGOS = mapOf('a' to 0x00, 'c' to 0x08, 'v' to 0x09, 'x' to 0x07)

    private fun apertadas() = teclas.filter { it.action == KeyEvent.ACTION_DOWN }.map { KeyEvent.keyCodeToString(it.keyCode) }

    private fun AppEmTeste.esperarTexto(
        campo: EditText,
        esperado: String,
    ) = try {
        esperar("o campo com \"$esperado\"") { campo.text.toString() == esperado }
    } catch (e: IllegalStateException) {
        throw IllegalStateException("${e.message}; o campo tem \"${naPrincipal { campo.text }}\", teclas: ${apertadas()}", e)
    }

    private fun AppEmTeste.conferirEdicao(campo: EditText) {
        digitar(TEXTO)
        esperarTexto(campo, TEXTO)
        check(teclas.isEmpty()) { "letras do texto chegaram também como teclas: ${apertadas()}" }
        println("ok texto no campo: \"$TEXTO\", sem nenhuma tecla junto")

        digitar(Tecla.BACKSPACE)
        esperarTexto(campo, TEXTO.dropLast(1))
        repeat(3) { digitar(Tecla.ESQUERDA) }
        digitar("não ")
        esperarTexto(campo, "ação é não úti")
        digitar(Tecla.DIREITA)
        digitar("x")
        esperarTexto(campo, "ação é não úxti")
        check(apertadas() == listOf("KEYCODE_DEL") + List(3) { "KEYCODE_DPAD_LEFT" } + "KEYCODE_DPAD_RIGHT") { "${apertadas()}" }
        println("ok Backspace e setas: teclas para o app, com o cursor e o texto no lugar")

        teclas.clear()
        atalho('a')
        atalho('c')
        digitar(Tecla.DIREITA)
        atalho('v')
        esperarTexto(campo, "ação é não úxtiação é não úxti")
        val comCtrl = teclas.filter { it.isCtrlPressed && it.action == KeyEvent.ACTION_DOWN }.map { KeyEvent.keyCodeToString(it.keyCode) }
        check(comCtrl == listOf("KEYCODE_A", "KEYCODE_C", "KEYCODE_V")) { "$comCtrl" }
        println("ok Ctrl+A, Ctrl+C e Ctrl+V: o texto do campo copiado e colado")

        teclas.clear()
        digitar(Tecla.ESC)
        digitar(Tecla.ENTER)
        esperar("Esc e Enter") { teclas.size >= 4 }
        check(apertadas() == listOf("KEYCODE_ESCAPE", "KEYCODE_ENTER")) { "${apertadas()}" }
        println("ok Esc e Enter: teclas para o app")
    }

    /** O Shift chega ao app também como tecla: é por ela que o campo sabe que as setas selecionam. */
    private fun AppEmTeste.conferirSelecao(campo: EditText) {
        naPrincipal { campo.setText("seleção") }
        focarOCampo(campo)
        naPrincipal { campo.setSelection(campo.length()) }
        Hospedeiro.sintetizarModificadoras(Modificadora.SHIFT)
        repeat(3) {
            for (apertada in listOf(true, false)) {
                Hospedeiro.sintetizarTecla(apertada, Tecla.ESQUERDA.codigo, "\uf702", modificadoras = setOf(Modificadora.SHIFT))
            }
        }
        Hospedeiro.sintetizarModificadoras()
        esperar("três letras selecionadas") { campo.selectionStart == 7 && campo.selectionEnd == 4 }
        digitar("ta")
        esperarTexto(campo, "seleta")
        // O próximo clique no campo, antes disso, seria a segunda metade de um toque duplo.
        esperarParada(0)
        println("ok Shift e setas: selecionam, e o texto digitado toma o lugar da seleção")
    }

    /**
     * O mesmo atalho duas vezes: com o Ctrl solto antes da letra, e com o Comando, cuja letra o macOS
     * não avisa que foi solta. Se a letra ficasse presa, a segunda vez chegaria como repetição, que o
     * Android não trata como atalho.
     */
    private fun AppEmTeste.conferirAtalhoRepetido(campo: EditText) {
        val area = atividade.getSystemService(ClipboardManager::class.java)
        naPrincipal { campo.setText("") }
        focarOCampo(campo)
        for (palavra in listOf("um", "dois")) {
            naPrincipal {
                campo.setText(palavra)
                campo.selectAll()
            }
            Hospedeiro.sintetizarTecla(true, CODIGOS.getValue('c'), "\u0003", "c", setOf(Modificadora.CTRL))
            Hospedeiro.sintetizarModificadoras()
            Hospedeiro.sintetizarTecla(false, CODIGOS.getValue('c'), "c")
            esperar("\"$palavra\" copiado") {
                area.primaryClip
                    ?.getItemAt(0)
                    ?.text
                    ?.toString() == palavra
            }
        }
        teclas.clear()
        repeat(2) {
            Hospedeiro.sintetizarModificadoras(Modificadora.COMANDO)
            Hospedeiro.sintetizarTecla(true, CODIGOS.getValue('x'), "x", "x", setOf(Modificadora.COMANDO))
            Hospedeiro.sintetizarModificadoras()
        }
        esperar("as descidas do atalho com Comando") { teclas.count { it.action == KeyEvent.ACTION_DOWN } == 2 }
        val vistas = teclas.map { Triple(it.action, it.keyCode, it.repeatCount) }
        val vez = listOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP).map { Triple(it, KeyEvent.KEYCODE_X, 0) }
        check(vistas == vez + vez) { "$vistas" }
        println("ok o mesmo atalho duas vezes: a letra é solta mesmo sem o aviso da soltura")
    }

    /** O texto que não vem do teclado, como o do painel de emoji do sistema. */
    private fun AppEmTeste.conferirTextoPronto(campo: EditText) {
        naPrincipal { campo.setText("") }
        esperarParada(0)
        teclas.clear()
        Hospedeiro.sintetizarTexto(EMOJI)
        esperarTexto(campo, EMOJI)
        check(teclas.isEmpty()) { "o texto pronto chegou também como teclas: ${apertadas()}" }
        println("ok texto pronto, como o do painel de emoji: $EMOJI no campo")
    }

    /**
     * O que se digita logo depois de o app trocar o texto do campo, como um app de mensagens que o
     * limpa ao enviar: a conexão do campo está sendo trocada, e nada se perde.
     */
    private fun AppEmTeste.conferirTextoNaTroca(campo: EditText) {
        for (vez in 1..TROCAS) {
            naPrincipal {
                campo.setText("")
                digitar("é")
                Hospedeiro.sintetizarTexto(EMOJI)
                digitar("ã")
            }
            esperarTexto(campo, "é${EMOJI}ã")
        }
        println("ok texto digitado logo depois de o app limpar o campo: nada se perde, em $TROCAS vezes")
    }

    /**
     * Uma tecla que não é letra com a tecla morta à espera: o acento sozinho é confirmado, e a tecla
     * chega ao app depois dele; o Backspace apaga só o acento.
     */
    private fun AppEmTeste.conferirTeclaMortaETecla(
        campo: EditText,
        codigo: Int,
        apertadas: Set<Modificadora>,
    ) {
        for ((tecla, doAndroid) in TECLAS_DE_COMANDO) {
            naPrincipal { campo.setText("") }
            focarOCampo(campo)
            teclas.clear()
            var noCampo = ""
            aoDescer = { noCampo = campo.text.toString() }
            for ((posicao, com) in listOf(codigo to apertadas, tecla.codigo to emptySet())) {
                Hospedeiro.sintetizarTecla(true, posicao, "", modificadoras = com)
                Hospedeiro.sintetizarTecla(false, posicao, "", modificadoras = com)
            }
            esperar("$tecla depois da tecla morta") { teclas.size == 2 }
            aoDescer = {}
            check(teclas.map { it.action to it.keyCode } == listOf(KeyEvent.ACTION_DOWN to doAndroid, KeyEvent.ACTION_UP to doAndroid)) {
                "$teclas"
            }
            check(noCampo.length == 1) { "$tecla chegou com \"$noCampo\" no campo" }
        }
        println("ok tecla morta e Enter, Tab, seta ou Backspace: o acento no campo, e depois a tecla")
    }

    /** A tecla morta e a letra, só pela posição: quem compõe o acento é o sistema de texto do macOS. */
    private fun AppEmTeste.conferirTeclaMorta(
        campo: EditText,
        codigo: Int,
        apertadas: Set<Modificadora>,
        composto: String,
    ) {
        naPrincipal { campo.setText("") }
        focarOCampo(campo)
        teclas.clear()
        for ((tecla, com) in listOf(codigo to apertadas, 0 to emptySet())) {
            Hospedeiro.sintetizarTecla(true, tecla, "", modificadoras = com)
            Hospedeiro.sintetizarTecla(false, tecla, "", modificadoras = com)
        }
        esperarTexto(campo, composto)
        check(teclas.isEmpty()) { "a composição chegou também como teclas: ${apertadas()}" }
        println("ok tecla morta e letra: $composto")
    }

    private fun AppEmTeste.conferirCursor(
        campo: EditText,
        segundos: Int,
    ) {
        // O Enter num campo de uma linha leva o foco à View seguinte. Vazio, sem a alça do cursor, que é
        // outra janela.
        naPrincipal { campo.setText("") }
        focarOCampo(campo)
        Thread.sleep(ANIMACAO_DO_FOCO_MS)
        println("cursor: início")
        val inicio = Hospedeiro.quadrosEntregues()
        Thread.sleep(segundos * 1000L)
        val quadros = Hospedeiro.quadrosEntregues() - inicio
        println("cursor: fim")
        check(quadros in segundos..2L * segundos + 1) { "$quadros quadros em $segundos s com o cursor piscando" }

        val area = caixa(campo)
        val redesenhada = Rect()
        repeat(PISCADAS_CONFERIDAS) {
            val antes = Hospedeiro.ultimoQuadro()!!
            val visto = Hospedeiro.quadrosEntregues()
            while (Hospedeiro.quadrosEntregues() == visto) Thread.sleep(INTERVALO_DO_CURSOR_MS)
            redesenhada.union(diferenca(antes, Hospedeiro.ultimoQuadro()!!))
        }
        check(!redesenhada.isEmpty && area.contains(redesenhada) && redesenhada.width() <= LARGURA_DO_CURSOR_DP * Tela.densidadeDpi / 160) {
            "área que mudou: $redesenhada, com o campo em $area"
        }
        println("ok campo focado e parado: só o cursor muda, em até dois quadros por segundo")
        println("medida: cursor piscando: $quadros quadros em $segundos s, área de ${redesenhada.width()}x${redesenhada.height()} pixels")
    }

    /** O menor retângulo com todos os pixels que mudaram de um quadro para o outro. */
    private fun diferenca(
        antes: Bitmap,
        depois: Bitmap,
    ): Rect {
        val largura = antes.width
        val (a, d) =
            listOf(antes, depois).map { q ->
                IntArray(largura * q.height).also { q.getPixels(it, 0, largura, 0, 0, largura, q.height) }
            }
        val mudou = Rect()
        for (i in a.indices) {
            if (a[i] != d[i]) mudou.union(i % largura, i / largura, i % largura + 1, i / largura + 1)
        }
        return mudou
    }

    /**
     * Um clique no campo, esperado até o fim. Com o foco já no campo, o foco não diz que o clique
     * terminou, e o soltar do botão que chega depois põe o cursor no ponto do clique e desfaz a seleção
     * que o teste fizer.
     */
    private fun AppEmTeste.focarOCampo(campo: EditText) {
        var soltou = false
        naPrincipal {
            campo.setOnTouchListener { _, evento ->
                if (evento.actionMasked == MotionEvent.ACTION_UP) soltou = true
                false
            }
        }
        clicar(caixa(campo))
        // A condição roda noutra mensagem da thread de interface: o campo já tratou o soltar por inteiro.
        esperar("o clique terminado, com o foco no campo") { soltou && campo.isFocused }
        naPrincipal { campo.setOnTouchListener(null) }
    }

    private fun AppEmTeste.conferirSemEditor() {
        teclas.clear()
        naPrincipal {
            layout.getChildAt(1).isFocusableInTouchMode = true
            check(layout.getChildAt(1).requestFocus())
        }
        digitar("x")
        digitar("É")
        esperar("as teclas das letras") { teclas.size >= 3 }
        val (aperta, solta, comAcento) = teclas
        check(aperta.keyCode == KeyEvent.KEYCODE_X && aperta.unicodeChar == 'x'.code && solta.action == KeyEvent.ACTION_UP) { "$teclas" }
        @Suppress("DEPRECATION")
        check(comAcento.action == KeyEvent.ACTION_MULTIPLE && comAcento.characters == "É") { "$comAcento" }
        println("ok sem editor com o foco: a letra chega como KeyEvent, com o caractere")
    }

    private fun AppEmTeste.roteiro(
        segundosDoCursor: Int,
        teclaMorta: List<String>,
    ) {
        val campo = naPrincipal { layout.getChildAt(2) as EditText }
        naPrincipal {
            val doApp = atividade.window.callback
            atividade.window.callback =
                object : Window.Callback by doApp {
                    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
                        if (event.action == KeyEvent.ACTION_DOWN) aoDescer()
                        teclas += KeyEvent(event)
                        return doApp.dispatchKeyEvent(event)
                    }
                }
        }
        Hospedeiro.sintetizarFoco(true)
        esperar("a janela com o foco") { atividade.hasWindowFocus() }
        focarOCampo(campo)
        println("ok clique no campo: o campo com o foco")
        conferirEdicao(campo)
        conferirSelecao(campo)
        conferirAtalhoRepetido(campo)
        conferirTextoPronto(campo)
        conferirTextoNaTroca(campo)
        if (teclaMorta.isNotEmpty()) {
            val (codigo, modificadoras) = teclaMorta.take(2).map(String::toInt)
            val apertadas = Modificadora.entries.filter { modificadoras and (1 shl it.ordinal) != 0 }.toSet()
            conferirTeclaMorta(campo, codigo, apertadas, teclaMorta[2])
            conferirTeclaMortaETecla(campo, codigo, apertadas)
        }
        conferirCursor(campo, segundosDoCursor)
        conferirSemEditor()
    }

    private const val INTERVALO_DO_CURSOR_MS = 20L
    private const val PISCADAS_CONFERIDAS = 3
    private const val ANIMACAO_DO_FOCO_MS = 1_000L

    /** A largura do cursor do tema, com folga para o antisserrilhado, em dp. */
    private const val LARGURA_DO_CURSOR_DP = 4

    @JvmStatic
    fun main(argumentos: Array<String>) {
        AppEmTeste.rodar(File(argumentos[0])) { roteiro(argumentos[1].toInt(), argumentos.drop(2)) }
    }
}
