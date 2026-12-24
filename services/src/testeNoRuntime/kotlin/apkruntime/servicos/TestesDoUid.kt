// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.os.Binder
import android.os.Process
import android.os.UserHandle
import android.system.Os
import java.io.File
import java.io.FileInputStream

/**
 * Testes do uid do app (Degrau B, B.7; ADR 0012), dentro do Runtime, com a Instalação que o lançador
 * entrega: tudo que o Java vê de uid e de gid (android.system.Os, Process, a identidade de chamada do
 * Binder, o dono dos arquivos no stat, o UserHandle) é o uid da Instalação, e o chown com ele vale.
 * Imprime uma linha por ponto.
 */
object TestesDoUid {
    @JvmStatic
    fun main(argumentos: Array<String>) {
        System.loadLibrary("android_runtime")
        println("Os.getuid ${Os.getuid()}")
        println("Os.geteuid ${Os.geteuid()}")
        println("Os.getgid ${Os.getgid()}")
        println("Os.getegid ${Os.getegid()}")
        println("Process.myUid ${Process.myUid()}")
        println("Binder.getCallingUid ${Binder.getCallingUid()}")
        println("UserHandle.myUserId ${UserHandle.myUserId()}")
        println("UserHandle.getAppId ${UserHandle.getAppId(Process.myUid())}")
        val arquivo = File("/data/user/0/apkruntime.hello/dono")
        arquivo.writeText("x")
        val estado = Os.stat(arquivo.path)
        println("stat de um arquivo do app: dono ${estado.st_uid}, grupo ${estado.st_gid}")
        Os.chown(arquivo.path, Process.myUid(), Process.myUid())
        println("chown com o uid do app: dono ${Os.stat(arquivo.path).st_uid}")
        FileInputStream(arquivo).use { println("fstat: dono ${Os.fstat(it.fd).st_uid}") }
    }
}
