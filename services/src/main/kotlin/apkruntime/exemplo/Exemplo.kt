// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.exemplo

fun somaSaturada(
    a: Int,
    b: Int,
): Int {
    val resultado = a.toLong() + b.toLong()
    return resultado.coerceIn(Int.MIN_VALUE.toLong(), Int.MAX_VALUE.toLong()).toInt()
}
