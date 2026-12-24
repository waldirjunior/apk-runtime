// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyInfo
import android.security.keystore.KeyProperties
import android.security.keystore.KeyProtection
import android.security.keystore2.AndroidKeyStoreProvider
import android.util.Base64
import java.io.File
import java.security.GeneralSecurityException
import java.security.InvalidKeyException
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.KeyStoreException
import java.security.ProviderException
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec
import kotlin.text.Charsets.ISO_8859_1

/**
 * Testes do cofre de chaves (Degrau 5, D5.5), dentro do Runtime, pelo AndroidKeyStore do framework: o
 * que o expo-secure-store faz (chave AES de 256 bits, GCM, com o IV do cofre), as regras de cada chave,
 * o que é recusado, e as chaves guardadas abertas de novo com a mesma chave mestra e com outra.
 *
 * Argumento: uma pasta vazia.
 */
object TestesDoCofre {
    private const val COFRE = "AndroidKeyStore"
    private const val MODO = "AES/GCM/NoPadding"
    private const val CIFRAR_E_DECIFRAR = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
    private val mestra = ByteArray(32) { it.toByte() }
    private val texto = "ação secreta".toByteArray()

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

    private fun motivos(erro: Throwable): String = generateSequence(erro) { it.cause }.joinToString(" <- ") { "${it.message}" }

