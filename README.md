# Open Mountain Network (`openmountain.org`)

**Open Mountain Network** is an open, neutral hub for living mountain safety layers that complement **OpenStreetMap (OSM)**:

| Layer | Role | License | Status |
| --- | --- | --- | --- |
| **OpenStreetMap (OSM)** | Static trails & terrain (existing standard) | ODbL | Live (external) |
| **Open Mountain Signal (OMS)** | Real-world mountain cellular reception mesh (`0.0001°` ≈ 11m × 9m) | **CC0-1.0** (data) / **Apache-2.0** (code) | **Live Hub (v0.1)** |
| **Open Mountain Beacon (OMB)** | Offline proximity / fixed-station safety beacon protocol ("digital 457 kHz") | Draft | **Working Group Draft** (pending FTO & safety review) |

---

## Neutral Governance Statement / 中立運営方針

- **Initial Maintainer**: OND Inc. (IBUKI) provides the initial hosting infrastructure and reference implementation.
- **No Lock-In**: All hub code is licensed under **Apache-2.0**, aggregated OMS datasets are dedicated to the public domain under **CC0-1.0**, and the repository and domain (`openmountain.org`) are structured to transfer cleanly to a neutral multi-stakeholder steering committee once formed.
- **Equal Participation**: IBUKI participates as a regular contributor (`source_id = "ibuki"`) alongside any other hiking app, mountain hut, race organizer, municipality, or community contributor.
- **OMB Boundary**: The Open Mountain Beacon (OMB) section is strictly a **working group draft** for open discussion. It does not ship live safety tracking or relay software pending formal patent FTO, privacy, and safety review.

---

## Repository Layout

- `src/` — Hono + `node:sqlite` hub server, OMS aggregation/export API, contributor Push Ingest API, Federation Pull sync, spot reports, partner applications, and bilingual (JA/EN) portal UI
- `tests/` — Automated API, aggregation, source-isolation, privacy-trim, and SSRF tests
- `docs/oms-spec-v0.1.md` — OMS v0.1 Read, Push Ingest, and Federation specification
- `docs/omb-charter-draft.md` — OMB Working Group Draft charter
- `packages/oms-expo-signal/` — Brand-neutral Expo/React Native native module for collecting anonymous OMS cellular samples (Android `TelephonyManager` without `READ_PHONE_STATE`, iOS public `NWPathMonitor`)

---

## Quick Start (Self-Hosting)

Requires **Node.js >= 22.13** (uses built-in `node:sqlite`, zero native C++ compilation).

```bash
npm install
npm run typecheck
npm test
PORT=8080 OMS_DB_PATH=./oms.db OMS_ADMIN_TOKEN=replace-with-strong-secret npm run dev
```

Or with Docker:

```bash
docker compose up --build
```

### Environment Variables

| Variable | Default | Description |
| --- | --- | --- |
| `PORT` | `8080` | HTTP listen port |
| `OMS_DB_PATH` | `/data/oms.db` | SQLite database path (WAL mode) |
| `OMS_ADMIN_TOKEN` | unset | Bearer token protecting `/api/v1/admin/*` endpoints (returns `503` if unset) |
| `PUBLIC_BASE_URL` | auto | Canonical public origin displayed in docs/links (e.g. `https://openmountain.org`) |
| `OMS_IBUKI_API_KEY_HASH` | unset | Optional SHA-256 hex hash to pre-authorize the `ibuki` contributor source |
| `GITHUB_REPO_URL` | `https://github.com/ondinc/open-mountain` | Repo link shown in portal UI |

---

## API Overview

### Public Read Endpoints (`CC0-1.0`, CORS `*`)
- `GET /healthz` — health check
- `GET /api/v1/signal.geojson?carrier=all&bbox=minLon,minLat,maxLon,maxLat&minSamples=1&source=...`
- `GET /api/v1/signal.ndjson` (same query parameters)
- `GET /api/v1/stats` — total cells, samples, and carrier distribution
- `GET /api/v1/contributors` — active contributing sources and their cell/sample counts

### Contribution Endpoints
- `POST /api/v1/signal/ingest` — Partner Push Ingest API (`Authorization: Bearer <contributor-key>` or `X-OMS-Contributor-Key`). Accepts raw `samples` (automatically trimmed 200m from endpoints & capped at 3/cell/batch) OR pre-aggregated anonymous `cells` deltas.
- `POST /api/v1/signal/spot-report` — Rate-limited single-point manual report into `community-spot` (e.g. mountain huts, guides, field checks).
- `POST /api/v1/contributors/apply` — Register interest as an app partner, mountain hut, race organizer, or federation feed provider.

### Admin / Moderation Endpoints (`OMS_ADMIN_TOKEN`)
- `POST /api/v1/admin/sources` — Create/update a source and issue or rotate its contributor API key (returns plaintext key once; stores only SHA-256 hash).
- `PATCH /api/v1/admin/sources/:id` — Pause or resume a source for instant quarantine of bad/spam data.
- `POST /api/v1/admin/federation/sync` — Register and pull-sync an external HTTPS `CC0` OMS GeoJSON/NDJSON feed.
- `GET /api/v1/admin/applications` — List partner applications.

---

## Licenses

- Hub server, SDK, and tooling code: **[Apache-2.0](./LICENSE)**
- Aggregated OMS signal datasets: **[CC0-1.0](./DATA-LICENSE)**
