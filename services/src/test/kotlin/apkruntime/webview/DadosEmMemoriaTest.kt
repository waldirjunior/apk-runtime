// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.webview

import org.testng.annotations.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue

class DadosEmMemoriaTest {
    @Test
    fun `com base de rede, o documento é o do endereço da base`() {
        val dados = DadosEmMemoria.criar("https://a.invalid", "<p>ç", null, null)
        assertTrue(dados.ehDe("https://a.invalid/"))
        assertFalse(dados.ehDe("https://a.invalid/estilo.css"))
        assertEquals("https://a.invalid", dados.contado)
        assertEquals("about:blank", dados.noHistorico)
        assertEquals("text/html", dados.resposta.tipo)
        assertEquals(0, dados.resposta.cabecalhos.size)
        assertContentEquals("<p>ç".toByteArray(), dados.corpo().readBytes())
    }

    @Test
    fun `com base de arquivo, o documento é o do endereço da base`() {
        val dados = DadosEmMemoria.criar("file:///android_asset/", "x", null, null)
        assertTrue(dados.ehDe("file:///android_asset/"))
        assertEquals(0, dados.resposta.cabecalhos.size)
    }

    @Test
    fun `os documentos prontos são os do histórico, pelo endereço`() {
        val prontos = DocumentosProntos()
        val documentos = List(51) { DadosEmMemoria.criar("https://$it.invalid/", "$it", null, null) }
        documentos.forEach(prontos::guardar)
        assertNull(prontos.em("https://0.invalid/"), "o que saiu do histórico")
        assertSame(documentos[50], prontos.em("https://50.invalid"))
        prontos.esquecer("https://50.invalid/")
        assertNull(prontos.em("https://50.invalid/"))
        prontos.manter(listOf("https://7.invalid/", "about:blank"))
        assertSame(documentos[7], prontos.em("https://7.invalid/"))
        assertNull(prontos.em("https://8.invalid/"))
    }

    @Test
    fun `sem base, a origem é opaca e o endereço é só do Runtime`() {
        for (base in listOf(null, "", "about:blank", "content://a/b")) {
            val dados = DadosEmMemoria.criar(base, "x", "text/plain", "https://historico.invalid/")
            assertTrue(dados.endereco.startsWith("https://") && dados.endereco.endsWith(".apkruntime-webview.invalid/"), dados.endereco)
            assertEquals(base?.ifEmpty { null } ?: "about:blank", dados.contado)
            assertEquals("https://historico.invalid/", dados.noHistorico)
            assertEquals("text/plain", dados.resposta.tipo)
            val (nome, politica) = dados.resposta.cabecalhos
            assertEquals("Content-Security-Policy", nome)
            assertTrue(politica.startsWith("sandbox ") && "allow-same-origin" !in politica, politica)
        }
    }

    @Test
    fun `cada documento sem base tem a própria origem`() {
        assertNotEquals(DadosEmMemoria.criar(null, "", null, null).endereco, DadosEmMemoria.criar(null, "", null, null).endereco)
    }
}
