// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.graphics.Bitmap
import android.graphics.Rect
import android.view.InputChannel
import android.view.KeyEvent
import android.view.SurfaceControl
import kotlin.math.roundToLong

/**
 * O hospedeiro da janela do processo (Degrau 1, ADR 0014), da camada de hospedeiro do Runtime:
 * a tela que o app vê, a janela nativa com o título e o ícone do app e os quadros entregues a
 * ela. As janelas do app ficam todas dentro dela ([arrumar], ADR 0015). Existe quando o processo do app é o `processo-do-app` (com janela nativa ou sem janela, para
 * os testes); com o `dalvikvm` dos Degraus 0 e B, [tela] é nula, e a janela do app fica sem
 * superfície. O que a janela recebe do sistema vem pela fila de eventos do hospedeiro
 * (glue/jni/receptor_de_entrada.cpp), na ordem: a entrada chega ao receptor da janela, e o resto, ao
 * [Ouvinte]. As entradas sintéticas daqui são para os testes. Os nativos são da cola de JNI
 * (glue/jni/hospedeiro.cpp).
 */
object Hospedeiro {
    init {
        System.loadLibrary("android_runtime")
    }

    /**
     * A área de conteúdo da janela em pixels, a densidade, o período do quadro do display e se a aparência
     * do sistema hospedeiro é a escura.
     */
    data class TelaDaJanela(
        val larguraPx: Int,
        val alturaPx: Int,
        val densidadeDpi: Int,
        val periodoNs: Long,
        val escura: Boolean = false,
    )

    /** A tela da janela agora, ou nula se o processo não tem hospedeiro. */
    val tela: TelaDaJanela?
        get() = nativeTela()?.let { TelaDaJanela(it[0].toInt(), it[1].toInt(), it[2].toInt(), it[3], it[4] != 0L) }

    /** Quem trata, na thread de interface, o que a janela recebe do sistema e não é entrada. */
    interface Ouvinte {
        /** A janela mudou de tamanho ou de escala, ou o sistema mudou de aparência: [tela] já é a nova. */
        fun telaMudou()

        /**
         * O texto que o teclado do sistema produziu, já composto: a letra com o acento. Devolve nulo
         * se o entregou ao app, ou as teclas em que ele deve chegar à janela.
         */
        fun texto(texto: String): Array<KeyEvent>?

        /**
         * O usuário fechou a janela, saiu do app ou encerrou a sessão. O processo que não termina em
         * 3 s é encerrado pela camada de hospedeiro.
         */
        fun fechar()
    }

    fun ouvir(ouvinte: Ouvinte) = nativeOuvir(ouvinte)

    /** A cor, em ARGB, do que a janela mostra onde ainda não há quadro. */
    fun definirFundo(argb: Int) = nativeDefinirFundo(argb)

    /** Abre a janela com o título e o ícone (PNG); ela aparece com o primeiro quadro. */
    fun abrirJanela(
        titulo: String,
        iconePng: ByteArray?,
    ) = nativeAbrirJanela(titulo, iconePng)

    /**
     * Uma janela do app por cima da de baixo, que ocupa a tela: a camada em que ela desenha, o lugar
     * da camada na tela e quanto o que está abaixo dela escurece, de 0 a 1.
     */
    class CamadaFilha(
        val camada: SurfaceControl,
        val lugar: Rect,
        val escurecer: Float,
    )

    /**
     * Uma janela do app como a entrada a vê: o canal, a área, cujo canto é a origem das coordenadas
     * dela, e onde ela recebe toque. A modal toma também o toque fora dela, que não chega às de baixo;
     * a avisada de fora só fica sabendo dele.
     */
    class JanelaNaEntrada(
        val canal: InputChannel,
        val area: Rect,
        val tocaveis: List<Rect>,
        val modal: Boolean,
        val avisadaDeFora: Boolean,
        val focavel: Boolean,
    )

