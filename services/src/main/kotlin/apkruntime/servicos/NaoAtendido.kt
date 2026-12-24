// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.util.Log

/**
 * Método de serviço falso que o Runtime não atende: falha com o nome do serviço e do método, e a
 * falha aparece no log (guardrail do Degrau B).
 */
class MetodoNaoAtendido(
    servico: String,
    metodo: String,
) : UnsupportedOperationException("$servico.$metodo não atendido pelo Runtime")

object NaoAtendido {
    /** O erro do método não atendido, já no log; quem chama o lança. */
    @JvmStatic
    fun falha(
        servico: String,
        metodo: String,
    ): MetodoNaoAtendido {
        val erro = MetodoNaoAtendido(servico, metodo)
        Log.e("ServicoFalso", erro.message, erro)
        return erro
    }
}
