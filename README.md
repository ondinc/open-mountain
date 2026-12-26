# Open Mountain Network

Neutral, open-source hub and specifications for living mountain safety layers:

- **Open Mountain Signal (OMS v0.1)** — Real-world mountain cellular reception mesh (`0.0001°`, ~11m × 9m) published under **CC0-1.0**, with pre-aggregated ZXY zoom pyramid tiles (`z2` / `z5` / `z8` / `z11` / `z13+`).
- **Open Mountain Beacon (OMB v0.1)** — Off-grid BLE encounter relay ("Blind Post Office") using 15-minute rotating ephemeral IDs and X25519 / AES-256-GCM end-to-end encryption (`omb-x25519-aes256gcm-v1`, 72h auto-expiry).
- Static trail geometry belongs in **OpenStreetMap (OSM)**.

## Architecture (v0.2 — Rust + PostgreSQL 17 / SQLite)

- **Runtime**: Single-binary Rust (`Tokio` + `Axum` + `sqlx`)
- **Storage**: Dual backend — **PostgreSQL 17** (`DATABASE_URL=postgresql://...`) for stateless multi-replica production deployments, or **SQLite** (`OMS_DB_PATH`) for zero-config self-hosting
- **Write throughput**: Group-commit MPSC write batchers coalescing concurrent OMS cell updates and OMB sighting submissions into bulk transactions
- **Read throughput**: Pre-aggregated ZXY tile rollups (`/api/v1/oms/tiles/{z}/{x}/{y}.geojson|.json`), bounded LRU response cache with `ETag` (`304`) & pre-compressed `gzip`, SQL-level stats aggregation, and constant-memory streaming NDJSON exports (`?stream=1`)

## Quickstart (Local)

```bash
# Zero-config SQLite mode
OMS_DB_PATH=./oms.db cargo run --release

# Or run tests & lints
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
```

### Environment Variables

| Variable | Description |
| --- | --- |
| `PORT` | HTTP port (default: `8080`) |
| `DATABASE_URL` | PostgreSQL 17 URL (optional; falls back to SQLite when unset) |
| `PANGEA_POSTGRES_CA_PEM` | Private CA PEM for TLS `verify-ca` PostgreSQL connections |
| `OMS_DB_PATH` | SQLite file path when `DATABASE_URL` is unset (default: `/data/oms.db`) |
| `OMS_ADMIN_TOKEN` | Bearer token for `/api/v1/admin/*` and `/api/v1/omb/admin/*` |
| `PUBLIC_BASE_URL` | Canonical public URL (e.g. `https://openmountain.org`) |
| `OMS_IBUKI_API_KEY_HASH` | Optional SHA-256 hex hash seeding source `ibuki` |
| `OMB_IBUKI_PUBLIC_KEY_B64` | Optional raw 32-byte X25519 public key (base64) seeding issuer `0100` |
| `OMB_IBUKI_API_KEY_HASH` | Optional SHA-256 hex hash for issuer `0100` pull/relay auth |
| `OMB_IBUKI_KEY_ID` | Optional key ID for issuer `0100` (default: `ibuki-k1`) |

## Key Endpoints

- Portal: `/`, `/signal`, `/signal/spec`, `/beacon`, `/beacon/spec`, `/updates`, `/feed.xml`
- OMS Read: `/api/v1/oms/tiles/{z}/{x}/{y}.geojson`, `/api/v1/oms/tiles/{z}/{x}/{y}.json`, `/api/v1/signal.geojson`, `/api/v1/signal.ndjson?stream=1`, `/api/v1/stats`, `/api/v1/contributors`, `/api/v1/updates`
- OMS Write: `POST /api/v1/signal/ingest`, `POST /api/v1/signal/spot-report`, `POST /api/v1/contributors/apply`
- OMB v0.1: `GET /api/v1/omb/issuers`, `GET /api/v1/omb/stats`, `POST /api/v1/omb/sightings`, `GET /api/v1/omb/issuers/{issuerId}/sightings`
- Health: `GET /healthz`

## Licenses

- Hub source code & Expo SDK (`packages/oms-expo-signal`): **Apache-2.0** (`LICENSE`)
- Aggregated OMS data: **CC0-1.0** (`DATA-LICENSE`)