    /** O número da camada na camada de hospedeiro, com que a página de um WebView diz em que janela está. */
    fun identificador(camada: SurfaceControl): Long = nativeIdDaCamada(camada)

    /** As janelas do app que estão na tela, da de baixo à de cima; o foco vai à mais alta que o aceita. */
    fun arrumar(
        base: SurfaceControl?,
        filhas: List<CamadaFilha>,
        janelas: List<JanelaNaEntrada>,
    ) = nativeArrumar(
        base?.let(::nativeIdDaCamada) ?: 0,
        filhas
            .flatMap {
                with(it.lugar) { numeros(left, top, width(), height()) }
                    .let { lugar -> listOf(nativeIdDaCamada(it.camada)) + lugar + (it.escurecer * MILESIMOS).roundToLong() }
            }.toLongArray(),
        janelas
            .flatMap {
                listOf(nativeIdDoCanal(it.canal)) + numeros(it.area) +
                    listOf(it.modal, it.avisadaDeFora, it.focavel).map { sim -> if (sim) 1L else 0L } +
                    it.tocaveis.size.toLong() + it.tocaveis.flatMap(::numeros)
            }.toLongArray(),
    )

    private fun numeros(area: Rect): List<Long> = with(area) { numeros(left, top, right, bottom) }

    private fun numeros(vararg valores: Int): List<Long> = valores.map(Int::toLong)

    private const val MILESIMOS = 1000

    /**
     * A área de transferência do sistema hospedeiro, ou nula sem hospedeiro. Nos testes, uma com nome
     * próprio, que não é a do usuário.
     */
    val areaDeTransferencia: AreaDeTransferencia?
        get() = AreaDoSistema.takeIf { tela != null }

    private object AreaDoSistema : AreaDeTransferencia {
        override fun geracao(): Long = nativeAreaGeracao()

        override fun temTexto(): Boolean = nativeAreaTemTexto()

        override fun ler(): String? = nativeAreaLer()?.toString(Charsets.UTF_8)

        override fun escrever(texto: String?): Long = nativeAreaEscrever(texto?.toByteArray(Charsets.UTF_8))
    }

    /**
     * Manda o endereço ao navegador do Mac, se a janela tem o foco e o usuário acabou de agir nela. Num
     * teste, ele só fica em [ultimoEndereco].
     */
    fun abrirEndereco(endereco: String): NavegadorDoMac.Abertura {
        if (tela == null) return NavegadorDoMac.Abertura.SEM_NAVEGADOR
        return NavegadorDoMac.Abertura.entries[nativeAbrirEndereco(endereco.toByteArray(Charsets.UTF_8))]
    }

    /** O último endereço mandado ao navegador, para os testes. */
    fun ultimoEndereco(): String = nativeUltimoEndereco()

    /** Um texto que outro app copiou, na área de transferência dos testes. */
    fun sintetizarCopiado(texto: String) = nativeSintetizarCopiado(texto)

    /** O título, o ícone e a visibilidade da janela, lidos dela. */
    fun descreverJanela(): String = nativeDescreverJanela()

    /** Quantos quadros foram entregues à janela desde o início do processo. */
    fun quadrosEntregues(): Long = nativeQuadrosEntregues()

    /** Quantos pixels o app repintou nesses quadros, com o que cada buffer tinha perdido, fora os das páginas. */
    fun pixelsRepintados(): Long = nativePixelsRepintados()

    /**
     * O último quadro da janela de baixo do app, lido do buffer que a janela mostra, ou nulo se nenhum
     * foi entregue.
     */
    fun ultimoQuadro(): Bitmap? = imagem(::nativeUltimoQuadro)

    /** O que a janela mostra agora, com todas as do app, e o fundo dela onde não há quadro. */
    fun fotografar(): Bitmap = checkNotNull(imagem(::nativeFotografar))

