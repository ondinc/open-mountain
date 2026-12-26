import Foundation
import Network

public struct OmbIssuerDirectoryResponse: Codable, Sendable {
    public let specVersion: String
    public let encScheme: String
    public let ttlHours: Int
    public let issuers: [OmbIssuerInfo]
}

public struct OmbIssuerInfo: Codable, Sendable {
    public let issuerId: String
    public let name: String
    public let websiteUrl: String?
    public let keyId: String
    public let publicKeyB64: String
    public let encScheme: String
    public let isSandbox: Bool
    public let status: String
    public let updatedAt: String
}

public struct OmbSightingSubmission: Codable, Sendable {
    public let issuerId: String
    public let eidHex: String
    public let keyId: String?
    public let encScheme: String?
    public let sealedB64: String
    public let observedBucket: String?

    public init(
        issuerId: String,
        eidHex: String,
        keyId: String? = nil,
        encScheme: String? = OmbCrypto.encScheme,
        sealedB64: String,
        observedBucket: String? = nil
    ) {
        self.issuerId = issuerId
        self.eidHex = eidHex
        self.keyId = keyId
        self.encScheme = encScheme
        self.sealedB64 = sealedB64
        self.observedBucket = observedBucket
    }
}

public final class OpenMountainClient: Sendable {
    public let baseURL: URL
    private let session: URLSession

    public init(
        baseURL: URL = URL(string: "https://openmountain.org")!,
        session: URLSession = .shared
    ) {
        self.baseURL = baseURL
        self.session = session
    }

    public func fetchSignalTileGeoJSON(
        z: Int,
        x: Int,
        y: Int,
        carrier: String = "all"
    ) async throws -> Data {
        var comps = URLComponents(
            url: baseURL.appendingPathComponent("api/v1/oms/tiles/\(z)/\(x)/\(y).geojson"),
            resolvingAgainstBaseURL: false
        )!
        comps.queryItems = [URLQueryItem(name: "carrier", value: carrier)]
        let (data, response) = try await session.data(from: comps.url!)
        try Self.ensureOK(response)
        return data
    }

    public func fetchOmbIssuers() async throws -> OmbIssuerDirectoryResponse {
        let url = baseURL.appendingPathComponent("api/v1/omb/issuers")
        let (data, response) = try await session.data(from: url)
        try Self.ensureOK(response)
        return try JSONDecoder().decode(OmbIssuerDirectoryResponse.self, from: data)
    }

    public func submitOmbSightings(
        _ sightings: [OmbSightingSubmission],
        bearerToken: String? = nil
    ) async throws -> Data {
        var req = URLRequest(url: baseURL.appendingPathComponent("api/v1/omb/sightings"))
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        if let token = bearerToken, !token.isEmpty {
            req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        }
        req.httpBody = try JSONEncoder().encode(["sightings": sightings])
        let (data, response) = try await session.data(for: req)
        try Self.ensureOK(response)
        return data
    }

    public func pushOmsCells(
        _ cells: [OmsCellDelta],
        bearerToken: String
    ) async throws -> Data {
        var req = URLRequest(url: baseURL.appendingPathComponent("api/v1/signal/ingest"))
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.setValue("Bearer \(bearerToken)", forHTTPHeaderField: "Authorization")
        req.httpBody = try JSONEncoder().encode(["cells": cells])
        let (data, response) = try await session.data(for: req)
        try Self.ensureOK(response)
        return data
    }

    private static func ensureOK(_ response: URLResponse) throws {
        guard let http = response as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            throw URLError(.badServerResponse)
        }
    }
}

/// Public-API connectivity probe for iOS (uses `Network.NWPathMonitor` only; no private APIs).
public final class OmsConnectivityProbe {
    private let monitor = NWPathMonitor()
    private let queue = DispatchQueue(label: "org.openmountain.nwpath")
    public var onChange: ((_ reachable: Bool, _ isCellular: Bool) -> Void)?

    public init() {}

    public func start() {
        monitor.pathUpdateHandler = { [weak self] path in
            let reachable = path.status == .satisfied
            let isCellular = path.usesInterfaceType(.cellular)
            self?.onChange?(reachable, isCellular)
        }
        monitor.start(queue: queue)
    }

    public func stop() {
        monitor.cancel()
    }
}
