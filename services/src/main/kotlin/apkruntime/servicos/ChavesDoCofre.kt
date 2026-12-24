// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.util.AtomicFile
import android.util.Base64
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.DataOutputStream
import java.io.File
import java.io.IOException
import java.security.MessageDigest
import java.security.SecureRandom
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec

/** Para que uma chave AES serve e como. As finalidades são as de `KeyPurpose`. */
data class RegrasDaChave(
    val bits: Int,
    val finalidades: Set<Int>,
    val menorEtiqueta: Int,
    val ivDoApp: Boolean,
)

class ChaveDoCofre(
    val numero: Long,
    val nome: String,
    val regras: RegrasDaChave,
    val sal: ByteArray,
    val criadaEm: Long,
)

/**
 * As chaves de um app (ADR 0030). O segredo de cada uma é derivado da chave mestra da Instalação e do
 * sal dela (HKDF com SHA-256, RFC 5869) quando é usado, e não vai para o disco. O nome e as regras
 * entram na derivação: trocados no arquivo, dão outra chave, que não abre o que a certa fechou. O
 * [arquivo] diz também com que chave mestra foi feito. Com outra, nada aqui abre, e o arquivo fica como
 * está, porque a certa pode voltar.
 */
class ChavesDoCofre(
    arquivo: File,
    private val mestra: ByteArray,
) {
    private val arquivo = AtomicFile(arquivo)
    private val sinalDaMestra = expandir(ByteArray(TAMANHO), TAMANHO) { writeUTF("sinal da chave mestra") }
    private val chaves = mutableMapOf<String, ChaveDoCofre>()
    private var proxima = 1L

    init {
        if (arquivo.exists()) ler(JSONObject(String(this.arquivo.readFully())))
    }

    private fun ler(guardado: JSONObject) {
        check(MessageDigest.isEqual(bytes(guardado.getString("mestra")), sinalDaMestra)) {
            "a chave mestra do Keychain não é a que fez as chaves guardadas do app"
        }
        proxima = guardado.getLong("proxima")
        val lista = guardado.getJSONArray("chaves")
        for (i in 0 until lista.length()) {
            val item = lista.getJSONObject(i)
            val finalidades = item.getJSONArray("finalidades")
            val regras =
                RegrasDaChave(
                    item.getInt("bits"),
                    (0 until finalidades.length()).mapTo(mutableSetOf(), finalidades::getInt),
                    item.getInt("menorEtiqueta"),
                    item.getBoolean("ivDoApp"),
                )
            val chave =
                ChaveDoCofre(item.getLong("numero"), item.getString("nome"), regras, bytes(item.getString("sal")), item.getLong("criadaEm"))
            chaves[chave.nome] = chave
        }
    }

    fun nomes(): List<String> = chaves.keys.sorted()

    fun comNome(nome: String?): ChaveDoCofre? = chaves[nome]

    fun comNumero(numero: Long): ChaveDoCofre? = chaves.values.firstOrNull { it.numero == numero }

    /** Uma chave nova; a que tinha o nome deixa de existir, como no Android. */
    fun gerar(
        nome: String,
        regras: RegrasDaChave,
    ): ChaveDoCofre {
        val sal = ByteArray(TAMANHO).also(SecureRandom()::nextBytes)
        val chave = ChaveDoCofre(proxima, nome, regras, sal, System.currentTimeMillis())
        trocar(proxima + 1, chaves + (nome to chave))
        return chave
    }

    fun apagar(chave: ChaveDoCofre) = trocar(proxima, chaves - chave.nome)

    fun derivar(chave: ChaveDoCofre): ByteArray =
        expandir(chave.sal, chave.regras.bits / Byte.SIZE_BITS) {
            writeUTF("chave AES em GCM")
            writeUTF(chave.nome)
            writeInt(chave.regras.bits)
            writeInt(chave.regras.finalidades.size)
            chave.regras.finalidades
                .sorted()
                .forEach(::writeInt)
            writeInt(chave.regras.menorEtiqueta)
            writeBoolean(chave.regras.ivDoApp)
        }

    /** Só vale na memória o que já está no disco. */
    private fun trocar(
        proximaNova: Long,
        novas: Map<String, ChaveDoCofre>,
    ) {
        val lista = JSONArray()
        for (chave in novas.values) {
            lista.put(
                JSONObject()
                    .put("numero", chave.numero)
                    .put("nome", chave.nome)
                    .put("bits", chave.regras.bits)
                    .put("finalidades", JSONArray(chave.regras.finalidades))
                    .put("menorEtiqueta", chave.regras.menorEtiqueta)
                    .put("ivDoApp", chave.regras.ivDoApp)
                    .put("sal", texto(chave.sal))
                    .put("criadaEm", chave.criadaEm),
            )
        }
        val conteudo = JSONObject().put("mestra", texto(sinalDaMestra)).put("proxima", proximaNova).put("chaves", lista)
        val saida = arquivo.startWrite()
        try {
            saida.write(conteudo.toString().toByteArray())
            arquivo.finishWrite(saida)
        } catch (e: IOException) {
            arquivo.failWrite(saida)
            throw e
        }
        proxima = proximaNova
        chaves.clear()
        chaves.putAll(novas)
    }

    /** Um bloco de HKDF; [uso] escreve para que ele serve. */
    private fun expandir(
        sal: ByteArray,
        tamanho: Int,
        uso: DataOutputStream.() -> Unit,
    ): ByteArray {
        val contexto = ByteArrayOutputStream()
        DataOutputStream(contexto).apply {
            writeUTF("apk-runtime cofre")
            uso()
            writeByte(1)
        }
        val extraida = hmac(sal, mestra)
        val bloco = hmac(extraida, contexto.toByteArray())
        return bloco.copyOf(tamanho).also {
            extraida.fill(0)
            bloco.fill(0)
        }
    }

    private companion object {
        const val TAMANHO = 32

        fun hmac(
            chave: ByteArray,
            dados: ByteArray,
        ): ByteArray = Mac.getInstance("HmacSHA256").apply { init(SecretKeySpec(chave, "HmacSHA256")) }.doFinal(dados)

        fun texto(bytes: ByteArray): String = Base64.encodeToString(bytes, Base64.NO_WRAP)

        fun bytes(texto: String): ByteArray = Base64.decode(texto, Base64.NO_WRAP)
    }
}
