import CryptoKit
import Foundation

public struct OmbPlaintextPayload: Codable, Equatable, Sendable {
    public let v: Int
    public let lat: Double
    public let lon: Double
    public let accuracyM: Double?
    public let observedAtMs: Int64
    public let rssi: Double?
    public let observerKind: String?

    public init(
        v: Int = 1,
        lat: Double,
        lon: Double,
        accuracyM: Double? = nil,
        observedAtMs: Int64,
        rssi: Double? = nil,
        observerKind: String? = nil
    ) {
        self.v = v
        self.lat = lat
        self.lon = lon
        self.accuracyM = accuracyM
        self.observedAtMs = observedAtMs
        self.rssi = rssi
        self.observerKind = observerKind
    }
}

public struct OmbPacket: Equatable, Sendable {
    public let version: UInt8
    public let flags: UInt8
    public let issuerIdHex: String
    public let eidHex: String

    public init(version: UInt8 = 1, flags: UInt8 = 0, issuerIdHex: String, eidHex: String) {
        self.version = version
        self.flags = flags
        self.issuerIdHex = issuerIdHex.lowercased()
        self.eidHex = eidHex.lowercased()
    }
}

public struct KyoceraIBeaconIds: Equatable, Sendable {
    public let major: UInt16
    public let minor: UInt16

    public var majorHex: String { String(format: "%04X", major) }
    public var minorHex: String { String(format: "%04X", minor) }
}

public enum OmbError: Error, LocalizedError, Equatable {
    case invalidIssuerId
    case invalidEidHex
    case invalidKeyLength
    case invalidSealedPayload
    case invalidBlePayload
    case encryptionFailed

    public var errorDescription: String? {
        switch self {
        case .invalidIssuerId: return "Invalid OMB issuerId (expected 4 hex chars 0001..feff)"
        case .invalidEidHex: return "Invalid OMB eidHex (expected 16 hex chars or ib:XXXX:YYYY)"
        case .invalidKeyLength: return "X25519 key must decode to 32 raw bytes"
        case .invalidSealedPayload: return "Invalid base64 sealed payload or length"
        case .invalidBlePayload: return "Invalid 12-byte OMB BLE payload"
        case .encryptionFailed: return "OMB AES-256-GCM sealing failed"
        }
    }
}

public enum OmbCrypto {
    public static let specVersion = "0.1"
    public static let serviceUUID = "4f4d4201-4f4d-4e00-8000-000000000001"
    public static let characteristicUUID = "4f4d4201-4f4d-4e00-8000-000000000002"
    public static let legacyIbukiIBeaconUUID = "1571080f-fb18-4dd1-99c0-082cb6cb3d44"
    public static let encScheme = "omb-x25519-aes256gcm-v1"

    public static let sandboxIssuerId = "0001"
    public static let sandboxKeyId = "sandbox-k1"
    /// Intentionally public test-only keypair for issuer 0x0001. NEVER use for real hiker locations.
    public static let sandboxPublicKeyB64 = "2dFAcml9VP1lgY5FkP/HjhWTx7kFujXk3eGdP6pQO2I="
    public static let sandboxPrivateKeyB64 = "8C/sCzQSy9/+IfC8goUBglIq4vlYPFNYJsh2nuaj0XE="

    public static let minSealedBytes = 60 // ephPub(32) + nonce(12) + tag(16)
    public static let maxSealedBytes = 2048

    public static func normalizeIssuerId(_ raw: String) -> String? {
        var cleaned = raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if cleaned.hasPrefix("0x") { cleaned.removeFirst(2) }
        guard cleaned.count == 4, let value = UInt16(cleaned, radix: 16), (0x0001...0xfeff).contains(value) else {
            return nil
        }
        return cleaned
    }

    public static func normalizeEidHex(_ raw: String) -> String? {
        let cleaned = raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if cleaned.count == 16 && cleaned.allSatisfy({ $0.isHexDigit }) {
            return cleaned
        }
        if cleaned.count == 12 && cleaned.hasPrefix("ib:") {
            let parts = cleaned.split(separator: ":")
            if parts.count == 3, parts[1].count == 4, parts[2].count == 4,
               parts[1].allSatisfy({ $0.isHexDigit }), parts[2].allSatisfy({ $0.isHexDigit }) {
                return cleaned
            }
        }
        return nil
    }

