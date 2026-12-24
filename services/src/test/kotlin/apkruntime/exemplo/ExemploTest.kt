// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.exemplo

import kotlin.test.Test
import kotlin.test.assertEquals

class ExemploTest {
    @Test
    fun somaSemEstouro() {
        assertEquals(5, somaSaturada(2, 3))
    }

    @Test
    fun saturaNosLimites() {
        assertEquals(Int.MAX_VALUE, somaSaturada(Int.MAX_VALUE, 1))
        assertEquals(Int.MIN_VALUE, somaSaturada(Int.MIN_VALUE, -1))
    }
}
