# Open Mountain Network

Neutral, open-source hub, SDKs, and specifications for living mountain safety layers:

- **Open Mountain Signal (OMS v0.1)** — Real-world mountain cellular reception mesh (`0.0001°`, ~11m × 9m) published under **CC BY 4.0** (credit: `© Open Mountain Signal`, short: `© OMS`), served as pre-aggregated ZXY pyramid tiles (`z2` / `z5` / `z8` / `z11` / `z13+`) in both styled Retina `.png` and lean point-only `.mvt` formats, plus GeoJSON and streaming NDJSON exports.
- **Open Mountain Beacon (OMB v0.1)** — Off-grid BLE encounter relay ("Blind Post Office") using 15-minute rotating ephemeral IDs and X25519 / HKDF-SHA256 / AES-256-GCM end-to-end encryption (`omb-x25519-aes256gcm-v1`, 72h automatic expiry).
- Static trail geometry belongs in **OpenStreetMap (OSM)**.

## Architecture

```mermaid
flowchart LR
  Apps["Mobile Apps & Dedicated Trackers"]
  Hub["Open Mountain Hub<br/>(Rust · Tokio · Axum)"]
  DB[("PostgreSQL 17 / SQLite<br/>Group-Commit Batchers")]
  Tiles["ZXY Tiles (.png / .mvt / .geojson)<br/>CC BY 4.0 · LRU + ETag + gzip"]
  Relay["OMB Blind Post Office<br/>E2EE · 72h Auto-Expiry"]

  Apps -->|"Anonymized cell deltas<br/>(OMS v0.1)"| Hub
  Apps -->|"E2EE sealed sightings<br/>(OMB v0.1)"| Hub
  Hub --> DB
  DB --> Tiles
  DB --> Relay
  Tiles -->|"No auth required"| Apps
  Relay -->|"Issuer-scoped pull"| Apps
```

## Privacy Safeguards

- **OMS v0.1**: Zero user, device, or trip IDs. Automatic 200m start/end endpoint trimming, `0.0001°` (~11m) quantization, `YYYY-MM-DD` UTC date coarsening, and `<= 3` samples per `(device, cell, day)` caps.
- **Source isolation**: Aggregated per `(source_id, lat_idx, lon_idx, carrier)` so pausing a faulty source never contaminates other contributors.
- **OMB v0.1**: BLE broadcasts rotating ephemeral IDs only (never GPS or trajectories). Sightings are end-to-end encrypted to the target issuer's X25519 public key and purged automatically after 72 hours.

## Developer Quickstart (3-Level Adoption)

Full guide: **https://openmountain.org/developers**

1. **Level 1 (5 min · No Auth)** — Overlay Retina `.png` tiles (`/api/v1/oms/tiles/{z}/{x}/{y}.png?s=6`) or lean `.mvt` vector tiles (`/api/v1/oms/tiles/{z}/{x}/{y}.mvt`) in MapLibre GL JS or Leaflet using [`examples/web/`](./examples/web).
2. **Level 2 (30 min · API Key)** — Push anonymized `0.0001°` cell deltas (`200m` endpoint trim, max `3/cell`).
3. **Level 3 (OMB v0.1 · E2EE)** — Seal and relay sightings with zero-dependency SDKs verified against [`docs/test-vectors/omb-v0.1.json`](./docs/test-vectors/omb-v0.1.json).

### Packages & Drop-Ins

| Platform | Location | Install / Use |
| --- | --- | --- |
| **iOS / macOS (SwiftPM)** | [`Package.swift`](./Package.swift) / [`sdk/swift`](./sdk/swift) | Xcode → Add Package: `https://github.com/ondinc/open-mountain` (`OpenMountainKit`) |
| **Android / Kotlin** | [`sdk/kotlin`](./sdk/kotlin) | Copy `OmbPacket.kt`, `OmbCrypto.kt`, `OmsGrid.kt` (zero runtime deps) |
| **TypeScript / Node.js 22+** | [`sdk/typescript`](./sdk/typescript) | Copy `open-mountain.ts` (`node sdk/typescript/verify-vectors.mjs`) |
| **React Native / Expo** | [`packages/oms-expo-signal`](./packages/oms-expo-signal) | `READ_PHONE_STATE`-free Android/iOS cellular capture |
| **Web (MapLibre / Leaflet)** | [`examples/web`](./examples/web) | Copy-paste HTML overlays |

### Machine-Readable Contracts

- OpenAPI 3.1.0: [`docs/openapi.yaml`](./docs/openapi.yaml) (`https://openmountain.org/openapi.yaml`)
- Shared Conformance Vectors: [`docs/test-vectors/omb-v0.1.json`](./docs/test-vectors/omb-v0.1.json) (`https://openmountain.org/test-vectors/omb-v0.1.json`)
- Specs: [`docs/oms-spec-v0.1.md`](./docs/oms-spec-v0.1.md) · [`docs/omb-spec-v0.1.md`](./docs/omb-spec-v0.1.md) · [`docs/omb-charter-draft.md`](./docs/omb-charter-draft.md)

## Self-Hosting (1 Command)

```bash
# Zero-config SQLite
docker compose up --build

# Production-style PostgreSQL 17
docker compose --profile postgres up --build
```

### Configuration Environment Variables

| Variable | Description |
| --- | --- |
| `DATABASE_URL` | Optional PostgreSQL 17 connection URI (`postgresql://...`). Uses SQLite when unset. |
| `DATABASE_CA_PEM` | Optional inline PEM root certificate for PostgreSQL TLS verification (`DATABASE_CA_FILE` / `PGSSLROOTCERT` / `DATABASE_CA_PEM_VAR` also supported). |
| `OMS_DB_PATH` | SQLite file path when `DATABASE_URL` is unset (default: `/data/oms.db`). |
| `OMS_ADMIN_TOKEN` | Bearer token for `/api/v1/admin/*` and `/api/v1/omb/admin/*`. |
| `OMS_SEED_SOURCES_JSON` | Optional JSON array of contributor sources to upsert idempotently on startup (`id`, `name`, `kind`, `websiteUrl`, `apiKeyHash`, `status`). |
| `OMB_SEED_ISSUERS_JSON` | Optional JSON array of OMB issuers to upsert idempotently on startup (`issuerId`, `name`, `websiteUrl`, `keyId`, `publicKeyB64`, `apiKeyHash`, `status`). |
| `PUBLIC_BASE_URL` | Canonical public URL for OpenAPI/RSS/SEO links (e.g. `https://openmountain.org`). |

## Local Verification

```bash
node sdk/typescript/verify-vectors.mjs
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
swift test
gradle -p sdk/kotlin test
```

## Community & Governance

- [Security Policy](./SECURITY.md) — private vulnerability disclosure
- [Contributing Guide](./CONTRIBUTING.md) — tests, conformance vectors, privacy invariants
- [Code of Conduct](./CODE_OF_CONDUCT.md) — Contributor Covenant v2.1

## Licenses

- Hub source code, SDKs, and Expo module: **Apache-2.0** ([`LICENSE`](./LICENSE))
- Aggregated OMS data: **CC BY 4.0** ([`DATA-LICENSE`](./DATA-LICENSE), credit: `© Open Mountain Signal`, short: `© OMS`)
