package org.openmountain.sdk

import java.security.KeyFactory
import java.security.KeyPairGenerator
import java.security.SecureRandom
import java.security.spec.PKCS8EncodedKeySpec
import java.security.spec.X509EncodedKeySpec
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.KeyAgreement
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * Zero-dependency OMB v0.1 E2EE sealing (`omb-x25519-aes256gcm-v1`).
 * Wire format: `ephPub(32) || nonce(12) || tag(16) || ciphertext`.
 * Requires JDK 17+ / Android API 33+ for JCA X25519.
 */
object OmbCrypto {
    private val X25519_SPKI_PREFIX = byteArrayOf(
        0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x6e, 0x03, 0x21, 0x00,
    )
    private val X25519_PKCS8_PREFIX = byteArrayOf(
        0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x6e, 0x04, 0x22, 0x04, 0x20,
    )
    private val rng = SecureRandom()

    fun buildAad(issuerId: String, eidHex: String): ByteArray =
        "omb-v0.1|${issuerId.lowercase()}|${eidHex.lowercase()}".toByteArray(Charsets.UTF_8)

    fun encryptSighting(
        issuerId: String,
        eidHex: String,
        recipientPublicKeyB64: String,
        plaintextJsonUtf8: ByteArray,
    ): String {
        val normIssuer = OmbPacketCodec.normalizeIssuerId(issuerId)
            ?: throw IllegalArgumentException("Invalid issuerId")
        val normEid = OmbPacketCodec.normalizeEidHex(eidHex)
            ?: throw IllegalArgumentException("Invalid eidHex")
        val recipientPubRaw = Base64.getDecoder().decode(recipientPublicKeyB64.trim())
        require(recipientPubRaw.size == 32) { "recipientPublicKeyB64 must be 32 raw bytes" }

        val kf = KeyFactory.getInstance("X25519")
        val recipientPub = kf.generatePublic(X509EncodedKeySpec(X25519_SPKI_PREFIX + recipientPubRaw))
        val kpg = KeyPairGenerator.getInstance("X25519")
        val eph = kpg.generateKeyPair()
        val ephEncoded = eph.public.encoded
        val ephPubRaw = ephEncoded.copyOfRange(ephEncoded.size - 32, ephEncoded.size)

        val ka = KeyAgreement.getInstance("X25519")
        ka.init(eph.private)
        ka.doPhase(recipientPub, true)
        val ss = ka.generateSecret()

        val aad = buildAad(normIssuer, normEid)
        val key = hkdfSha256(ikm = ss, salt = ephPubRaw + recipientPubRaw, info = aad, outLen = 32)
        val nonce = ByteArray(12).also { rng.nextBytes(it) }

        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, nonce))
        cipher.updateAAD(aad)
        val ctWithTag = cipher.doFinal(plaintextJsonUtf8)
        val ct = ctWithTag.copyOfRange(0, ctWithTag.size - 16)
        val tag = ctWithTag.copyOfRange(ctWithTag.size - 16, ctWithTag.size)

        return Base64.getEncoder().encodeToString(ephPubRaw + nonce + tag + ct)
    }

    fun decryptSighting(
        issuerId: String,
        eidHex: String,
        recipientPrivateKeyB64: String,
        recipientPublicKeyB64: String,
        sealedB64: String,
    ): ByteArray {
        val normIssuer = OmbPacketCodec.normalizeIssuerId(issuerId)
            ?: throw IllegalArgumentException("Invalid issuerId")
        val normEid = OmbPacketCodec.normalizeEidHex(eidHex)
            ?: throw IllegalArgumentException("Invalid eidHex")
        val blob = Base64.getDecoder().decode(sealedB64.trim())
        require(blob.size in 60..2048) { "Invalid sealed payload length" }

        val ephPubRaw = blob.copyOfRange(0, 32)
        val nonce = blob.copyOfRange(32, 44)
        val tag = blob.copyOfRange(44, 60)
        val ct = blob.copyOfRange(60, blob.size)

        val recipientPrivRaw = Base64.getDecoder().decode(recipientPrivateKeyB64.trim())
        val recipientPubRaw = Base64.getDecoder().decode(recipientPublicKeyB64.trim())
        require(recipientPrivRaw.size == 32 && recipientPubRaw.size == 32) { "X25519 keys must be 32 bytes" }

        val kf = KeyFactory.getInstance("X25519")
        val ephPub = kf.generatePublic(X509EncodedKeySpec(X25519_SPKI_PREFIX + ephPubRaw))
        val recipientPriv = kf.generatePrivate(PKCS8EncodedKeySpec(X25519_PKCS8_PREFIX + recipientPrivRaw))

        val ka = KeyAgreement.getInstance("X25519")
        ka.init(recipientPriv)
        ka.doPhase(ephPub, true)
        val ss = ka.generateSecret()

        val aad = buildAad(normIssuer, normEid)
        val key = hkdfSha256(ikm = ss, salt = ephPubRaw + recipientPubRaw, info = aad, outLen = 32)

        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, nonce))
        cipher.updateAAD(aad)
        return cipher.doFinal(ct + tag)
    }

    private fun hkdfSha256(ikm: ByteArray, salt: ByteArray, info: ByteArray, outLen: Int): ByteArray {
        val mac = Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(salt, "HmacSHA256"))
        val prk = mac.doFinal(ikm)

        mac.init(SecretKeySpec(prk, "HmacSHA256"))
        mac.update(info)
        mac.update(0x01.toByte())
        return mac.doFinal().copyOfRange(0, outLen)
    }
}
