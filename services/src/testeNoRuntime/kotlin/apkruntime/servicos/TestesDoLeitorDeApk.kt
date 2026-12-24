// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.ComponentName
import android.content.pm.PackageManager
import java.io.File

/**
 * Testes da leitura de APK (Degrau B, B.4), dentro do Runtime. Recebe a pasta com os APKs de
 * scripts/compilar-hello-kotlin e um APK corrompido. Imprime um marcador por caso e sai com erro na
 * primeira falha.
 */
object TestesDoLeitorDeApk {
    private fun falhaCom(
        arquivo: File,
        trecho: String,
    ) {
        try {
            LeitorDeApk.ler(arquivo)
        } catch (e: ApkInvalido) {
            check(trecho in e.message.orEmpty()) { e.message.orEmpty() }
            println("ok ${arquivo.name} recusado: $trecho")
            return
        }
        throw AssertionError("${arquivo.name} foi aceito")
    }

    /** Os componentes do manifesto pelo gerente de pacotes: um desligado só aparece se pedido. */
    private fun componentes(
        apk: ApkLido,
        raiz: File,
    ) {
        val pacotes = ServicoDePacotes(apk, File(raiz, "etc/permissions"))

        fun nome(classe: String) = ComponentName(apk.pacote, "${apk.pacote}.$classe")
        check(pacotes.getServiceInfo(nome("Servico"), 0, 0)!!.name == "${apk.pacote}.Servico")
        check(pacotes.getReceiverInfo(nome("Receptor"), 0, 0)!!.name == "${apk.pacote}.Receptor")
        check(pacotes.getProviderInfo(nome("Provedor"), 0, 0)!!.authority == "apkruntime.hello.provedor")
        check(pacotes.getActivityInfo(nome("Desligada"), 0, 0) == null && pacotes.getServiceInfo(nome("ServicoDesligado"), 0, 0) == null)
        val desligados = (PackageManager.MATCH_DISABLED_COMPONENTS or PackageManager.GET_META_DATA).toLong()
        check(pacotes.getActivityInfo(nome("Desligada"), desligados, 0) != null)
        check(pacotes.getServiceInfo(nome("ServicoDesligado"), desligados, 0)!!.metaData.getString("guardado") == "sim")
        check(pacotes.getServiceInfo(nome("Receptor"), 0, 0) == null && pacotes.getServiceInfo(nome("Servico"), 0, 10) == null)
        println("ok getActivityInfo, getReceiverInfo, getServiceInfo e getProviderInfo: o desligado só com a flag; outro, nulo")
    }

    private fun propriedades(
        apk: ApkLido,
        raiz: File,
    ) {
        val pacotes = ServicoDePacotes(apk, File(raiz, "etc/permissions"))

        fun propriedade(nome: String) = pacotes.queryProperty(nome, PackageManager.TYPE_APPLICATION).list.single()
        check(propriedade("texto").string == "a b" && propriedade("sim").boolean && propriedade("inteiro").integer == 7)
        check(propriedade("fracao").float == 1.5f)
        check(apk.recursos.getString(propriedade("recurso").resourceId) == "Olá do APK Runtime")
        check(pacotes.queryProperty("outra", PackageManager.TYPE_APPLICATION).list.isEmpty())
        println("ok queryProperty: texto, sim ou não, inteiro, fração e recurso da aplicação; outra, vazia")
        try {
            pacotes.queryProperty("texto", PackageManager.TYPE_ACTIVITY)
            throw AssertionError("a propriedade de uma Activity foi atendida")
        } catch (e: MetodoNaoAtendido) {
            println("ok ${e.message}")
        }
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val pasta = File(argumentos[0])
        val raiz = RecursosDoSistema.instalar().parentFile.parentFile
        val permissoes = ServicoDePermissoes(File(raiz, "etc/permissions/platform.xml"))
        RegistroDeServicos.instalar().registrar(ServicoDePermissoes.NOME, permissoes)

        val divididas = permissoes.splitPermissions
        val localizacao = divididas.first { it.splitPermission == "android.permission.ACCESS_FINE_LOCATION" }
        check(localizacao.newPermissions == listOf("android.permission.ACCESS_COARSE_LOCATION"))
        check(localizacao.targetSdk == 10001) { "targetSdk ${localizacao.targetSdk}" }
        check(divididas.first { it.splitPermission == "android.permission.READ_CONTACTS" }.targetSdk == 16)
        println("ok permissões divididas do platform.xml: ${divididas.size}")
        try {
            permissoes.checkUidPermission(0, "android.permission.INTERNET", 0)
            throw AssertionError("checkUidPermission foi atendido")
        } catch (e: MetodoNaoAtendido) {
            println("ok ${e.message}")
        }

        val apk = LeitorDeApk.ler(File(pasta, "hello-kotlin.apk"))
        println("pacote ${apk.pacote}, versão ${apk.codigoDaVersao} (${apk.nomeDaVersao})")
        println("Activity de entrada ${apk.atividadeDeEntrada}")
        println("Application ${apk.aplicacao.className}, rótulo \"${apk.recursos.getString(apk.aplicacao.labelRes)}\"")
        val saudacao = apk.recursos.getIdentifier("saudacao", "string", apk.pacote)
        println("recurso string/saudacao = \"${apk.recursos.getString(saudacao)}\"")
        val doSistema = apk.recursos.getString(android.R.string.ok)
        check(doSistema.isNotEmpty()) { "string do sistema vazia" }
        println("recurso do sistema android:string/ok resolvido")

        val semEntrada = LeitorDeApk.ler(File(pasta, "sem-atividade-de-entrada.apk"))
        check(semEntrada.atividadeDeEntrada == null) { "veio ${semEntrada.atividadeDeEntrada}" }
        println("ok sem-atividade-de-entrada.apk sem Activity de entrada")
        componentes(semEntrada, raiz)
        propriedades(semEntrada, raiz)
        falhaCom(File(pasta, "hello-kotlin-sem-assinatura.apk"), "No APK Signature Scheme v2 signature in package")
        falhaCom(File(argumentos[1]), "Failed to parse")
    }
}
