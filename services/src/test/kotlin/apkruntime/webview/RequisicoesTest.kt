// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.webview

import org.testng.annotations.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class RequisicoesTest {
    private fun converter(
        status: Int = 200,
        motivo: String? = "OK",
        tipo: String? = "text/html",
        codificacao: String? = "utf-8",
        cabecalhos: Map<String, String>? = null,
        temCorpo: Boolean = true,
    ) = Resposta.converter(status, motivo, tipo, codificacao, cabecalhos, temCorpo)

    @Test
    fun `o pedido tem o endereço, o método e os cabeçalhos do evento`() {
        val pedido =
            Pedido.ler(arrayOf("https://a.invalid/x?y=1", "PUT", "Accept", "*/*", "X-Vazio", ""), principal = false, gesto = true)
        assertEquals("https://a.invalid/x?y=1", pedido.endereco)
        assertEquals("PUT", pedido.metodo)
        assertEquals(mapOf("Accept" to "*/*", "X-Vazio" to ""), pedido.cabecalhos)
        assertFalse(pedido.principal)
        assertTrue(pedido.gesto)
    }

    @Test
    fun `um pedido pode não ter cabeçalho`() {
        assertEquals(emptyMap(), Pedido.ler(arrayOf("https://a.invalid/", "GET"), principal = true, gesto = false).cabecalhos)
    }

    @Test
    fun `a carga com método e cabeçalhos do app aparece no documento dela, e só nele`() {
        val carga = Carga("HTTPS://A.invalid:443", "POST", mapOf("X-Do-App" to "sim"))
        val documento = Pedido.ler(arrayOf("https://a.invalid/", "GET", "Accept", "*/*"), principal = true, gesto = false)
        assertTrue(carga.ehDe(documento))
        with(documento.comoPedido(carga)) {
            assertEquals("POST", metodo)
            assertEquals(mapOf("Accept" to "*/*", "X-Do-App" to "sim"), cabecalhos)
        }
        assertFalse(carga.ehDe(Pedido.ler(arrayOf("https://a.invalid/", "GET"), principal = false, gesto = false)))
        assertFalse(carga.ehDe(Pedido.ler(arrayOf("https://a.invalid/outra", "GET"), principal = true, gesto = false)))
    }

    @Test
    fun `a resposta leva status, motivo, tipo, codificação e cabeçalhos`() {
        with(converter(404, "Not Found", "text/css", "iso-8859-1", mapOf("A" to "1", "B" to "2"))) {
            assertEquals(listOf(404, "Not Found", "text/css", "iso-8859-1"), listOf(status, motivo, tipo, codificacao))
            assertContentEquals(arrayOf("A", "1", "B", "2"), cabecalhos)
        }
    }

    @Test
    fun `o que o app não disse fica vazio`() {
        with(converter(motivo = null, tipo = null, codificacao = null)) {
            assertEquals(listOf("", "", ""), listOf(motivo, tipo, codificacao))
            assertEquals(0, cabecalhos.size)
        }
    }

    @Test
    fun `sem status, o corpo diz se o recurso existe`() {
        assertEquals(200, converter(status = 0).status)
        assertEquals(404, converter(status = 0, temCorpo = false).status)
        assertEquals(204, converter(status = 204, temCorpo = false).status)
    }

    private class Corpo(
        private val dados: InputStream,
        private val falha: IOException? = null,
    ) : InputStream() {
        var fechado = false

        override fun read() = throw UnsupportedOperationException()

        override fun read(
            destino: ByteArray,
            inicio: Int,
            tamanho: Int,
        ): Int = dados.read(destino, inicio, tamanho).also { if (it < 0 && falha != null) throw falha }

        override fun close() {
            fechado = true
        }
    }

    @Test
    fun `sem corpo e com corpo vazio, nada é entregue`() {
        val vazio = Corpo(ByteArrayInputStream(ByteArray(0)))
        for (corpo in listOf(null, vazio)) {
            assertNull(entregarCorpo(corpo) { _, _ -> error("entregou uma parte") })
        }
        assertTrue(vazio.fechado)
    }

    @Test
    fun `um corpo grande chega inteiro, em partes`() {
        val dados = ByteArray(5 * 1024 * 1024 + 3) { (it % 251).toByte() }
        val corpo = Corpo(ByteArrayInputStream(dados))
        val chegou = ByteArrayOutputStream()
        var partes = 0
        assertNull(
            entregarCorpo(corpo) { parte, tamanho ->
                partes++
                chegou.write(parte, 0, tamanho)
                true
            },
        )
        assertContentEquals(dados, chegou.toByteArray())
        assertTrue(partes > 1)
        assertTrue(corpo.fechado)
    }

    @Test
    fun `a página que desiste para a leitura, e o corpo é fechado`() {
        val corpo = Corpo(ByteArrayInputStream(ByteArray(1024 * 1024)))
        var partes = 0
        assertNull(
            entregarCorpo(corpo) { _, _ ->
                partes++
                false
            },
        )
        assertEquals(1, partes)
        assertTrue(corpo.fechado)
    }

    @Test
    fun `o erro de leitura no meio do corpo volta a quem responde`() {
        val falha = IOException("disco")
        val corpo = Corpo(ByteArrayInputStream(ByteArray(10)), falha)
        assertEquals(falha, entregarCorpo(corpo) { _, _ -> true })
        assertTrue(corpo.fechado)
    }

    @Test
    fun `o endereço canônico é o que o motor pede`() {
        for ((escrito, pedido) in mapOf(
            "https://a.invalid" to "https://a.invalid/",
            "HTTPS://A.Invalid:443/Caminho#parte" to "https://a.invalid/Caminho",
            "http://a.invalid:80?x=1" to "http://a.invalid/?x=1",
            "https://a.invalid:8443/" to "https://a.invalid:8443/",
            "about:blank" to "about:blank",
        )) {
            assertEquals(pedido, enderecoCanonico(escrito))
        }
    }

    @Test
    fun `os erros do Chromium viram os do WebViewClient`() {
        for ((doChromium, doAndroid) in mapOf(
            -106 to -2,
            -105 to -2,
            -102 to -6,
            -118 to -8,
            -300 to -12,
            -302 to -10,
            -310 to -9,
            -107 to -1,
            -2 to -1,
        )) {
            assertEquals(doAndroid, codigoDoErro(doChromium), "erro $doChromium")
        }
    }
}