    public static func buildAad(issuerId: String, eidHex: String) -> Data {
        Data("omb-v0.1|\(issuerId.lowercased())|\(eidHex.lowercased())".utf8)
    }

    /// Encrypts using `omb-x25519-aes256gcm-v1`.
    /// Wire layout: `ephPub(32) || nonce(12) || tag(16) || ciphertext` (NOT CryptoKit `.combined`).
    public static func encryptSighting(
        issuerId rawIssuerId: String,
        eidHex rawEidHex: String,
        recipientPublicKeyB64: String,
        payload: OmbPlaintextPayload
    ) throws -> String {
        guard let issuerId = normalizeIssuerId(rawIssuerId) else { throw OmbError.invalidIssuerId }
        guard let eidHex = normalizeEidHex(rawEidHex) else { throw OmbError.invalidEidHex }
        guard let recipientPubRaw = Data(base64Encoded: recipientPublicKeyB64.trimmingCharacters(in: .whitespacesAndNewlines)),
              recipientPubRaw.count == 32 else {
            throw OmbError.invalidKeyLength
        }

        let recipientPub = try Curve25519.KeyAgreement.PublicKey(rawRepresentation: recipientPubRaw)
        let ephPriv = Curve25519.KeyAgreement.PrivateKey()
        let ephPubRaw = ephPriv.publicKey.rawRepresentation
        let sharedSecret = try ephPriv.sharedSecretFromKeyAgreement(with: recipientPub)

        let aad = buildAad(issuerId: issuerId, eidHex: eidHex)
        var salt = Data(capacity: 64)
        salt.append(ephPubRaw)
        salt.append(recipientPubRaw)

        let symmetricKey = sharedSecret.hkdfDerivedSymmetricKey(
            using: SHA256.self,
            salt: salt,
            sharedInfo: aad,
            outputByteCount: 32
        )

        let plaintext = try JSONEncoder().encode(payload)
        let nonce = AES.GCM.Nonce()
        let sealedBox = try AES.GCM.seal(plaintext, using: symmetricKey, nonce: nonce, authenticating: aad)

        var out = Data(capacity: 32 + 12 + 16 + sealedBox.ciphertext.count)
        out.append(ephPubRaw)
        out.append(Data(sealedBox.nonce))
        out.append(sealedBox.tag)
        out.append(sealedBox.ciphertext)
        return out.base64EncodedString()
    }

    public static func decryptSighting(
        issuerId rawIssuerId: String,
        eidHex rawEidHex: String,
        recipientPrivateKeyB64: String,
        recipientPublicKeyB64: String,
        sealedB64: String
    ) throws -> OmbPlaintextPayload {
        guard let issuerId = normalizeIssuerId(rawIssuerId) else { throw OmbError.invalidIssuerId }
        guard let eidHex = normalizeEidHex(rawEidHex) else { throw OmbError.invalidEidHex }
        guard let recipientPrivRaw = Data(base64Encoded: recipientPrivateKeyB64.trimmingCharacters(in: .whitespacesAndNewlines)),
              recipientPrivRaw.count == 32,
              let recipientPubRaw = Data(base64Encoded: recipientPublicKeyB64.trimmingCharacters(in: .whitespacesAndNewlines)),
              recipientPubRaw.count == 32 else {
            throw OmbError.invalidKeyLength
        }
        guard let blob = Data(base64Encoded: sealedB64.trimmingCharacters(in: .whitespacesAndNewlines)),
              blob.count >= minSealedBytes, blob.count <= maxSealedBytes else {
            throw OmbError.invalidSealedPayload
        }

        let ephPubRaw = blob.subdata(in: 0..<32)
        let nonceData = blob.subdata(in: 32..<44)
        let tagData = blob.subdata(in: 44..<60)
        let ciphertextData = blob.subdata(in: 60..<blob.count)

        let ephPub = try Curve25519.KeyAgreement.PublicKey(rawRepresentation: ephPubRaw)
        let recipientPriv = try Curve25519.KeyAgreement.PrivateKey(rawRepresentation: recipientPrivRaw)
        let sharedSecret = try recipientPriv.sharedSecretFromKeyAgreement(with: ephPub)

        let aad = buildAad(issuerId: issuerId, eidHex: eidHex)
        var salt = Data(capacity: 64)
        salt.append(ephPubRaw)
        salt.append(recipientPubRaw)

        let symmetricKey = sharedSecret.hkdfDerivedSymmetricKey(
            using: SHA256.self,
            salt: salt,
            sharedInfo: aad,
            outputByteCount: 32
        )

        let nonce = try AES.GCM.Nonce(data: nonceData)
        let sealedBox = try AES.GCM.SealedBox(nonce: nonce, ciphertext: ciphertextData, tag: tagData)
        let plaintext = try AES.GCM.open(sealedBox, using: symmetricKey, authenticating: aad)
        return try JSONDecoder().decode(OmbPlaintextPayload.self, from: plaintext)
    }

