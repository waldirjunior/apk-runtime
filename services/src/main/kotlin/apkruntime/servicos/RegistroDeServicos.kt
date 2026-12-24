// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.os.IBinder
import android.os.Service
import android.os.ServiceWithMetadata
import android.util.Log
import apkruntime.servicos.gerado.IServiceManagerNaoAtendido
import java.util.concurrent.ConcurrentHashMap

/**
 * O registro de serviços do processo (Degrau B, B.3; ADR 0010), no lugar do servicemanager do
 * Android: o framework chega a ele pelo objeto de contexto do binder, que o libandroid_runtime do
 * Runtime devolve depois de [instalar], e cada gerente obtém o serviço como objeto local, sem
 * binder entre processos.
 */
class RegistroDeServicos private constructor() : IServiceManagerNaoAtendido() {
    private val servicos = ConcurrentHashMap<String, IBinder>()

    /** Registra o serviço com o nome; um nome só tem um serviço. */
    fun registrar(
        nome: String,
        servico: IBinder,
    ) {
        check(servicos.putIfAbsent(nome, servico) == null) { "serviço já registrado: $nome" }
    }

    /** O serviço registrado com o nome; falha com o nome quando não há. */
    fun obter(nome: String): IBinder = servicos[nome] ?: throw ServicoAusente(nome)

    private fun procurar(nome: String): IBinder? =
        servicos[nome].also {
            if (it == null) Log.w(TAG, "serviço pedido e não registrado: $nome")
        }

    @Deprecated("Como no IServiceManager do Android: use getService2.")
    override fun getService(name: String): IBinder? = procurar(name)

    @Deprecated("Como no IServiceManager do Android: use checkService2.")
    override fun checkService(name: String): IBinder? = procurar(name)

    override fun getService2(name: String): Service = comMetadados(procurar(name))

    override fun checkService2(name: String): Service = comMetadados(procurar(name))

    override fun addService(
        name: String,
        service: IBinder,
        allowIsolated: Boolean,
        dumpPriority: Int,
    ) = registrar(name, service)

    override fun listServices(dumpPriority: Int): Array<String> = servicos.keys.sorted().toTypedArray()

    // Declarado é o serviço de HAL que o manifesto VINTF do aparelho lista; o Runtime não tem HAL.
    override fun isDeclared(name: String): Boolean = false

    override fun getDeclaredInstances(iface: String): Array<String> = emptyArray()

    private fun comMetadados(servico: IBinder?): Service = Service.serviceWithMetadata(ServiceWithMetadata().apply { service = servico })

    class ServicoAusente(
        nome: String,
    ) : NoSuchElementException("serviço não registrado: $nome")

    companion object {
        private const val TAG = "RegistroDeServicos"

        /** Cria o registro do processo e o torna o objeto de contexto do binder; uma vez só. */
        fun instalar(): RegistroDeServicos {
            System.loadLibrary("android_runtime")
            return RegistroDeServicos().also { instalarNoProcesso(it) }
        }

        @JvmStatic
        private external fun instalarNoProcesso(registro: IBinder)
    }
}