    private fun imagem(ler: (IntArray) -> IntArray?): Bitmap? {
        val tamanho = IntArray(2)
        val pixels = ler(tamanho) ?: return null
        return Bitmap.createBitmap(pixels, tamanho[0], tamanho[1], Bitmap.Config.ARGB_8888)
    }

    /** O que o botão esquerdo do mouse faz, com os valores de HOST_BOTAO_*. */
    enum class AcaoDoBotao { APERTA, ARRASTA, SOLTA }

    /**
     * O botão esquerdo do mouse feito pelo processo, pelo caminho da entrada do sistema a partir da
     * janela, na posição em pontos (dp) a partir do canto superior esquerdo da área de conteúdo.
     */
    fun sintetizarBotao(
        acao: AcaoDoBotao,
        xPt: Double,
        yPt: Double,
    ) = nativeSintetizarBotao(acao.ordinal, xPt, yPt)

    /**
     * A roda do mouse, com quanto o conteúdo anda em linhas, ou o trackpad, em pontos, feitos pelo
     * processo na posição em pontos (dp) a partir do canto superior esquerdo da área de conteúdo.
     */
    fun sintetizarRolagem(
        xPt: Double,
        yPt: Double,
        direita: Double,
        baixo: Double,
        trackpad: Boolean,
    ) = nativeSintetizarRolagem(xPt, yPt, direita, baixo, trackpad)

    /** O ganho ou a perda do foco do teclado feito pelo processo, sem mexer no foco do sistema. */
    fun sintetizarFoco(foco: Boolean) = nativeSintetizarFoco(foco)

    /** A borda da janela arrastada pelo processo até o tamanho, em pontos (dp). */
    fun sintetizarTamanho(
        larguraPt: Double,
        alturaPt: Double,
    ) = nativeSintetizarTamanho(larguraPt, alturaPt)

    /**
     * A janela levada pelo processo a uma tela com outra escala; antes de ela abrir, a tela anunciada
     * ao app com outra escala que a da tela em que ela vai abrir.
     */
    fun sintetizarEscala(escala: Double) = nativeSintetizarEscala(escala)

    /** Antes de a janela abrir: o monitor em que ela vai abrir passado pelo processo a outra escala. */
    fun sintetizarEscalaDoMonitor(escala: Double) = nativeSintetizarEscalaDoMonitor(escala)

    /**
     * O sistema passado à aparência escura ou à clara; antes de a janela abrir, a anunciada ao app. Só este
     * processo muda, e só numa janela de teste.
     */
    fun sintetizarEscura(escura: Boolean) = nativeSintetizarEscura(escura)

    /** A janela toda coberta por outras ou minimizada, ou de volta à vista, feita pelo processo. */
    fun sintetizarCoberta(coberta: Boolean) = nativeSintetizarCoberta(coberta)

    /** As teclas modificadoras, com os valores de HOST_MODIFICADORA_*. */
    enum class Modificadora { SHIFT, CTRL, ALT, COMANDO }

    /**
     * Uma tecla apertada ou solta pelo processo: o código virtual do macOS, o texto que ela dá com e
     * sem as modificadoras, e as modificadoras.
     */
    fun sintetizarTecla(
        apertada: Boolean,
        codigoDoMacos: Int,
        texto: String,
        semModificadoras: String = texto,
        modificadoras: Set<Modificadora> = emptySet(),
    ) = nativeSintetizarTecla(
        apertada,
        codigoDoMacos,
        texto,
        semModificadoras,
        modificadoras.sumOf { 1 shl it.ordinal },
    )

    /** As modificadoras que ficam apertadas depois de o processo apertar ou soltar uma delas. */
    fun sintetizarModificadoras(vararg apertadas: Modificadora) = nativeSintetizarModificadoras(apertadas.sumOf { 1 shl it.ordinal })

    /** Texto pronto entregue pelo processo, como o do painel de emoji do sistema. */
    fun sintetizarTexto(texto: String) = nativeSintetizarTexto(texto)

