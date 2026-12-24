// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.File
import java.security.KeyStore
import javax.crypto.KeyGenerator

/**
 * O cofre de chaves do Android num app aberto sem o Lançador, que é quem tem a chave mestra dele
 * (Degrau 5, D5.5): gerar, ler ou apagar uma chave falha com o motivo, em vez de dizer que ela não
 * existe, e nada é gravado. As chamadas são as do expo-secure-store. Argumento: o APK da Instalação.
 */
object TestesDoCofreSemLancador {
    private const val APELIDO = "AES/GCM/NoPadding:key_v1:keystoreUnauthenticated"

    private fun falha(
        operacao: String,
        chamar: () -> Unit,
    ) {
        try {
            chamar()
        } catch (e: Exception) {
            val causas = generateSequence<Throwable>(e) { it.cause }.toList()
            val doServico = causas.firstOrNull { "o cofre de chaves não abriu" in it.message.orEmpty() }
            check(doServico != null) { "$operacao falhou por outro motivo: $e" }
            println("ok $operacao: ${doServico.javaClass.name}: ${doServico.message}")
            return
        }
        throw AssertionError("$operacao não falhou")
    }

    private fun arquivos(pacote: String): Set<String> =
        listOf("/data/misc/keystore", "/data/user/0/$pacote", "/data/user_de/0/$pacote", "/data/local/tmp")
            .flatMap { File(it).walk() }
            .map { "${it.path} ${it.length()}" }
            .toSet()

    @JvmStatic
    fun main(argumentos: Array<String>) {
        ProcessoDoApp.preparar(File(argumentos[0]))
        val pacote = File(argumentos[0]).parentFile!!.name
        val antes = arquivos(pacote)
        val cofre = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        println("ok provedor ${cofre.provider.name}, de ${cofre.provider.javaClass.name}, aberto")
        val especificacao =
            KeyGenParameterSpec
                .Builder(APELIDO, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setKeySize(256)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build()
        falha("gerar uma chave") {
            KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, cofre.provider).apply { init(especificacao) }.generateKey()
        }
        falha("ler uma chave") { cofre.getEntry(APELIDO, null) }
        falha("procurar uma chave") { cofre.containsAlias(APELIDO) }
        falha("listar as chaves") { cofre.aliases() }
        falha("apagar uma chave") { cofre.deleteEntry(APELIDO) }
        check(arquivos(pacote) == antes) { "gravado: ${arquivos(pacote) - antes}" }
        println("ok nada foi gravado")
    }
}
