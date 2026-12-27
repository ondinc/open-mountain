import Foundation
import XCTest
@testable import OpenMountainKit

private struct SharedVectors: Decodable {
    struct Sandbox: Decodable {
        let issuerId: String
        let publicKeyB64: String
        let privateKeyB64: String
    }
    struct OmbE2ee: Decodable {
        let issuerId: String
        let eidHex: String
        let aad: String
        let sealedB64: String
        let expectedPlaintext: OmbPlaintextPayload
    }
    struct BleVector: Decodable {
        let version: UInt8
        let flags: UInt8
        let issuerId: String
        let eidHex: String
        let payloadHex: String
        let localName: String
        let legacyIbeaconMajor: UInt16
        let legacyIbeaconMinor: UInt16
    }
    struct QuantizeVector: Decodable {
        let lat: Double
        let lon: Double
        let latIdx: Int
        let lonIdx: Int
        let id: String
    }
    struct OmsGridVectors: Decodable {
        let quantize: [QuantizeVector]
    }
    let ombSandbox: Sandbox
    let ombE2ee: OmbE2ee
    let ombBlePackets: [BleVector]
    let omsGrid: OmsGridVectors
}

final class OpenMountainKitTests: XCTestCase {
    private func loadVectors() throws -> SharedVectors {
        let testsDir = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        let repoRoot = testsDir
            .deletingLastPathComponent() // Tests
            .deletingLastPathComponent() // swift
            .deletingLastPathComponent() // sdk
            .deletingLastPathComponent() // repo root
        let url = repoRoot.appendingPathComponent("docs/test-vectors/omb-v0.1.json")
        let data = try Data(contentsOf: url)
        return try JSONDecoder().decode(SharedVectors.self, from: data)
    }

    func testDecryptsSharedCrossLanguageVector() throws {
        let vec = try loadVectors()
        let aad = String(data: OmbCrypto.buildAad(issuerId: vec.ombE2ee.issuerId, eidHex: vec.ombE2ee.eidHex), encoding: .utf8)
        XCTAssertEqual(aad, vec.ombE2ee.aad)

        let decrypted = try OmbCrypto.decryptSighting(
            issuerId: vec.ombE2ee.issuerId,
            eidHex: vec.ombE2ee.eidHex,
            recipientPrivateKeyB64: vec.ombSandbox.privateKeyB64,
            recipientPublicKeyB64: vec.ombSandbox.publicKeyB64,
            sealedB64: vec.ombE2ee.sealedB64
        )
        XCTAssertEqual(decrypted, vec.ombE2ee.expectedPlaintext)
    }

    func testEncryptDecryptRoundtripAndAadRejection() throws {
        let payload = OmbPlaintextPayload(
            lat: 35.3606,
            lon: 138.7274,
            accuracyM: 8.5,
            observedAtMs: 1_766_750_000_000,
            rssi: -71,
            observerKind: "app"
        )
        let sealed = try OmbCrypto.encryptSighting(
            issuerId: "0001",
            eidHex: "aabbccddeeff0011",
            recipientPublicKeyB64: OmbCrypto.sandboxPublicKeyB64,
            payload: payload
        )
        let opened = try OmbCrypto.decryptSighting(
            issuerId: "0001",
            eidHex: "aabbccddeeff0011",
            recipientPrivateKeyB64: OmbCrypto.sandboxPrivateKeyB64,
            recipientPublicKeyB64: OmbCrypto.sandboxPublicKeyB64,
            sealedB64: sealed
        )
        XCTAssertEqual(opened, payload)

        XCTAssertThrowsError(try OmbCrypto.decryptSighting(
            issuerId: "0100",
            eidHex: "aabbccddeeff0011",
            recipientPrivateKeyB64: OmbCrypto.sandboxPrivateKeyB64,
            recipientPublicKeyB64: OmbCrypto.sandboxPublicKeyB64,
            sealedB64: sealed
        ))
        XCTAssertThrowsError(try OmbCrypto.decryptSighting(
            issuerId: "0001",
            eidHex: "fedcba9876543210",
            recipientPrivateKeyB64: OmbCrypto.sandboxPrivateKeyB64,
            recipientPublicKeyB64: OmbCrypto.sandboxPublicKeyB64,
            sealedB64: sealed
        ))
    }

    func testBlePacketAndLegacyIBeaconMapping() throws {
        let vec = try loadVectors()
        for item in vec.ombBlePackets {
            let pkt = OmbPacket(version: item.version, flags: item.flags, issuerIdHex: item.issuerId, eidHex: item.eidHex)
            let raw = try OmbCrypto.encodeBlePayload(pkt)
            XCTAssertEqual(OmbCrypto.bytesToHex(raw), item.payloadHex)
            let decoded = try OmbCrypto.decodeBlePayload(raw)
            XCTAssertEqual(decoded, pkt)
            XCTAssertEqual(OmbCrypto.formatLocalName(pkt), item.localName)
            XCTAssertEqual(OmbCrypto.parseLocalName(item.localName), OmbPacket(version: 1, flags: 0, issuerIdHex: item.issuerId, eidHex: item.eidHex))

            let ib = try XCTUnwrap(OmbCrypto.deriveLegacyIBeacon(eidHex: item.eidHex))
            XCTAssertEqual(ib.major, item.legacyIbeaconMajor)
            XCTAssertEqual(ib.minor, item.legacyIbeaconMinor)
        }
    }

    func testOmsGridQuantizationAndAggregation() throws {
        let vec = try loadVectors()
        for q in vec.omsGrid.quantize {
            let res = OmsGrid.quantize(lat: q.lat, lon: q.lon)
            XCTAssertEqual(res.latIdx, q.latIdx)
            XCTAssertEqual(res.lonIdx, q.lonIdx)
            XCTAssertEqual(OmsGrid.cellId(latIdx: res.latIdx, lonIdx: res.lonIdx), q.id)
        }

        let samples = [
            OmsSample(lat: 35.0, lon: 135.0, reachable: true, carrier: "docomo", dbm: -90),
            OmsSample(lat: 35.0005, lon: 135.0, reachable: true, carrier: "docomo", dbm: -92),
            OmsSample(lat: 35.01, lon: 135.01, reachable: true, carrier: "docomo", radio: "lte", dbm: -95),
            OmsSample(lat: 35.01, lon: 135.01, reachable: true, carrier: "docomo", radio: "lte", dbm: -97),
            OmsSample(lat: 35.01, lon: 135.01, reachable: false, carrier: "docomo", radio: "none"),
            OmsSample(lat: 35.01, lon: 135.01, reachable: true, carrier: "docomo", radio: "5g", dbm: -80),
            OmsSample(lat: 35.02, lon: 135.02, reachable: true, carrier: "docomo", dbm: -88),
        ]
        let (deltas, accepted, trimmed) = OmsGrid.aggregateRawSamples(samples)
        XCTAssertEqual(trimmed, 3)
        XCTAssertEqual(accepted, 3)
        XCTAssertEqual(deltas.count, 1)
        XCTAssertEqual(deltas[0].sampleCount, 3)
        XCTAssertEqual(deltas[0].reachableCount, 2)
        XCTAssertEqual(deltas[0].offlineCount, 1)
        XCTAssertEqual(deltas[0].dbmSum, -192)
    }
}
