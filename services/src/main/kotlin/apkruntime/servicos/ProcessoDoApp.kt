// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.Manifest.permission.INTERNET
import android.app.ActivityThread
import android.app.QueuedWork
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.content.type.DefaultMimeMapFactory
import android.os.LocaleList
import android.os.Process
import android.provider.Settings
import android.security.keystore2.AndroidKeyStoreProvider
import android.util.Log
import android.view.KeyEvent
import libcore.content.type.MimeMap
import java.io.File
import kotlin.system.exitProcess

/**
 * O processo de um app no Runtime (Degrau B, B.5): instala os recursos do sistema e os serviços
 * falsos, lê o APK e entrega o processo ao ActivityThread do framework, pelo mesmo main que o zygote
 * chama no Android. O ActivityThread se anuncia ao gerente de atividades, que devolve a aplicação
 * lida do APK, e o laço da thread principal passa a correr.
 */
object ProcessoDoApp {
    /**
     * Instala os recursos do sistema e os serviços falsos para o APK e devolve o gerente de
     * atividades registrado, criado por [atividades] com o APK lido e a configuração. O app recebe
     * o uid do processo, que é o da Instalação (ADR 0012).
     */
    fun preparar(
        arquivo: File,
        atividades: (ApkLido, Configuration, ServicoDeTarefas) -> ServicoDeAtividades = ::ServicoDeAtividades,
    ): ServicoDeAtividades {
        Idioma.instalar()
        val raiz = RecursosDoSistema.instalar().parentFile.parentFile
        WebViewDoRuntime.registrar(raiz)
        // O provedor do cofre de chaves, que o zygote instala em todo processo. O serviço dele é o ServicoDoCofre.
        AndroidKeyStoreProvider.install()
        // O mapa completo de tipos de arquivo, no lugar do mínimo do libcore, como o RuntimeInit.
        MimeMap.setDefaultSupplier(DefaultMimeMapFactory::create)
        val registro = RegistroDeServicos.instalar()
        val permissoes = ServicoDePermissoes(File(raiz, "etc/permissions/platform.xml"))
        registro.registrar(ServicoDePermissoes.NOME, permissoes)
        val apk = LeitorDeApk.ler(arquivo)
        permissoes.app = apk
        if (apk.permissoes.decisao(INTERNET) != PackageManager.PERMISSION_GRANTED) Rede.negarInternet()
        val aplicacao =
            apk.aplicacao.apply {
                uid = Process.myUid()
                processName = processName ?: packageName
                dataDir = "/data/user/0/$packageName"
                credentialProtectedDataDir = dataDir
                deviceProtectedDataDir = "/data/user_de/0/$packageName"
                // Como o PackageManagerService: as bibliotecas nativas do app ficam em
                // lib/<conjunto de instruções>, ao lado do APK, mesmo quando ele não tem nenhuma.
                nativeLibraryRootDir = "/data/app/$packageName/lib"
                nativeLibraryDir = "$nativeLibraryRootDir/arm64"
            }
        val configuracao =
            Tela.configuracao(
                Configuration().apply {
                    setToDefaults()
                    setLocales(LocaleList.getDefault())
                },
            )
        registro.registrar(ServicoDePacotes.NOME, ServicoDePacotes(apk, File(raiz, "etc/permissions")))
        val tarefas =
            ServicoDeTarefas(apk, configuracao, Hospedeiro::abrirEndereco, ::encerrar).also {
                registro.registrar(ServicoDeTarefas.NOME, it)
            }
        val telas = ServicoDeTelas().also { registro.registrar(ServicoDeTelas.NOME, it) }
        val janelas = ServicoDeJanelas(tarefas::configuracao, apk).also { registro.registrar(ServicoDeJanelas.NOME, it) }
        val entrada = ServicoDeEntrada().also { registro.registrar(ServicoDeEntrada.NOME, it) }
        val entradaDeTexto = ServicoDeEntradaDeTexto().also { registro.registrar(ServicoDeEntradaDeTexto.NOME, it) }
        val conteudo = ServicoDeConteudo().also { registro.registrar(ServicoDeConteudo.NOME, it) }
        registro.registrar(
            ServicoDeAreaDeTransferencia.NOME,
            ServicoDeAreaDeTransferencia(Hospedeiro.areaDeTransferencia ?: AreaDoProcesso()),
        )
        registro.registrar(ServicoDeUsuarios.NOME, ServicoDeUsuarios())
        registro.registrar(ServicoDeModoDeInterface.NOME, ServicoDeModoDeInterface(tarefas::configuracao))
        registro.registrar(ServicoDeAudio.NOME, ServicoDeAudio())
        val conectividade = ServicoDeConectividade(apk.permissoes).also { registro.registrar(ServicoDeConectividade.NOME, it) }
        registro.registrar(ServicoDeNotificacoes.NOME, ServicoDeNotificacoes(apk.pacote))
        registro.registrar(ServicoDeEnergia.NOME, ServicoDeEnergia())
        registro.registrar(ServicoDoCofre.NOME, ServicoDoCofre(File("/data/misc/keystore/chaves.json"), ChaveMestra::tirar))
        if (Hospedeiro.tela != null) {
            Hospedeiro.ouvir(
                object : Hospedeiro.Ouvinte {
                    override fun telaMudou() {
                        telas.avisarMudanca()
                        entrada.telaMudou()
                        tarefas.telaMudou(janelas.sessao)
                    }

                    override fun texto(texto: String): Array<KeyEvent>? = entradaDeTexto.digitar(texto)

                    override fun fechar() = tarefas.fechar()
                },
            )
        }
        return atividades(apk, configuracao, tarefas).also {
            registro.registrar(ServicoDeAtividades.NOME, it)
            conectividade.acompanhar(it::redeMudou)
            Fuso.acompanhar(it::fusoMudou)
            Idioma.acompanhar { antes, agora ->
                if (agora.idiomas != antes.idiomas) {
                    tarefas.idiomasMudaram(agora.idiomas, janelas.sessao)
                    it.idiomasMudaram()
                }
                if (agora.hora != antes.hora) {
                    conteudo.mudou(Settings.System.getUriFor(Settings.System.TIME_12_24))
                    it.formatoDeHoraMudou(agora.hora)
                }
            }
        }
    }

    /**
     * O fim do processo depois da última Activity. Espera a gravação das SharedPreferences que o app
     * pediu até o onDestroy, como o ActivityThread espera a do onStop.
     */
    private fun encerrar(): Nothing {
        QueuedWork.waitToFinish()
        exitProcess(0)
    }

    /**
     * Uma exceção que o app não trata, em qualquer thread, termina o processo, como o RuntimeInit do
     * Android faz: a pilha no log, com a mesma etiqueta, e o mesmo código de saída.
     */
    fun terminarNaExcecaoNaoTratada() {
        Thread.setDefaultUncaughtExceptionHandler { thread, erro ->
            Log.e("AndroidRuntime", "FATAL EXCEPTION: ${thread.name}, PID: ${Process.myPid()}", erro)
            exitProcess(CODIGO_DA_EXCECAO)
        }
    }

    private const val CODIGO_DA_EXCECAO = 10

    /** Roda o ActivityThread na thread que chama; só volta com exceção. */
    fun executar(): Nothing {
        ActivityThread.main(emptyArray())
        error("ActivityThread.main voltou sem exceção")
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        require(argumentos.size == 1) { "uso: ProcessoDoApp <apk>" }
        terminarNaExcecaoNaoTratada()
        preparar(File(argumentos[0]))
        executar()
    }
}
