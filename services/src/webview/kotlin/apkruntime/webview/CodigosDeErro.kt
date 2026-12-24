// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.webview

import android.webkit.WebViewClient

/**
 * O código de WebViewClient de um erro de carga do Chromium (net/base/net_error_list.h). Só os que uma
 * página sem rede alcança têm código próprio.
 */
internal fun codigoDoErro(doChromium: Int): Int =
    when (doChromium) {
        // ERR_CONNECTION_CLOSED, _RESET, _REFUSED, _ABORTED e _FAILED.
        in -104..-100 -> {
            WebViewClient.ERROR_CONNECT
        }

        // A requisição que o app não atende é uma sem internet.
        ERR_NAME_NOT_RESOLVED, ERR_INTERNET_DISCONNECTED, ERR_ADDRESS_INVALID, ERR_ADDRESS_UNREACHABLE -> {
            WebViewClient.ERROR_HOST_LOOKUP
        }

        ERR_TIMED_OUT, ERR_CONNECTION_TIMED_OUT -> {
            WebViewClient.ERROR_TIMEOUT
        }

        ERR_INVALID_URL -> {
            WebViewClient.ERROR_BAD_URL
        }

        ERR_DISALLOWED_URL_SCHEME, ERR_UNKNOWN_URL_SCHEME -> {
            WebViewClient.ERROR_UNSUPPORTED_SCHEME
        }

        ERR_TOO_MANY_REDIRECTS -> {
            WebViewClient.ERROR_REDIRECT_LOOP
        }

        else -> {
            WebViewClient.ERROR_UNKNOWN
        }
    }

internal const val ERR_FILE_NOT_FOUND = -6
private const val ERR_TIMED_OUT = -7
internal const val ERR_ACCESS_DENIED = -10
private const val ERR_NAME_NOT_RESOLVED = -105
internal const val ERR_INTERNET_DISCONNECTED = -106
private const val ERR_ADDRESS_INVALID = -108
private const val ERR_ADDRESS_UNREACHABLE = -109
private const val ERR_CONNECTION_TIMED_OUT = -118
private const val ERR_INVALID_URL = -300
private const val ERR_DISALLOWED_URL_SCHEME = -301
private const val ERR_UNKNOWN_URL_SCHEME = -302
private const val ERR_TOO_MANY_REDIRECTS = -310
