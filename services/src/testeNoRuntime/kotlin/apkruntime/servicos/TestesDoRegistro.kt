// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.os.Binder
import android.os.IInterface
import android.os.IServiceCallback
import android.os.IServiceManager
import android.os.ServiceManager

/**
 * Testes de contrato do registro de serviços (Degrau B, B.3), dentro do Runtime: o framework obtém
 * pelo ServiceManager o serviço registrado, com a interface dele; serviço ausente e método não
 * atendido falham com o nome. Imprime um marcador por caso e sai com erro na primeira falha.
 */
object TestesDoRegistro {
    private const val DESCRITOR = "apkruntime.teste.IEco"

    private class Eco :
        Binder(),
        IInterface {
        init {
            attachInterface(this, DESCRITOR)
        }

        override fun asBinder() = this
    }

    private fun caso(
        descricao: String,
        corpo: () -> Unit,
    ) {
        corpo()
        println("ok $descricao")
    }

    private inline fun <reified T : Throwable> falha(corpo: () -> Unit): T {
        try {
            corpo()
        } catch (e: Throwable) {
            if (e is T) return e
            throw AssertionError("esperado ${T::class.java.name}, veio $e", e)
        }
        throw AssertionError("esperado ${T::class.java.name}, nada foi lançado")
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val registro = RegistroDeServicos.instalar()
        val eco = Eco()
        registro.registrar("eco", eco)

        caso("o ServiceManager do framework obtém o serviço registrado, com a interface dele") {
            val obtido = ServiceManager.getService("eco")
            check(obtido === eco) { "veio $obtido" }
            check(obtido.queryLocalInterface(DESCRITOR) === eco) { "interface errada" }
            check(obtido.interfaceDescriptor == DESCRITOR) { "descritor ${obtido.interfaceDescriptor}" }
        }
        caso("o gerente acha o registro como objeto local, sem proxy") {
            val gerente = IServiceManager.Stub.asInterface(registro)
            check(gerente === registro) { "veio $gerente" }
        }
        caso("serviço ausente falha com o nome pedido no framework") {
            val erro = falha<ServiceManager.ServiceNotFoundException> { ServiceManager.getServiceOrThrow("ausente") }
            check("ausente" in erro.message.orEmpty()) { erro.message.orEmpty() }
            check(ServiceManager.getService("ausente") == null)
        }
        caso("serviço ausente falha com o nome pedido no registro") {
            val erro = falha<RegistroDeServicos.ServicoAusente> { registro.obter("ausente") }
            check(erro.message == "serviço não registrado: ausente") { erro.message.orEmpty() }
        }
        caso("um nome só tem um serviço") {
            val erro = falha<IllegalStateException> { registro.registrar("eco", Eco()) }
            check(erro.message == "serviço já registrado: eco") { erro.message.orEmpty() }
        }
        caso("addService pelo framework registra, e a lista tem os nomes") {
            val outro = Eco()
            ServiceManager.addService("outro", outro)
            check(registro.obter("outro") === outro)
            check(ServiceManager.listServices().toList() == listOf("eco", "outro")) {
                ServiceManager.listServices().toList().toString()
            }
        }
        caso("o Runtime não tem serviço de HAL declarado") {
            check(!ServiceManager.isDeclared("android.hardware.exemplo.IExemplo/default"))
        }
        caso("método não atendido falha com o nome do serviço e do método") {
            val chamada =
                object : IServiceCallback.Stub() {
                    override fun onRegistration(
                        name: String,
                        binder: android.os.IBinder,
                    ) = Unit
                }
            val erro = falha<MetodoNaoAtendido> { registro.registerForNotifications("eco", chamada) }
            check(erro.message == "android.os.IServiceManager.registerForNotifications não atendido pelo Runtime") {
                erro.message.orEmpty()
            }
        }
        caso("instalar duas vezes falha") {
            val erro = falha<IllegalStateException> { RegistroDeServicos.instalar() }
            check("já instalado" in erro.message.orEmpty()) { erro.message.orEmpty() }
        }
        println("registro de serviços: 9 casos")
    }
}
