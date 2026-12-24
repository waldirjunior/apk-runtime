// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

package apkruntime.servicos

import android.hardware.security.keymint.Algorithm
import android.hardware.security.keymint.BlockMode
import android.hardware.security.keymint.ErrorCode
import android.hardware.security.keymint.KeyOrigin
import android.hardware.security.keymint.KeyParameter
import android.hardware.security.keymint.KeyParameterValue
import android.hardware.security.keymint.KeyPurpose
import android.hardware.security.keymint.PaddingMode
import android.hardware.security.keymint.SecurityLevel
import android.hardware.security.keymint.Tag
import android.os.ServiceSpecificException
import android.system.keystore2.AuthenticatorSpec
import android.system.keystore2.Authorization
import android.system.keystore2.CreateOperationResponse
import android.system.keystore2.Domain
import android.system.keystore2.IKeystoreSecurityLevel
import android.system.keystore2.KeyDescriptor
import android.system.keystore2.KeyEntryResponse
import android.system.keystore2.KeyMetadata
import android.system.keystore2.KeyParameters
import android.system.keystore2.ResponseCode
import apkruntime.servicos.gerado.IKeystoreOperationNaoAtendido
import apkruntime.servicos.gerado.IKeystoreSecurityLevelNaoAtendido
import apkruntime.servicos.gerado.IKeystoreServiceNaoAtendido
import java.io.File
import java.security.GeneralSecurityException
import java.security.SecureRandom
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * O cofre de chaves do Android (Degrau 5, D5.5; ADR 0030), no lugar do keystore2 do sistema: o
 * AndroidKeyStore do framework roda inteiro por cima dele. A operação é feita no processo, com uma
 * chave derivada da chave mestra da Instalação, que fica no Keychain do macOS; no arquivo só há o nome,
 * as regras e o sal de cada chave. Atende chaves AES geradas aqui, no modo GCM, que é o que o
 * expo-secure-store pede. O resto é recusado com o código do Android, que o framework transforma na
 * exceção de cada operação.
 */
