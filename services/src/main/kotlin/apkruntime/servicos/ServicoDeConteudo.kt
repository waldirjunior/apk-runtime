// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.database.IContentObserver
import android.net.Uri
import android.os.IBinder
import apkruntime.servicos.gerado.IContentServiceNaoAtendido

/**
 * O gerente de conteúdo falso (serviço "content", Degrau 1, D1.7), no lugar do ContentService do
 * system_server: guarda quem observa os endereços dos provedores. O único provedor do Runtime é o
 * das configurações do sistema ([ProvedorDeConfiguracoes]), e [mudou] avisa quem observa uma delas;
 * o aviso de mudança de um app (notifyChange) e os demais métodos falham com o nome, pela classe
 * gerada.
 */
class ServicoDeConteudo : IContentServiceNaoAtendido(ChecagemDePermissaoNaoAtendida) {
    private class Observado(
        val uri: Uri,
        val comOsDeDentro: Boolean,
    )

    private val observadores = linkedMapOf<IBinder, MutableList<Observado>>()

    /** Os endereços que cada observador acompanha. */
    @Synchronized
    fun observadores(): Map<IBinder, List<Uri>> = observadores.mapValues { (_, observados) -> observados.map { it.uri } }

    /** O valor do endereço mudou: avisa quem o observa, e quem observa um de fora com os de dentro. */
    fun mudou(uri: Uri) {
        val avisados =
            synchronized(this) {
                observadores
                    .filterValues { observados ->
                        observados.any { it.uri == uri || (it.comOsDeDentro && uri.isPathPrefixMatch(it.uri)) }
                    }.keys
                    .toList()
            }
        avisados.forEach { IContentObserver.Stub.asInterface(it).onChangeEtc(false, arrayOf(uri), 0, USUARIO) }
    }

    @Synchronized
    override fun registerContentObserver(
        uri: Uri,
        notifyForDescendants: Boolean,
        observer: IContentObserver,
        userHandle: Int,
        targetSdkVersion: Int,
    ) {
        observadores.getOrPut(observer.asBinder()) { mutableListOf() } += Observado(uri, notifyForDescendants)
    }

    @Synchronized
    override fun unregisterContentObserver(observer: IContentObserver) {
        observadores -= observer.asBinder()
    }

    companion object {
        const val NOME = "content"
        private const val USUARIO = 0
    }
}
