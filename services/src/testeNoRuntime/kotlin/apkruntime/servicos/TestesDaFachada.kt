// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.os.StatFs
import android.system.ErrnoException
import android.system.Os
import android.system.OsConstants
import dalvik.system.PathClassLoader
import java.io.File
import java.io.FileInputStream
import java.io.FileNotFoundException
import java.io.FileOutputStream
import java.lang.reflect.InvocationTargetException

/**
 * Testes da fachada de sistema de arquivos (Degrau B, B.7; ADR 0012), dentro do Runtime, com a
 * Instalação do hello-kotlin que o lançador entrega: grava e lê pelos caminhos do Android, pelas APIs
 * de arquivo do Java e de android.system.Os, carrega classe do APK da Instalação, tenta sair das
 * raízes e imprime, em linhas `visto`, tudo que o Java vê de caminho (propriedades, ambiente,
 * carregadores de classe, mensagens de erro), para que o teste em Python confira que nenhum é do
 * hospedeiro. Recebe o caminho do hospedeiro de um arquivo fora das raízes e o da Instalação; a pasta
 * de dados do app já tem o link `atalho`, que aponta para fora. Imprime um marcador por caso e sai
 * com erro na primeira falha.
 */
object TestesDaFachada {
    private const val PACOTE = "apkruntime.hello"
    private const val DADOS = "/data/data/$PACOTE"
    private const val APK = "/data/app/$PACOTE/base.apk"
    private const val PREFERENCIAS = "$DADOS/shared_prefs/hello.xml"
    private const val CONTEUDO = "<map><int name=\"contador\" value=\"3\" /></map>\n"

    private fun recusado(
        descricao: String,
        errno: Int = OsConstants.EACCES,
        abrir: () -> Unit,
    ) {
        val nome = OsConstants.errnoName(errno)
        try {
            abrir()
        } catch (e: FileNotFoundException) {
            check(nome in e.message.orEmpty()) { "$descricao: ${e.message}" }
            println("ok recusado com $nome: $descricao")
            return
        } catch (e: ErrnoException) {
            check(e.errno == errno) { "$descricao: ${e.message}" }
            println("ok recusado com $nome: $descricao")
            return
        }
        throw AssertionError("$descricao foi aceito")
    }

    private fun visto(
        rotulo: String,
        valor: Any?,
    ) = println("visto $rotulo: ${valor.toString().replace("\n", "\\n")}")

    private fun mensagemDe(acao: () -> Unit): String? =
        try {
            acao()
            null
        } catch (e: Throwable) {
            e.message
        }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val fora = argumentos[0]
        val instalacao = argumentos[1]

        check(File("$DADOS/shared_prefs").mkdirs()) { "mkdirs" }
        FileOutputStream(PREFERENCIAS).use { it.write(CONTEUDO.toByteArray()) }
        println("ok gravado em $PREFERENCIAS")
        check(FileInputStream(PREFERENCIAS).use { String(it.readBytes()) } == CONTEUDO)
        println("ok lido de volta")
        println("ok listado: ${File("$DADOS/shared_prefs").list()?.toList()}")
        println("ok Os.stat: ${Os.stat(PREFERENCIAS).st_size} bytes")
        check(File("/data/user/0/$PACOTE/shared_prefs/hello.xml").length() == CONTEUDO.length.toLong())
        println("ok /data/user/0/$PACOTE é a mesma pasta")
        check(File("/data/user_de/0/$PACOTE").isDirectory)
        println("ok /data/user_de/0/$PACOTE existe")
        check(File(APK).length() > 0)
        println("ok o APK da Instalação está em $APK")
        recusado("escrita no APK", OsConstants.EROFS) { FileOutputStream(APK) }

        val versao = File("/system/build.prop").readLines().first { it.startsWith("ro.build.version.sdk=") }
        println("ok /system/build.prop lido: $versao")
        recusado("escrita em /system", OsConstants.EROFS) { FileOutputStream("/system/novo") }

        recusado("caminho do hospedeiro") { FileInputStream(fora) }
        recusado("a própria Instalação pelo caminho do hospedeiro") {
            FileInputStream(File(instalacao, "dados/shared_prefs/hello.xml"))
        }
        recusado("subida com ..") { FileInputStream("$DADOS/../../..$fora") }
        recusado("dados de outro pacote") { FileInputStream("/data/data/outro.app/files/x") }
        recusado("link simbólico para fora") { FileInputStream("$DADOS/atalho/${File(fora).name}") }
        recusado("criar link para fora") { Os.symlink(fora, "$DADOS/novo-atalho") }
        recusado("Os.stat fora") { Os.stat("/etc/hosts") }
        val acima = listOf("/", "/data", "/data/user/0", "/data/app")
        check(acima.all { OsConstants.S_ISDIR(Os.lstat(it).st_mode) && File(it).exists() && !File(it).canRead() })
        println("ok as pastas acima das raízes existem e não se leem: $acima")
        check(StatFs("/data").run { blockCountLong > 0 && blockSizeLong == StatFs(DADOS).blockSizeLong })
        println("ok o volume de /data é o dos dados do app")
        check(!File("/Data/data/$PACOTE/shared_prefs/hello.xml").exists())
        println("ok /Data/data com outra caixa não existe para o app")
        check(File("/").list() == null && !File(fora).exists())
        println("ok a raiz e o hospedeiro não são listados nem vistos")

        val carregador = PathClassLoader(APK, null)
        val aplicacao = carregador.loadClass("$PACOTE.HelloApplication")
        println("ok PathClassLoader carregou ${aplicacao.name} (${aplicacao.superclass.name})")

        for (nome in System.getProperties().stringPropertyNames().sorted()) {
            visto("propriedade $nome", System.getProperty(nome))
        }
        for ((nome, valor) in System.getenv().toSortedMap()) {
            visto("ambiente $nome", valor)
        }
        visto("carregador do APK", carregador)
        visto("carregador do sistema", ClassLoader.getSystemClassLoader())
        visto("abertura que falha", mensagemDe { FileInputStream("$DADOS/nao-existe") })
        visto("canônico", File("$DADOS/shared_prefs/../shared_prefs/hello.xml").canonicalPath)
        visto("System.load que falha", mensagemDe { System.load("/data/local/tmp/nao-existe.dylib") })
        visto("System.loadLibrary que falha", mensagemDe { System.loadLibrary("nao_existe") })
        // Pelo carregador de boot, como o TrafficStats: o nome sem pasta vai ao dlopen.
        val carregarPeloBoot =
            Runtime::class.java
                .getDeclaredMethod("loadLibrary0", Class::class.java, String::class.java)
                .apply { isAccessible = true }
        visto(
            "System.loadLibrary do boot que falha",
            mensagemDe {
                try {
                    carregarPeloBoot.invoke(Runtime.getRuntime(), Any::class.java, "nao_existe")
                } catch (e: InvocationTargetException) {
                    throw e.targetException
                }
            },
        )
    }
}
