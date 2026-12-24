// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.content.ContentValues
import android.database.sqlite.SQLiteConstraintException
import android.database.sqlite.SQLiteDatabase
import java.io.File

/**
 * O SQLite do framework (android.database.sqlite, Degrau 5) sobre os nativos do AOSP, na pasta de
 * dados da Instalação: grava, fecha, abre de novo e confere. Imprime um marcador por caso e sai com
 * erro na primeira falha. Argumento: o pacote da Instalação.
 */
object TestesDoSqlite {
    private const val LINHAS = 3000
    private val TEXTO = "ação ß 漢字 🎉 " + "x".repeat(100)

    private fun numero(
        banco: SQLiteDatabase,
        consulta: String,
    ): Long = banco.rawQuery(consulta, null).use { it.moveToFirst().let { _ -> it.getLong(0) } }

    private fun gravar(banco: SQLiteDatabase) {
        banco.execSQL("CREATE TABLE t (id INTEGER PRIMARY KEY, nome TEXT UNIQUE, peso REAL, dados BLOB)")
        banco.beginTransaction()
        try {
            for (i in 1..LINHAS) {
                val valores =
                    ContentValues().apply {
                        put("nome", "$i $TEXTO")
                        put("peso", i / 2.0)
                        put("dados", ByteArray(3) { (i + it).toByte() })
                    }
                check(banco.insertOrThrow("t", null, valores) == i.toLong())
            }
            banco.setTransactionSuccessful()
        } finally {
            banco.endTransaction()
        }
        banco.beginTransaction()
        banco.execSQL("DELETE FROM t")
        banco.endTransaction()
        check(numero(banco, "SELECT count(*) FROM t") == LINHAS.toLong())
        println("ok gravadas $LINHAS linhas numa transação; a desfeita não apaga nada")
        try {
            banco.insertOrThrow("t", null, ContentValues().apply { put("nome", "1 $TEXTO") })
            throw AssertionError("nome repetido foi aceito")
        } catch (e: SQLiteConstraintException) {
            println("ok nome repetido: SQLiteConstraintException")
        }
    }

    /** O resultado inteiro não cabe numa janela do cursor, e cada volta a enche de novo. */
    private fun ler(banco: SQLiteDatabase) {
        banco.rawQuery("SELECT id, nome, peso, dados FROM t ORDER BY id", null).use { cursor ->
            check(cursor.count == LINHAS)
            for (i in 1..LINHAS) {
                check(cursor.moveToNext() && cursor.getInt(0) == i && cursor.getString(1) == "$i $TEXTO" && cursor.getDouble(2) == i / 2.0)
                check(cursor.getBlob(3).contentEquals(ByteArray(3) { (i + it).toByte() }))
            }
            check(!cursor.moveToNext())
        }
        println("ok lidas de volta: inteiro, texto fora do ASCII, fração e bytes")
    }

    private fun ordenar(banco: SQLiteDatabase) {
        banco.execSQL("CREATE TABLE nomes (nome TEXT COLLATE LOCALIZED)")
        for (nome in listOf("zebra", "Água", "abelha", "Zorro")) banco.execSQL("INSERT INTO nomes VALUES (?)", arrayOf(nome))
        val ordenados =
            banco.rawQuery("SELECT nome FROM nomes ORDER BY nome", null).use { cursor ->
                generateSequence { if (cursor.moveToNext()) cursor.getString(0) else null }.toList()
            }
        check(ordenados == listOf("abelha", "Água", "zebra", "Zorro")) { "$ordenados" }
        println("ok ordem do idioma (LOCALIZED), pelo ICU: $ordenados")
    }

    @JvmStatic
    fun main(argumentos: Array<String>) {
        RegistroDeServicos.instalar()
        val arquivo = File("/data/user/0/${argumentos[0]}/databases/teste.db").apply { parentFile!!.mkdirs() }
        SQLiteDatabase.openOrCreateDatabase(arquivo, null).use { banco ->
            check(numero(banco, "PRAGMA page_size") == 4096L)
            gravar(banco)
            ordenar(banco)
        }
        SQLiteDatabase.openDatabase(arquivo.path, null, SQLiteDatabase.OPEN_READONLY).use { banco ->
            check(banco.isDatabaseIntegrityOk)
            ler(banco)
        }
        check(SQLiteDatabase.deleteDatabase(arquivo) && !arquivo.exists())
        println("ok banco fechado, aberto de novo, íntegro, e apagado")
    }
}
