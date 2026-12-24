// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

/** A chave mestra da Instalação, que o Lançador leu do Keychain antes do sandbox (ADR 0030). */
object ChaveMestra {
    /** Tira a chave da camada de hospedeiro, que deixa de a ter; falha com o motivo se não há. */
    fun tirar(): ByteArray = tirarDoHospedeiro()

    @JvmStatic
    private external fun tirarDoHospedeiro(): ByteArray
}