    /** O fim do app pedido pelo processo: pelo botão de fechar da janela ou por sair do app. */
    fun sintetizarFechar(sair: Boolean) = nativeSintetizarFechar(sair)

    /** O sistema manda sair: o fim da sessão, o desligamento do computador ou o Encerrar do Dock. */
    fun sintetizarFimDaSessao() = nativeSintetizarFimDaSessao()

    /** O usuário abre o app de novo com este processo ainda vivo. */
    fun sintetizarReabrir() = nativeSintetizarReabrir()

    /** A thread principal do processo, que é a do motor das páginas, para de vez. */
    fun sintetizarPrincipalParada() = nativeSintetizarPrincipalParada()

    @JvmStatic private external fun nativeIdDaCamada(camada: SurfaceControl): Long

    @JvmStatic private external fun nativeIdDoCanal(canal: InputChannel): Long

    @JvmStatic private external fun nativeArrumar(
        base: Long,
        filhas: LongArray,
        janelas: LongArray,
    )

    @JvmStatic private external fun nativeAbrirEndereco(endereco: ByteArray): Int

    @JvmStatic private external fun nativeUltimoEndereco(): String

    @JvmStatic private external fun nativeAreaGeracao(): Long

    @JvmStatic private external fun nativeAreaTemTexto(): Boolean

    /** O texto em UTF-8, ou nulo. */
    @JvmStatic private external fun nativeAreaLer(): ByteArray?

    @JvmStatic private external fun nativeAreaEscrever(texto: ByteArray?): Long

    @JvmStatic private external fun nativeSintetizarCopiado(texto: String)

    @JvmStatic private external fun nativeSintetizarFechar(sair: Boolean)

    @JvmStatic private external fun nativeSintetizarFimDaSessao()

    @JvmStatic private external fun nativeSintetizarReabrir()

    @JvmStatic private external fun nativeSintetizarPrincipalParada()

    @JvmStatic private external fun nativeOuvir(ouvinte: Ouvinte)

    @JvmStatic private external fun nativeSintetizarTecla(
        apertada: Boolean,
        codigoDoMacos: Int,
        texto: String,
        semModificadoras: String,
        modificadoras: Int,
    )

    @JvmStatic private external fun nativeSintetizarModificadoras(modificadoras: Int)

    @JvmStatic private external fun nativeSintetizarTexto(texto: String)

    @JvmStatic private external fun nativeDefinirFundo(argb: Int)

    @JvmStatic private external fun nativeSintetizarTamanho(
        larguraPt: Double,
        alturaPt: Double,
    )

    @JvmStatic private external fun nativeSintetizarCoberta(coberta: Boolean)

    @JvmStatic private external fun nativeSintetizarEscura(escura: Boolean)

    @JvmStatic private external fun nativeSintetizarEscala(escala: Double)

    @JvmStatic private external fun nativeSintetizarEscalaDoMonitor(escala: Double)

    @JvmStatic private external fun nativeSintetizarBotao(
        acao: Int,
        xPt: Double,
        yPt: Double,
    )

    @JvmStatic private external fun nativeSintetizarRolagem(
        xPt: Double,
        yPt: Double,
        direita: Double,
        baixo: Double,
        trackpad: Boolean,
    )

    @JvmStatic private external fun nativeSintetizarFoco(foco: Boolean)

    @JvmStatic private external fun nativeTela(): LongArray?

    @JvmStatic private external fun nativeAbrirJanela(
        titulo: String,
        iconePng: ByteArray?,
    )

    @JvmStatic private external fun nativeDescreverJanela(): String

    @JvmStatic private external fun nativeQuadrosEntregues(): Long

    @JvmStatic private external fun nativePixelsRepintados(): Long

    /** Os pixels em ARGB, com a largura e a altura em [tamanho]; nulo sem quadro. */
    @JvmStatic private external fun nativeUltimoQuadro(tamanho: IntArray): IntArray?

    @JvmStatic private external fun nativeFotografar(tamanho: IntArray): IntArray?
}
