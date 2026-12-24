// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import java.io.File
import java.security.KeyStore
import java.security.cert.CertPathValidator
import java.security.cert.CertPathValidatorException
import java.security.cert.CertificateFactory
import java.security.cert.PKIXCertPathValidatorResult
import java.security.cert.PKIXParameters
import java.security.cert.TrustAnchor
import java.security.cert.X509Certificate
import javax.net.ssl.TrustManagerFactory
import javax.net.ssl.X509TrustManager

/**
 * As autoridades certificadoras do Mac no app aberto pelo Instalador, sem opção nenhuma de teste
 * (Degrau 6, D6.1; ADR 0043). Argumentos: um certificado que uma autoridade da Apple assinou e outro que
 * nenhuma assinou, em DER.
 */
object TestesDasAutoridades {
    private const val AO_MENOS = 100

    @JvmStatic
    fun main(argumentos: Array<String>) {
        val (daApple, deNinguem) =
            argumentos.map { arquivo ->
                File(arquivo).inputStream().use { CertificateFactory.getInstance("X.509").generateCertificate(it) as X509Certificate }
            }
        val confianca =
            TrustManagerFactory
                .getInstance(TrustManagerFactory.getDefaultAlgorithm())
                .apply { init(null as KeyStore?) }
                .trustManagers
                .filterIsInstance<X509TrustManager>()
                .single()
        val nomes = confianca.acceptedIssuers.map { it.subjectX500Principal.name }
        check(nomes.size > AO_MENOS && nomes.any { "CN=Apple Root CA," in it }) { "${nomes.size} autoridades: $nomes" }
        println("ok as autoridades do Mac, com a Apple Root CA")
        // Pelo validador, e não pelo gerente de confiança: ele só aceita certificado de servidor, e o da
        // Apple que o Mac tem à mão é de assinatura de código.
        val ancoras = confianca.acceptedIssuers.mapTo(mutableSetOf()) { TrustAnchor(it, null) }
        val regras = PKIXParameters(ancoras).apply { isRevocationEnabled = false }
        val validar = { certificado: X509Certificate ->
            val cadeia = CertificateFactory.getInstance("X.509").generateCertPath(listOf(certificado))
            CertPathValidator.getInstance("PKIX").validate(cadeia, regras) as PKIXCertPathValidatorResult
        }
        check(
            "CN=Apple Root CA," in
                validar(daApple)
                    .trustAnchor.trustedCert.subjectX500Principal.name,
        )
        println("ok um certificado que ela assinou")
        try {
            validar(deNinguem)
        } catch (e: CertPathValidatorException) {
            println("ok um que ninguém assinou: recusado")
            return
        }
        throw AssertionError("aceitou um certificado de autoridade desconhecida")
    }
}
