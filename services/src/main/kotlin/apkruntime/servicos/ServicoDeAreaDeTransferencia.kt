// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.ClipData
import android.content.ClipDescription
import android.content.IOnPrimaryClipChangedListener
import apkruntime.servicos.gerado.IClipboardNaoAtendido

/** Uma área de transferência só com texto, a do sistema hospedeiro ou uma do processo. */
interface AreaDeTransferencia {
    /** Um número que muda a cada conteúdo novo, posto pelo app ou por outro. */
    fun geracao(): Long

    /** Se o conteúdo tem texto, sem lê-lo. */
    fun temTexto(): Boolean

    /** O texto. O sistema pode perguntar ao usuário se o app pode ler: só quem cola chama. */
    fun ler(): String?

    /** Troca o conteúdo, ou o apaga, e devolve a geração do novo. */
    fun escrever(texto: String?): Long
}

/** A área de transferência do processo sem hospedeiro de janela. */
class AreaDoProcesso : AreaDeTransferencia {
    private var texto: String? = null
    private var geracao = 0L

    override fun geracao(): Long = geracao

    override fun temTexto(): Boolean = texto != null

    override fun ler(): String? = texto

    override fun escrever(texto: String?): Long {
        this.texto = texto
        return ++geracao
    }
}

/**
 * A área de transferência falsa (serviço "clipboard", Degrau 1, D1.7; Degrau 3, D3.7), no lugar do
 * ClipboardService do system_server, sobre a do [sistema] hospedeiro: o que o app copia vai para os
 * outros como texto, e o texto que os outros copiam chega ao app. Enquanto o conteúdo é o que o
 * próprio app copiou, ele o recebe inteiro de volta, com o que não é texto. O conteúdo de outro app só
 * é lido em [getPrimaryClip], que o app chama para colar; as perguntas sobre ele não o leem. Quem ouve
 * é avisado do que o app copia, e não do que os outros copiam. Os demais métodos falham com o nome,
 * pela classe gerada.
 */
class ServicoDeAreaDeTransferencia(
    private val sistema: AreaDeTransferencia,
) : IClipboardNaoAtendido(ChecagemDePermissaoNaoAtendida) {
    /** O que o app copiou, e a geração que o conteúdo do sistema tinha com ele. */
    private var copiado: ClipData? = null
    private var geracao: Long? = null
    private val ouvintes = mutableListOf<IOnPrimaryClipChangedListener>()

    override fun setPrimaryClip(
        clip: ClipData,
        callingPackage: String?,
        attributionTag: String?,
        userId: Int,
        deviceId: Int,
    ) = trocar(clip)

    override fun clearPrimaryClip(
        callingPackage: String?,
        attributionTag: String?,
        userId: Int,
        deviceId: Int,
    ) = trocar(null)

    private fun trocar(novo: ClipData?) {
        val avisar =
            synchronized(this) {
                copiado = novo
                geracao = sistema.escrever(novo?.let(::textoDe))
                ouvintes.toList()
            }
        avisar.forEach { it.dispatchPrimaryClipChanged() }
    }

    /** Os textos dos itens, um por linha, como o TextView os cola; nulo se nenhum item tem texto. */
    private fun textoDe(clip: ClipData): String? =
        (0 until clip.itemCount)
            .mapNotNull { clip.getItemAt(it).text }
            .takeIf { it.isNotEmpty() }
            ?.joinToString("\n")

    private fun doApp(): Boolean = geracao == sistema.geracao()

    @Synchronized
    override fun getPrimaryClip(
        pkg: String?,
        attributionTag: String?,
        userId: Int,
        deviceId: Int,
    ): ClipData? = if (doApp()) copiado else sistema.ler()?.let { ClipData(descricaoDeFora(), ClipData.Item(it)) }

    @Synchronized
    override fun getPrimaryClipDescription(
        callingPackage: String?,
        attributionTag: String?,
        userId: Int,
        deviceId: Int,
    ): ClipDescription? = if (doApp()) copiado?.description else descricaoDeFora().takeIf { sistema.temTexto() }

    private fun descricaoDeFora() = ClipDescription(null, arrayOf(ClipDescription.MIMETYPE_TEXT_PLAIN))

    @Synchronized
    override fun hasPrimaryClip(
        callingPackage: String?,
        attributionTag: String?,
        userId: Int,
        deviceId: Int,
    ): Boolean = if (doApp()) copiado != null else sistema.temTexto()

    @Synchronized
    override fun hasClipboardText(
        callingPackage: String?,
        attributionTag: String?,
        userId: Int,
        deviceId: Int,
    ): Boolean =
        if (doApp()) {
            copiado
                ?.takeIf { it.itemCount > 0 }
                ?.getItemAt(0)
                ?.text
                .isNullOrEmpty()
                .not()
        } else {
            sistema.temTexto()
        }

    @Synchronized
    override fun addPrimaryClipChangedListener(
        listener: IOnPrimaryClipChangedListener,
        callingPackage: String?,
        attributionTag: String?,
        userId: Int,
        deviceId: Int,
    ) {
        ouvintes += listener
    }

    @Synchronized
    override fun removePrimaryClipChangedListener(
        listener: IOnPrimaryClipChangedListener,
        callingPackage: String?,
        attributionTag: String?,
        userId: Int,
        deviceId: Int,
    ) {
        ouvintes.removeAll { it.asBinder() == listener.asBinder() }
    }

    companion object {
        const val NOME = "clipboard"
    }
}
