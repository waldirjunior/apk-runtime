// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.os.ServiceManager
import java.io.File

/**
 * O que o expo-secure-store faz com o cofre de chaves, para o teste de ponta a ponta da D5.5
 * (scripts/teste_cofre.py), que o abre pelo Lançador: grava um valor cifrado nos dados do app, com a
 * chave no AndroidKeyStore, ou o lê numa abertura seguinte.
 *
 * Depois de gravar, procura a chave mestra, a derivada e o valor claro em tudo o que o app grava.
 *
 * Argumentos: o APK da Instalação e `gravar VALOR` ou `ler`.
 */
object RoteiroDoCofre {
    private const val NOME = "AES/GCM/NoPadding:key_v1:keystoreUnauthenticated"

    /** A chave mestra e a derivada, tiradas do serviço por dentro. */
    private fun segredosDoServico(): List<ByteArray> {
        val servico = ServiceManager.getService(ServicoDoCofre.NOME)

        fun campo(nome: String): Any? =
            ServicoDoCofre::class.java
                .getDeclaredField("$nome\$delegate")
                .apply { isAccessible = true }
                .get(servico)
                .let { (it as Lazy<*>).value }
        val chaves = campo("chaves") as ChavesDoCofre
        return listOf(campo("mestra") as ByteArray, chaves.derivar(checkNotNull(chaves.comNome(NOME))))
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val aplicacao = File(argumentos[0]).also(ProcessoDoApp::preparar)
        val pacote = checkNotNull(aplicacao.parentFile).name
        val valor = File("/data/data/$pacote/valor-cifrado")
        when (argumentos[1]) {
            "gravar" -> {
                val chave = TestesDoCofre.chave(NOME) ?: TestesDoCofre.gerar(NOME)
                val (iv, cifrado) = TestesDoCofre.cifrar(chave, argumentos[2].toByteArray())
                valor.writeBytes(iv + cifrado)
                val segredos = segredosDoServico() + argumentos[2].toByteArray()
                val pastas = listOf("/data/misc/keystore", "/data/user/0/$pacote", "/data/user_de/0/$pacote", "/data/local/tmp")
                val achados = pastas.map(::File).filter(File::isDirectory).flatMap { TestesDoCofre.comSegredo(it, segredos) }
                println(if (achados.isEmpty()) "gravado" else "segredo em $achados")
            }

            "ler" -> {
                val chave = TestesDoCofre.chave(NOME)
                if (chave == null) {
                    println("sem chave")
                } else {
                    val bytes = valor.readBytes()
                    println("lido: " + String(TestesDoCofre.decifrar(chave, bytes.copyOf(12) to bytes.copyOfRange(12, bytes.size))))
                }
            }
        }
        System.out.flush()
        Runtime.getRuntime().halt(0)
    }
}
