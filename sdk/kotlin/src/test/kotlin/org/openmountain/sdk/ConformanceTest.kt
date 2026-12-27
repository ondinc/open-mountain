package org.openmountain.sdk

import org.json.JSONObject
import java.io.File
import javax.crypto.AEADBadTagException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

class ConformanceTest {
    private fun loadVectors(): JSONObject {
        val candidates = listOf(
            File("../../docs/test-vectors/omb-v0.1.json"),
            File("docs/test-vectors/omb-v0.1.json"),
        )
        val file = candidates.firstOrNull { it.exists() }
            ?: error("Could not locate docs/test-vectors/omb-v0.1.json from ${File(".").absolutePath}")
        return JSONObject(file.readText(Charsets.UTF_8))
    }

    @Test
    fun decryptsSharedE2eeVectorAndRejectsTamperedAad() {
        val vec = loadVectors()
        val sandbox = vec.getJSONObject("ombSandbox")
        val e2ee = vec.getJSONObject("ombE2ee")

        val aad = String(
            OmbCrypto.buildAad(e2ee.getString("issuerId"), e2ee.getString("eidHex")),
            Charsets.UTF_8,
        )
        assertEquals(e2ee.getString("aad"), aad)

        val openedBytes = OmbCrypto.decryptSighting(
            issuerId = e2ee.getString("issuerId"),
            eidHex = e2ee.getString("eidHex"),
            recipientPrivateKeyB64 = sandbox.getString("privateKeyB64"),
            recipientPublicKeyB64 = sandbox.getString("publicKeyB64"),
            sealedB64 = e2ee.getString("sealedB64"),
        )
        val opened = JSONObject(String(openedBytes, Charsets.UTF_8))
        val expected = e2ee.getJSONObject("expectedPlaintext")
        assertEquals(expected.getInt("v"), opened.getInt("v"))
        assertEquals(expected.getDouble("lat"), opened.getDouble("lat"), 1e-6)
        assertEquals(expected.getDouble("lon"), opened.getDouble("lon"), 1e-6)
        assertEquals(expected.getLong("observedAtMs"), opened.getLong("observedAtMs"))

        // Roundtrip
        val sampleJson = """{"v":1,"lat":35.3606,"lon":138.7274,"observedAtMs":1766750000000}"""
        val sealed = OmbCrypto.encryptSighting(
            issuerId = "0001",
            eidHex = "aabbccddeeff0011",
            recipientPublicKeyB64 = sandbox.getString("publicKeyB64"),
            plaintextJsonUtf8 = sampleJson.toByteArray(Charsets.UTF_8),
        )
        val roundtripped = String(
            OmbCrypto.decryptSighting(
                issuerId = "0001",
                eidHex = "aabbccddeeff0011",
                recipientPrivateKeyB64 = sandbox.getString("privateKeyB64"),
                recipientPublicKeyB64 = sandbox.getString("publicKeyB64"),
                sealedB64 = sealed,
            ),
            Charsets.UTF_8,
        )
        assertEquals(sampleJson, roundtripped)

        // Mismatched AAD must fail authentication
        assertFailsWith<AEADBadTagException> {
            OmbCrypto.decryptSighting(
                issuerId = "0100",
                eidHex = "aabbccddeeff0011",
                recipientPrivateKeyB64 = sandbox.getString("privateKeyB64"),
                recipientPublicKeyB64 = sandbox.getString("publicKeyB64"),
                sealedB64 = sealed,
            )
        }
    }

    @Test
    fun verifiesBlePacketsAndLegacyIBeaconMapping() {
        val vec = loadVectors()
        val arr = vec.getJSONArray("ombBlePackets")
        assertTrue(arr.length() > 0)
        for (i in 0 until arr.length()) {
            val item = arr.getJSONObject(i)
            val pkt = OmbPacket(
                version = item.getInt("version"),
                flags = item.getInt("flags"),
                issuerIdHex = item.getString("issuerId"),
                eidHex = item.getString("eidHex"),
            )
            val raw = OmbPacketCodec.encode(pkt)
            val hex = raw.joinToString("") { "%02x".format(it.toInt() and 0xff) }
            assertEquals(item.getString("payloadHex"), hex)

            val decoded = OmbPacketCodec.decode(raw)
            assertEquals(pkt, decoded)

            val localName = OmbPacketCodec.formatLocalName(pkt)
            assertEquals(item.getString("localName"), localName)
            assertEquals(pkt, OmbPacketCodec.parseLocalName(localName))

            val ib = assertNotNull(OmbPacketCodec.deriveLegacyIBeacon(pkt.eidHex))
            assertEquals(item.getInt("legacyIbeaconMajor"), ib.major)
            assertEquals(item.getInt("legacyIbeaconMinor"), ib.minor)
        }
    }

    @Test
    fun verifiesOmsGridQuantization() {
        val vec = loadVectors()
        val arr = vec.getJSONObject("omsGrid").getJSONArray("quantize")
        assertTrue(arr.length() > 0)
        for (i in 0 until arr.length()) {
            val q = arr.getJSONObject(i)
            val (latIdx, lonIdx) = OmsGrid.quantize(q.getDouble("lat"), q.getDouble("lon"))
            assertEquals(q.getInt("latIdx"), latIdx)
            assertEquals(q.getInt("lonIdx"), lonIdx)
            assertEquals(q.getString("id"), OmsGrid.cellId(latIdx, lonIdx))
        }
    }
}