    public static func encodeBlePayload(_ packet: OmbPacket) throws -> Data {
        guard let issuerId = normalizeIssuerId(packet.issuerIdHex),
              let issuerInt = UInt16(issuerId, radix: 16) else {
            throw OmbError.invalidIssuerId
        }
        guard let eidBytes = hexToBytes(packet.eidHex), eidBytes.count == 8 else {
            throw OmbError.invalidEidHex
        }
        var data = Data(capacity: 12)
        data.append(packet.version)
        data.append(packet.flags)
        data.append(UInt8((issuerInt >> 8) & 0xff))
        data.append(UInt8(issuerInt & 0xff))
        data.append(contentsOf: eidBytes)
        return data
    }

    public static func decodeBlePayload(_ data: Data) throws -> OmbPacket {
        guard data.count == 12 else { throw OmbError.invalidBlePayload }
        let bytes = [UInt8](data)
        let version = bytes[0]
        let flags = bytes[1]
        let issuerInt = (UInt16(bytes[2]) << 8) | UInt16(bytes[3])
        let issuerIdHex = String(format: "%04x", issuerInt)
        guard normalizeIssuerId(issuerIdHex) != nil else { throw OmbError.invalidIssuerId }
        let eidHex = bytes[4..<12].map { String(format: "%02x", $0) }.joined()
        return OmbPacket(version: version, flags: flags, issuerIdHex: issuerIdHex, eidHex: eidHex)
    }

    public static func formatLocalName(_ packet: OmbPacket) -> String {
        "OMB:\(packet.issuerIdHex.lowercased()):\(packet.eidHex.lowercased())"
    }

    public static func parseLocalName(_ name: String) -> OmbPacket? {
        let parts = name.trimmingCharacters(in: .whitespacesAndNewlines).split(separator: ":")
        guard parts.count == 3, parts[0].uppercased() == "OMB" else { return nil }
        guard let issuer = normalizeIssuerId(String(parts[1])),
              let eid = normalizeEidHex(String(parts[2])),
              eid.count == 16 else {
            return nil
        }
        return OmbPacket(version: 1, flags: 0, issuerIdHex: issuer, eidHex: eid)
    }

    public static func deriveKyoceraIBeacon(eidHex: String) -> KyoceraIBeaconIds? {
        guard let bytes = hexToBytes(eidHex), bytes.count == 8 else { return nil }
        let major = 0xc000 | ((UInt16(bytes[0] & 0x3f) << 8) | UInt16(bytes[1]))
        let minor = (UInt16(bytes[2]) << 8) | UInt16(bytes[3])
        return KyoceraIBeaconIds(major: major, minor: minor)
    }

    public static func bytesToHex(_ data: Data) -> String {
        data.map { String(format: "%02x", $0) }.joined()
    }

    public static func hexToBytes(_ hex: String) -> [UInt8]? {
        let clean = hex.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard clean.count % 2 == 0 else { return nil }
        var out: [UInt8] = []
        out.reserveCapacity(clean.count / 2)
        var idx = clean.startIndex
        while idx < clean.endIndex {
            let next = clean.index(idx, offsetBy: 2)
            guard let byte = UInt8(clean[idx..<next], radix: 16) else { return nil }
            out.append(byte)
            idx = next
        }
        return out
    }
}
