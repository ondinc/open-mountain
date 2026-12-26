package org.openmountain.sdk

data class OmbPacket(
    val version: Int = 1,
    val flags: Int = 0,
    val issuerIdHex: String,
    val eidHex: String,
)

data class KyoceraIBeaconIds(
    val major: Int,
    val minor: Int,
) {
    val majorHex: String get() = "%04X".format(major)
    val minorHex: String get() = "%04X".format(minor)
}

object OmbPacketCodec {
    const val SPEC_VERSION = "0.1"
    const val SERVICE_UUID = "4f4d4201-4f4d-4e00-8000-000000000001"
    const val CHARACTERISTIC_UUID = "4f4d4201-4f4d-4e00-8000-000000000002"
    const val LEGACY_IBUKI_IBEACON_UUID = "1571080f-fb18-4dd1-99c0-082cb6cb3d44"
    const val ENC_SCHEME = "omb-x25519-aes256gcm-v1"

    private val ISSUER_RE = Regex("^[0-9a-f]{4}$")
    private val EID16_RE = Regex("^[0-9a-f]{16}$")

    fun normalizeIssuerId(raw: String): String? {
        val clean = raw.trim().lowercase().removePrefix("0x")
        if (!ISSUER_RE.matches(clean)) return null
        val n = clean.toInt(16)
        return if (n in 0x0001..0xfeff) clean else null
    }

    fun normalizeEidHex(raw: String): String? {
        val clean = raw.trim().lowercase()
        if (EID16_RE.matches(clean)) return clean
        if (clean.matches(Regex("^ib:[0-9a-f]{4}:[0-9a-f]{4}$"))) return clean
        return null
    }

    fun encode(packet: OmbPacket): ByteArray {
        val issuer = normalizeIssuerId(packet.issuerIdHex)
            ?: throw IllegalArgumentException("Invalid issuerId: ${packet.issuerIdHex}")
        val eid = packet.eidHex.trim().lowercase()
        require(EID16_RE.matches(eid)) { "Expected 16 hex char eidHex" }
        val issuerInt = issuer.toInt(16)
        val out = ByteArray(12)
        out[0] = (packet.version and 0xff).toByte()
        out[1] = (packet.flags and 0xff).toByte()
        out[2] = ((issuerInt shr 8) and 0xff).toByte()
        out[3] = (issuerInt and 0xff).toByte()
        val eidBytes = hexToBytes(eid)
        System.arraycopy(eidBytes, 0, out, 4, 8)
        return out
    }

    fun decode(bytes: ByteArray): OmbPacket {
        require(bytes.size == 12) { "Expected 12-byte OMB BLE payload" }
        val issuerInt = ((bytes[2].toInt() and 0xff) shl 8) or (bytes[3].toInt() and 0xff)
        val issuerHex = "%04x".format(issuerInt)
        require(normalizeIssuerId(issuerHex) != null) { "Out-of-range issuerId: $issuerHex" }
        val eidHex = bytesToHex(bytes, 4, 12)
        return OmbPacket(
            version = bytes[0].toInt() and 0xff,
            flags = bytes[1].toInt() and 0xff,
            issuerIdHex = issuerHex,
            eidHex = eidHex,
        )
    }

    fun formatLocalName(packet: OmbPacket): String =
        "OMB:${packet.issuerIdHex.lowercase()}:${packet.eidHex.lowercase()}"

    fun parseLocalName(name: String): OmbPacket? {
        val parts = name.trim().split(":")
        if (parts.size != 3 || !parts[0].equals("OMB", ignoreCase = true)) return null
        val issuer = normalizeIssuerId(parts[1]) ?: return null
        val eid = parts[2].lowercase()
        if (!EID16_RE.matches(eid)) return null
        return OmbPacket(version = 1, flags = 0, issuerIdHex = issuer, eidHex = eid)
    }

    fun deriveKyoceraIBeacon(eidHex: String): KyoceraIBeaconIds? {
        val clean = eidHex.trim().lowercase()
        if (!EID16_RE.matches(clean)) return null
        val b = hexToBytes(clean)
        val major = 0xc000 or (((b[0].toInt() and 0x3f) shl 8) or (b[1].toInt() and 0xff))
        val minor = ((b[2].toInt() and 0xff) shl 8) or (b[3].toInt() and 0xff)
        return KyoceraIBeaconIds(major = major, minor = minor)
    }

    private fun hexToBytes(hex: String): ByteArray {
        val out = ByteArray(hex.length / 2)
        for (i in out.indices) {
            out[i] = hex.substring(i * 2, i * 2 + 2).toInt(16).toByte()
        }
        return out
    }

    private fun bytesToHex(bytes: ByteArray, start: Int, end: Int): String {
        val sb = StringBuilder((end - start) * 2)
        for (i in start until end) {
            sb.append("%02x".format(bytes[i].toInt() and 0xff))
        }
        return sb.toString()
    }
}