class ServicoDoCofre(
    arquivo: File,
    abrirMestra: () -> ByteArray,
) : IKeystoreServiceNaoAtendido() {
    // Em dois passos: a mestra só sai uma vez, e o arquivo que não abriu pode abrir na próxima.
    private val mestra by lazy(abrirMestra)
    private val chaves by lazy { ChavesDoCofre(arquivo, mestra) }
    private val nivel = Nivel()

    /**
     * O cofre que não abre, pelo Keychain ou pelo disco, lança um erro que o framework não trata: o de
     * um serviço ele registra no log e diz ao app que a chave não existe, e o expo-secure-store apaga
     * o valor de uma chave que não existe.
     */
    private fun <T> comAsChaves(pedido: ChavesDoCofre.() -> T): T =
        try {
            synchronized(this) { chaves.pedido() }
        } catch (e: ServiceSpecificException) {
            throw e
        } catch (e: Exception) {
            throw IllegalStateException("o cofre de chaves não abriu: ${e.message}", e)
        }

    override fun getSecurityLevel(securityLevel: Int): IKeystoreSecurityLevel =
        if (securityLevel == SecurityLevel.STRONGBOX) recusar(ErrorCode.HARDWARE_TYPE_UNAVAILABLE, "StrongBox") else nivel

    override fun getKeyEntry(key: KeyDescriptor): KeyEntryResponse =
        KeyEntryResponse().apply {
            metadata = comAsChaves { metadados(achar(key)) }
            iSecurityLevel = nivel
        }

    override fun listEntries(
        domain: Int,
        nspace: Long,
    ): Array<KeyDescriptor> = listEntriesBatched(domain, nspace, null)

    override fun listEntriesBatched(
        domain: Int,
        nspace: Long,
        startingPastAlias: String?,
    ): Array<KeyDescriptor> {
        soDoApp(domain)
        return comAsChaves { nomes() }
            .filter { startingPastAlias == null || it > startingPastAlias }
            .map { descritor(Domain.APP, nspace, it) }
            .toTypedArray()
    }

    override fun getNumberOfEntries(
        domain: Int,
        nspace: Long,
    ): Int {
        soDoApp(domain)
        return comAsChaves { nomes().size }
    }

    override fun deleteKey(key: KeyDescriptor) = comAsChaves { apagar(achar(key)) }

    override fun updateSubcomponent(
        key: KeyDescriptor,
        publicCert: ByteArray?,
        certificateChain: ByteArray?,
    ): Unit = recusar(ErrorCode.UNIMPLEMENTED, "certificado não atendido")

    override fun grant(
        key: KeyDescriptor,
        granteeUid: Int,
        accessVector: Int,
    ): KeyDescriptor = recusar(ResponseCode.PERMISSION_DENIED, "chave de um app para outro")

    override fun ungrant(
        key: KeyDescriptor,
        granteeUid: Int,
    ): Unit = recusar(ResponseCode.PERMISSION_DENIED, "chave de um app para outro")

    private inner class Nivel : IKeystoreSecurityLevelNaoAtendido() {
        override fun importKey(
            key: KeyDescriptor,
            attestationKey: KeyDescriptor?,
            params: Array<KeyParameter>,
            flags: Int,
            keyData: ByteArray,
        ): KeyMetadata = recusar(ErrorCode.UNIMPLEMENTED, "importar chave não atendido")

        override fun importWrappedKey(
            key: KeyDescriptor,
            wrappingKey: KeyDescriptor,
            maskingKey: ByteArray?,
            params: Array<KeyParameter>,
            authenticators: Array<AuthenticatorSpec>,
        ): KeyMetadata = recusar(ErrorCode.UNIMPLEMENTED, "importar chave não atendido")

        override fun generateKey(
            key: KeyDescriptor,
            attestationKey: KeyDescriptor?,
            params: Array<KeyParameter>,
            flags: Int,
            entropy: ByteArray?,
        ): KeyMetadata {
            soDoApp(key.domain)
            val nome = key.alias ?: recusar(ResponseCode.INVALID_ARGUMENT, "chave sem nome")
            val regras = regras(params)
            return comAsChaves { metadados(gerar(nome, regras)) }
        }

        override fun createOperation(
            key: KeyDescriptor,
            operationParameters: Array<KeyParameter>,
            forced: Boolean,
        ): CreateOperationResponse {
            val (regras, segredo) = comAsChaves { achar(key).let { it.regras to derivar(it) } }
            try {
                return comecar(regras, segredo, operationParameters)
            } finally {
                segredo.fill(0)
            }
        }
    }

    /** Uma operação em curso. Acaba no fim, no cancelamento ou na primeira falha. */
    private class Operacao(
        private var cifra: Cipher?,
    ) : IKeystoreOperationNaoAtendido() {
        @Synchronized
        private fun <T> usar(
            acaba: Boolean,
            passo: Cipher.() -> T,
        ): T {
            val atual = cifra ?: recusar(ErrorCode.INVALID_OPERATION_HANDLE, "a operação já acabou")
            if (acaba) cifra = null
            try {
                return atual.passo()
            } catch (e: AEADBadTagException) {
                cifra = null
                recusar(ErrorCode.VERIFICATION_FAILED, "o texto cifrado não confere com a etiqueta")
            } catch (e: GeneralSecurityException) {
                cifra = null
                recusar(ErrorCode.UNKNOWN_ERROR, e.toString())
            }
        }

        override fun updateAad(aadInput: ByteArray) = usar(acaba = false) { updateAAD(aadInput) }

        override fun update(input: ByteArray): ByteArray? = usar(acaba = false) { update(input) }

        override fun finish(
            input: ByteArray?,
            signature: ByteArray?,
        ): ByteArray? = usar(acaba = true) { if (input == null) doFinal() else doFinal(input) }

        override fun abort() = usar(acaba = true) {}
    }

    companion object {
        const val NOME = "android.system.keystore2.IKeystoreService/default"
        private const val BITS_DO_BYTE = 8
        private const val TAMANHO_DO_IV = 12
        private const val MAIOR_ETIQUETA = 128
        private val TAMANHOS = setOf(128, 192, 256)
        private val FINALIDADES = setOf(KeyPurpose.ENCRYPT, KeyPurpose.DECRYPT)

        private fun recusar(
            codigo: Int,
            motivo: String,
        ): Nothing = throw ServiceSpecificException(codigo, "cofre de chaves: $motivo")

        private fun soDoApp(dominio: Int) {
            if (dominio != Domain.APP) recusar(ResponseCode.PERMISSION_DENIED, "domínio $dominio, que não é o do app")
        }

        private fun descritor(
            dominio: Int,
            espaco: Long,
            nome: String?,
        ) = KeyDescriptor().apply {
            domain = dominio
            nspace = espaco
            alias = nome
        }

        /** A chave do descritor, pelo nome ou pelo número que os metadados deram a ela. */
        private fun ChavesDoCofre.achar(pedida: KeyDescriptor): ChaveDoCofre {
            if (pedida.domain == Domain.KEY_ID) {
                return comNumero(pedida.nspace) ?: recusar(ResponseCode.KEY_NOT_FOUND, "nenhuma chave ${pedida.nspace}")
            }
            soDoApp(pedida.domain)
            return comNome(pedida.alias) ?: recusar(ResponseCode.KEY_NOT_FOUND, "nenhuma chave ${pedida.alias}")
        }

        /** As regras de uma chave nova. O que o cofre não atende é recusado, e não ignorado. */
        private fun regras(parametros: Array<KeyParameter>): RegrasDaChave {
            var algoritmo: Int? = null
            var bits: Int? = null
            var menorEtiqueta: Int? = null
            var ivDoApp = false
            val finalidades = mutableSetOf<Int>()
            val modos = mutableSetOf<Int>()
            for (p in parametros) {
                when (p.tag) {
                    Tag.ALGORITHM -> algoritmo = p.value.algorithm
                    Tag.KEY_SIZE -> bits = p.value.integer
                    Tag.MIN_MAC_LENGTH -> menorEtiqueta = p.value.integer
                    Tag.CALLER_NONCE -> ivDoApp = p.value.boolValue
                    Tag.PURPOSE -> finalidades += p.value.keyPurpose
                    Tag.BLOCK_MODE -> modos += p.value.blockMode
                    Tag.PADDING -> if (p.value.paddingMode != PaddingMode.NONE) recusar(ErrorCode.UNSUPPORTED_PADDING_MODE, "preenchimento")
                    Tag.NO_AUTH_REQUIRED -> Unit
                    else -> recusar(ErrorCode.UNSUPPORTED_TAG, "regra de chave ${Integer.toHexString(p.tag)} não atendida")
                }
            }
            if (algoritmo != Algorithm.AES) recusar(ErrorCode.UNSUPPORTED_ALGORITHM, "algoritmo $algoritmo; só AES")
            if (bits !in TAMANHOS) recusar(ErrorCode.UNSUPPORTED_KEY_SIZE, "chave AES de $bits bits")
            if (modos != setOf(BlockMode.GCM)) recusar(ErrorCode.UNSUPPORTED_BLOCK_MODE, "modos $modos; só GCM")
            if (!FINALIDADES.containsAll(finalidades)) recusar(ErrorCode.UNSUPPORTED_PURPOSE, "finalidades $finalidades")
            val etiqueta = menorEtiqueta ?: recusar(ErrorCode.MISSING_MIN_MAC_LENGTH, "sem o menor tamanho da etiqueta")
            return RegrasDaChave(checkNotNull(bits), finalidades, etiqueta, ivDoApp)
        }

        private fun autorizacao(
            etiqueta: Int,
            valor: KeyParameterValue,
        ) = Authorization().apply {
            securityLevel = SecurityLevel.SOFTWARE
            keyParameter = parametro(etiqueta, valor)
        }

        private fun parametro(
            etiqueta: Int,
            valor: KeyParameterValue,
        ) = KeyParameter().apply {
            tag = etiqueta
            value = valor
        }

        private fun metadados(chave: ChaveDoCofre) =
            KeyMetadata().apply {
                key = descritor(Domain.KEY_ID, chave.numero, null)
                keySecurityLevel = SecurityLevel.SOFTWARE
                modificationTimeMs = chave.criadaEm
                authorizations =
                    buildList {
                        val regras = chave.regras
                        add(autorizacao(Tag.ALGORITHM, KeyParameterValue.algorithm(Algorithm.AES)))
                        add(autorizacao(Tag.KEY_SIZE, KeyParameterValue.integer(regras.bits)))
                        regras.finalidades.forEach { add(autorizacao(Tag.PURPOSE, KeyParameterValue.keyPurpose(it))) }
                        add(autorizacao(Tag.BLOCK_MODE, KeyParameterValue.blockMode(BlockMode.GCM)))
                        add(autorizacao(Tag.PADDING, KeyParameterValue.paddingMode(PaddingMode.NONE)))
                        add(autorizacao(Tag.MIN_MAC_LENGTH, KeyParameterValue.integer(regras.menorEtiqueta)))
                        if (regras.ivDoApp) add(autorizacao(Tag.CALLER_NONCE, KeyParameterValue.boolValue(true)))
                        add(autorizacao(Tag.NO_AUTH_REQUIRED, KeyParameterValue.boolValue(true)))
                        add(autorizacao(Tag.ORIGIN, KeyParameterValue.origin(KeyOrigin.GENERATED)))
                    }.toTypedArray()
            }

        private fun comecar(
            regras: RegrasDaChave,
            segredo: ByteArray,
            parametros: Array<KeyParameter>,
        ): CreateOperationResponse {
            fun pedido(etiqueta: Int): KeyParameterValue? = parametros.firstOrNull { it.tag == etiqueta }?.value
            val finalidade = pedido(Tag.PURPOSE)?.keyPurpose
            if (finalidade !in regras.finalidades) recusar(ErrorCode.INCOMPATIBLE_PURPOSE, "a chave não é para $finalidade")
            if (pedido(Tag.BLOCK_MODE)?.blockMode != BlockMode.GCM) recusar(ErrorCode.INCOMPATIBLE_BLOCK_MODE, "só GCM")
            if (pedido(Tag.PADDING)?.paddingMode != PaddingMode.NONE) recusar(ErrorCode.INCOMPATIBLE_PADDING_MODE, "preenchimento")
            val etiqueta = pedido(Tag.MAC_LENGTH)?.integer ?: recusar(ErrorCode.MISSING_MAC_LENGTH, "sem o tamanho da etiqueta")
            if (etiqueta % BITS_DO_BYTE != 0 ||
                etiqueta > MAIOR_ETIQUETA
            ) {
                recusar(ErrorCode.UNSUPPORTED_MAC_LENGTH, "etiqueta de $etiqueta bits")
            }
            if (etiqueta < regras.menorEtiqueta) recusar(ErrorCode.INVALID_MAC_LENGTH, "etiqueta de $etiqueta bits")
            val cifrar = finalidade == KeyPurpose.ENCRYPT
            val doApp = pedido(Tag.NONCE)?.blob
            if (cifrar && doApp != null && !regras.ivDoApp) recusar(ErrorCode.CALLER_NONCE_PROHIBITED, "o IV é do cofre")
            if (!cifrar && doApp == null) recusar(ErrorCode.MISSING_NONCE, "decifrar sem o IV")
            if (doApp != null && doApp.size != TAMANHO_DO_IV) recusar(ErrorCode.INVALID_NONCE, "IV de ${doApp.size} bytes")
            val iv = doApp ?: ByteArray(TAMANHO_DO_IV).also(SecureRandom()::nextBytes)
            // Pelo nome do provedor: o AndroidKeyStore também atende este modo, e chama este serviço.
            val cifra = Cipher.getInstance("AES/GCM/NoPadding", "AndroidOpenSSL")
            cifra
                .init(
                    if (cifrar) Cipher.ENCRYPT_MODE else Cipher.DECRYPT_MODE,
                    SecretKeySpec(segredo, "AES"),
                    GCMParameterSpec(etiqueta, iv),
                )
            return CreateOperationResponse().apply {
                iOperation = Operacao(cifra)
                parameters =
                    KeyParameters().apply {
                        keyParameter = if (cifrar) arrayOf(parametro(Tag.NONCE, KeyParameterValue.blob(iv))) else emptyArray()
                    }
            }
        }
    }
}