    fun gerar(
        nome: String,
        finalidades: Int = CIFRAR_E_DECIFRAR,
        regras: KeyGenParameterSpec.Builder.() -> Unit = {},
    ): SecretKey {
        val pedido =
            KeyGenParameterSpec
                .Builder(nome, finalidades)
                .setKeySize(256)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .apply(regras)
                .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, COFRE).apply { init(pedido) }.generateKey()
    }

    fun cofre(): KeyStore = KeyStore.getInstance(COFRE).apply { load(null) }

    fun chave(nome: String): SecretKey? = (cofre().getEntry(nome, null) as KeyStore.SecretKeyEntry?)?.secretKey

    /** O IV e o texto cifrado. */
    fun cifrar(
        chave: SecretKey,
        claro: ByteArray,
    ): Pair<ByteArray, ByteArray> {
        val cifra = Cipher.getInstance(MODO).apply { init(Cipher.ENCRYPT_MODE, chave) }
        val iv = cifra.parameters.getParameterSpec(GCMParameterSpec::class.java)
        check(iv.tLen == 128 && iv.iv.size == 12) { "etiqueta de ${iv.tLen} bits e IV de ${iv.iv.size} bytes" }
        return iv.iv to cifra.doFinal(claro)
    }

    fun decifrar(
        chave: SecretKey,
        cifrado: Pair<ByteArray, ByteArray>,
    ): ByteArray =
        Cipher
            .getInstance(MODO)
            .apply { init(Cipher.DECRYPT_MODE, chave, GCMParameterSpec(128, cifrado.first)) }
            .doFinal(cifrado.second)

    private fun operacoes() {
        caso("chave gerada, achada pelo nome, cifra e decifra, e o segredo não sai") {
            gerar("a")
            val chave = checkNotNull(chave("a"))
            check(chave.encoded == null && chave.algorithm == "AES") { "$chave" }
            check(decifrar(chave, cifrar(chave, texto)).contentEquals(texto))
        }
        caso("cada texto cifrado tem um IV novo") {
            val chave = checkNotNull(chave("a"))
            val ivs = List(20) { cifrar(chave, texto).first.toList() }
            check(ivs.toSet().size == ivs.size)
        }
        caso("dados autenticados e texto em pedaços") {
            val chave = checkNotNull(chave("a"))
            val cifra = Cipher.getInstance(MODO).apply { init(Cipher.ENCRYPT_MODE, chave) }
            cifra.updateAAD(byteArrayOf(1, 2))
            val grande = ByteArray(100_000) { it.toByte() }
            val cifrado = cifra.update(grande, 0, 70_000).orEmpty() + cifra.doFinal(grande, 70_000, 30_000)
            val volta = Cipher.getInstance(MODO).apply { init(Cipher.DECRYPT_MODE, chave, GCMParameterSpec(128, cifra.iv)) }
            volta.updateAAD(byteArrayOf(1, 2))
            check(volta.doFinal(cifrado).contentEquals(grande))
            volta.init(Cipher.DECRYPT_MODE, chave, GCMParameterSpec(128, cifra.iv))
            volta.updateAAD(byteArrayOf(1, 3))
            falha<AEADBadTagException> { volta.doFinal(cifrado) }
        }
        caso("texto cifrado alterado não decifra") {
            val chave = checkNotNull(chave("a"))
            val (iv, cifrado) = cifrar(chave, texto)
            cifrado[3] = (cifrado[3].toInt() xor 1).toByte()
            falha<AEADBadTagException> { decifrar(chave, iv to cifrado) }
        }
        caso("chave ausente é nula, e apagar uma ausente não falha") {
            check(chave("nenhuma") == null && !cofre().containsAlias("nenhuma"))
            cofre().deleteEntry("nenhuma")
        }
        caso("os nomes das chaves do app") {
            gerar("b:c")
            check(cofre().aliases().toList() == listOf("a", "b:c")) { "${cofre().aliases().toList()}" }
            check(cofre().size() == 2)
        }
        caso("gerar com o mesmo nome troca a chave, e a de antes não decifra mais") {
            val antes = cifrar(checkNotNull(chave("b:c")), texto)
            gerar("b:c")
            falha<AEADBadTagException> { decifrar(checkNotNull(chave("b:c")), antes) }
        }
        caso("chave apagada some, e quem ainda a tem não a usa") {
            val chave = checkNotNull(chave("b:c"))
            cofre().deleteEntry("b:c")
            check(!cofre().containsAlias("b:c"))
            falha<InvalidKeyException> { cifrar(chave, texto) }
        }
    }

    private fun regras() {
        caso("a chave diz as regras dela, sem dizer que está em hardware") {
            val chave = checkNotNull(chave("a"))
            val dados = SecretKeyFactory.getInstance(chave.algorithm, COFRE).getKeySpec(chave, KeyInfo::class.java) as KeyInfo
            check(dados.keySize == 256 && dados.purposes == CIFRAR_E_DECIFRAR && dados.blockModes.toList() == listOf("GCM"))
            check(dados.securityLevel == KeyProperties.SECURITY_LEVEL_SOFTWARE) { "nível ${dados.securityLevel}" }
            check(!dados.isUserAuthenticationRequired)
        }
        caso("chave só de cifrar não decifra") {
            val chave = gerar("so-cifra", KeyProperties.PURPOSE_ENCRYPT)
            val cifrado = cifrar(chave, texto)
            falha<InvalidKeyException> { decifrar(chave, cifrado) }
        }
        caso("o IV do app só com a regra que o permite") {
            val iv = GCMParameterSpec(128, ByteArray(12))
            falha<GeneralSecurityException> { Cipher.getInstance(MODO).init(Cipher.ENCRYPT_MODE, chave("a"), iv) }
            val chave = gerar("iv-do-app") { setRandomizedEncryptionRequired(false) }
            val cifra = Cipher.getInstance(MODO).apply { init(Cipher.ENCRYPT_MODE, chave, iv) }
            check(decifrar(chave, ByteArray(12) to cifra.doFinal(texto)).contentEquals(texto))
        }
        caso("o que o cofre não atende é recusado com o motivo, e nada fica guardado") {
            val cbc =
                falha<ProviderException> {
                    gerar("cbc") {
                        setBlockModes(KeyProperties.BLOCK_MODE_CBC)
                        setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_PKCS7)
                    }
                }
            check("cofre de chaves: " in motivos(cbc)) { motivos(cbc) }
            val limitada = falha<ProviderException> { gerar("limitada") { setMaxUsageCount(1) } }
            check("não atendida" in motivos(limitada)) { motivos(limitada) }
            falha<ProviderException> { gerar("strongbox") { setIsStrongBoxBacked(true) } }
            val rsa =
                falha<ProviderException> {
                    KeyPairGenerator
                        .getInstance("RSA", COFRE)
                        .apply { initialize(KeyGenParameterSpec.Builder("rsa", KeyProperties.PURPOSE_DECRYPT).build()) }
                        .generateKeyPair()
                }
            check("cofre de chaves: " in motivos(rsa)) { motivos(rsa) }
            val importada = KeyStore.SecretKeyEntry(SecretKeySpec(ByteArray(32), "AES"))
            val regras =
                KeyProtection
                    .Builder(CIFRAR_E_DECIFRAR)
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .build()
            val importar = falha<KeyStoreException> { cofre().setEntry("importada", importada, regras) }
            check("importar chave não atendido" in motivos(importar)) { motivos(importar) }
            check(cofre().aliases().toList() == listOf("a", "iv-do-app", "so-cifra")) { "${cofre().aliases().toList()}" }
        }
    }

    private fun guardadas(arquivo: File) {
        val segredo = ChavesDoCofre(arquivo, mestra).let { it.derivar(checkNotNull(it.comNome("a"))) }
        caso("abertas de novo com a mesma chave mestra, são as mesmas") {
            val outraVez = ChavesDoCofre(arquivo, mestra.clone())
            check(outraVez.nomes() == listOf("a", "iv-do-app", "so-cifra"))
            check(outraVez.derivar(checkNotNull(outraVez.comNome("a"))).contentEquals(segredo))
        }
        caso("nem a chave mestra nem o segredo de uma chave estão no disco") {
            check(comSegredo(checkNotNull(arquivo.parentFile), listOf(mestra, segredo)).isEmpty())
        }
        caso("nome ou regra trocados no arquivo dão outra chave") {
            for ((de, para) in listOf(
                "\"nome\":\"a\"" to "\"nome\":\"z\"",
                "\"finalidades\":[0]" to "\"finalidades\":[0,1]",
                "\"ivDoApp\":false" to "\"ivDoApp\":true",
                "\"menorEtiqueta\":96" to "\"menorEtiqueta\":32",
            )) {
                val original = arquivo.readText()
                check(de in original) { "$de não está em $original" }
                val trocado = File(arquivo.path + ".trocado").apply { writeText(original.replace(de, para)) }
                val (certas, trocadas) = listOf(arquivo, trocado).map { ChavesDoCofre(it, mestra) }
                val sinais = listOf(certas, trocadas).map { c -> c.nomes().map { c.derivar(checkNotNull(c.comNome(it))).toList() }.toSet() }
                check(sinais[0] != sinais[1]) { "$de" }
            }
        }
        caso("com outra chave mestra é erro, e o arquivo fica como estava") {
            val antes = arquivo.readText()
            val outro = ServicoDoCofre(arquivo) { ByteArray(32) }
            val erro = falha<IllegalStateException> { outro.getNumberOfEntries(0, -1) }
            check("não é a que fez as chaves guardadas" in motivos(erro)) { motivos(erro) }
            check(arquivo.readText() == antes)
        }
        caso("o arquivo que não abriu não gasta a chave mestra") {
            val ruim = File(arquivo.path + ".ruim").apply { writeText("{") }
            var pedidas = 0
            val servico =
                ServicoDoCofre(ruim) {
                    pedidas++
                    mestra
                }
            falha<IllegalStateException> { servico.getNumberOfEntries(0, -1) }
            arquivo.copyTo(ruim, overwrite = true)
            check(servico.getNumberOfEntries(0, -1) == 3 && pedidas == 1) { "pedida $pedidas vezes" }
        }
        caso("sem chave mestra, o app recebe o motivo") {
            val sem = ServicoDoCofre(File(arquivo.path + ".sem")) { error("sem Lançador") }
            repeat(2) {
                val erro = falha<IllegalStateException> { sem.getNumberOfEntries(0, -1) }
                check(erro.message == "o cofre de chaves não abriu: sem Lançador") { "${erro.message}" }
            }
        }
    }

    /** Os arquivos da pasta que têm um dos segredos, como está, em hexadecimal ou em base 64. */
    fun comSegredo(
        pasta: File,
        segredos: List<ByteArray>,
    ): List<File> {
        val formas =
            segredos.flatMap { s ->
                val hexadecimal = s.joinToString("") { "%02x".format(it) }
                // O JSON escreve a barra com outra antes.
                val base64 = Base64.encodeToString(s, Base64.NO_WRAP or Base64.NO_PADDING)
                listOf(String(s, ISO_8859_1), hexadecimal, hexadecimal.uppercase(), base64, base64.replace("/", "\\/"))
            }
        return pasta
            .walk()
            .filter { it.isFile }
            .filter { a -> a.readText(ISO_8859_1).let { t -> formas.any(t::contains) } }
            .toList()
    }

    private fun ByteArray?.orEmpty() = this ?: ByteArray(0)

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val arquivo = File(argumentos[0], "chaves.json")
        RegistroDeServicos.instalar().registrar(ServicoDoCofre.NOME, ServicoDoCofre(arquivo) { mestra })
        AndroidKeyStoreProvider.install()
        operacoes()
        regras()
        guardadas(arquivo)
        println("cofre de chaves: fim")
    }
}
