import Foundation

public struct OmsSample: Codable, Sendable {
    public let lat: Double
    public let lon: Double
    public let reachable: Bool
    public let carrier: String?
    public let radio: String?
    public let dbm: Double?
    public let level: Double?
    public let rttMs: Double?
    public let observedDate: String?
    public let timestampMs: Double?

    public init(
        lat: Double,
        lon: Double,
        reachable: Bool,
        carrier: String? = nil,
        radio: String? = nil,
        dbm: Double? = nil,
        level: Double? = nil,
        rttMs: Double? = nil,
        observedDate: String? = nil,
        timestampMs: Double? = nil
    ) {
        self.lat = lat
        self.lon = lon
        self.reachable = reachable
        self.carrier = carrier
        self.radio = radio
        self.dbm = dbm
        self.level = level
        self.rttMs = rttMs
        self.observedDate = observedDate
        self.timestampMs = timestampMs
    }
}

public struct OmsCellDelta: Codable, Equatable, Sendable {
    public let latIdx: Int
    public let lonIdx: Int
    public let carrier: String
    public var sampleCount: Int
    public var reachableCount: Int
    public var offlineCount: Int
    public var levelSum: Int
    public var levelCount: Int
    public var dbmSum: Int
    public var dbmCount: Int
    public var rttMsSum: Int
    public var rttCount: Int
    public var radio5gCount: Int
    public var radioLteCount: Int
    public var radio3gCount: Int
    public var lastObservedDate: String
}

public enum OmsGrid {
    public static let scale: Double = 10_000.0
    public static let gridDegrees: Double = 0.0001
    public static let defaultTrimRadiusM: Double = 200.0
    public static let defaultMaxPerCell: Int = 3

    public static func quantize(lat: Double, lon: Double) -> (latIdx: Int, lonIdx: Int) {
        (Int((lat * scale).rounded()), Int((lon * scale).rounded()))
    }

    public static func cellId(latIdx: Int, lonIdx: Int) -> String {
        "oms:\(latIdx):\(lonIdx)"
    }

    public static func cellCenter(latIdx: Int, lonIdx: Int) -> (lon: Double, lat: Double) {
        let lon = ((Double(lonIdx) / scale) * 1e6).rounded() / 1e6
        let lat = ((Double(latIdx) / scale) * 1e6).rounded() / 1e6
        return (lon, lat)
    }

    public static func haversineMeters(lat1: Double, lon1: Double, lat2: Double, lon2: Double) -> Double {
        let r = 6_371_000.0
        let dLat = (lat2 - lat1) * .pi / 180.0
        let dLon = (lon2 - lon1) * .pi / 180.0
        let a = pow(sin(dLat / 2.0), 2) +
            cos(lat1 * .pi / 180.0) * cos(lat2 * .pi / 180.0) * pow(sin(dLon / 2.0), 2)
        return 2.0 * r * atan2(sqrt(a), sqrt(max(0.0, 1.0 - a)))
    }

    public static func lonLatToTile(lon: Double, lat: Double, zoom: Int) -> (x: Int, y: Int) {
        let n = pow(2.0, Double(zoom))
        let x = Int(floor(((lon + 180.0) / 360.0) * n))
        let clampedLat = max(-85.0511, min(85.0511, lat))
        let rad = clampedLat * .pi / 180.0
        let y = Int(floor(((1.0 - log(tan(rad) + 1.0 / cos(rad)) / .pi) / 2.0) * n))
        return (x, y)
    }

    public static func aggregateRawSamples(
        _ samples: [OmsSample],
        trimRadiusM: Double = defaultTrimRadiusM,
        maxPerCell: Int = defaultMaxPerCell
    ) -> (deltas: [OmsCellDelta], accepted: Int, trimmed: Int) {
        let valid = samples.filter {
            $0.lat.isFinite && $0.lon.isFinite &&
            (-90.0...90.0).contains($0.lat) && (-180.0...180.0).contains($0.lon)
        }
        guard !valid.isEmpty else { return ([], 0, 0) }

        let start = (trimRadiusM > 0 && valid.count >= 2) ? valid.first : nil
        let end = (trimRadiusM > 0 && valid.count >= 2) ? valid.last : nil

        let fmt = DateFormatter()
        fmt.dateFormat = "yyyy-MM-dd"
        fmt.timeZone = TimeZone(secondsFromGMT: 0)
        let todayUtc = fmt.string(from: Date())

        var map: [String: OmsCellDelta] = [:]
        var accepted = 0
        var trimmed = 0

        for s in valid {
            if let st = start, haversineMeters(lat1: st.lat, lon1: st.lon, lat2: s.lat, lon2: s.lon) < trimRadiusM {
                trimmed += 1
                continue
            }
            if let en = end, haversineMeters(lat1: en.lat, lon1: en.lon, lat2: s.lat, lon2: s.lon) < trimRadiusM {
                trimmed += 1
                continue
            }

            let q = quantize(lat: s.lat, lon: s.lon)
            let carrier = (s.carrier?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()).flatMap {
                $0.isEmpty ? nil : $0
            } ?? "unknown"
            let key = "\(q.latIdx):\(q.lonIdx):\(carrier)"

            if let existing = map[key], existing.sampleCount >= maxPerCell {
                continue
            }

            let dateStr = s.observedDate.map { String($0.prefix(10)) } ?? todayUtc
            var delta = map[key] ?? OmsCellDelta(
                latIdx: q.latIdx,
                lonIdx: q.lonIdx,
                carrier: carrier,
                sampleCount: 0,
                reachableCount: 0,
                offlineCount: 0,
                levelSum: 0,
                levelCount: 0,
                dbmSum: 0,
                dbmCount: 0,
                rttMsSum: 0,
                rttCount: 0,
                radio5gCount: 0,
                radioLteCount: 0,
                radio3gCount: 0,
                lastObservedDate: dateStr
            )

            delta.sampleCount += 1
            if s.reachable { delta.reachableCount += 1 } else { delta.offlineCount += 1 }
            if let dbm = s.dbm, dbm.isFinite {
                let r = Int(dbm.rounded())
                if (-140 ... -44).contains(r) {
                    delta.dbmSum += r
                    delta.dbmCount += 1
                }
            }
            if let level = s.level, level.isFinite {
                let r = Int(level.rounded())
                if (0...4).contains(r) {
                    delta.levelSum += r
                    delta.levelCount += 1
                }
            }
            if let rtt = s.rttMs, rtt.isFinite {
                let r = Int(rtt.rounded())
                if (0...60_000).contains(r) {
                    delta.rttMsSum += r
                    delta.rttCount += 1
                }
            }
            switch s.radio?.lowercased() {
            case "5g", "nr": delta.radio5gCount += 1
            case "lte", "4g": delta.radioLteCount += 1
            case "3g": delta.radio3gCount += 1
            default: break
            }
            if dateStr > delta.lastObservedDate {
                delta.lastObservedDate = dateStr
            }

            map[key] = delta
            accepted += 1
        }

        return (Array(map.values), accepted, trimmed)
    }
}
