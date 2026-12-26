# Open Mountain Signal (OMS) v0.1 Specification (Hub Edition)

- **Version**: `0.1`
- **Data License**: [`CC0-1.0`](https://creativecommons.org/publicdomain/zero/1.0/)
- **Hub Software License**: [`Apache-2.0`](../LICENSE)

## 1. Purpose

**Open Mountain Signal (OMS)** publishes real-world mountain cellular reception data aggregated into anonymous geographic grid cells. Static trail geometry stays in **OpenStreetMap (OSM)**.

## 2. Grid Definition

- **CRS**: WGS84 (EPSG:4326)
- **Step**: `0.0001°` (`gridDegrees: 0.0001`, ~11m lat × ~9m lon around 35°N)
- **Indices**: `latIdx = Math.round(lat * 10000)`, `lonIdx = Math.round(lon * 10000)`
- **Cell ID**: `oms:<latIdx>:<lonIdx>`
- **Center**: `[lonIdx / 10000, latIdx / 10000]`

Unmeasured cells are omitted rather than interpolated.

## 3. Source Isolation

Cells are stored keyed by `(source_id, lat_idx, lon_idx, carrier)`. Public read endpoints sum across all sources whose status is `active`. Pausing a faulty or abusive `source_id` immediately removes its contribution from public responses without disturbing any other contributor.

## 4. Carrier Normalization Codes

| Code | MCC/MNC (Japan) | Networks |
| --- | --- | --- |
| `docomo` | `44010` | NTT docomo, ahamo, docomo MVNOs |
| `au` | `44050`–`44054` | KDDI, povo, UQ mobile |
| `softbank` | `44020`–`44021` | SoftBank, Y!mobile, LINEMO |
| `rakuten` | `44011` | Rakuten Mobile |
| `unknown` | — | Unset / unavailable |

## 5. Read APIs (`CC0-1.0`, CORS `*`)

- `GET /api/v1/signal.geojson`
- `GET /api/v1/signal.ndjson`
- `GET /api/v1/stats`
- `GET /api/v1/contributors`

Query parameters for GeoJSON/NDJSON: `carrier`, `bbox=minLon,minLat,maxLon,maxLat`, `minSamples`, `source`, `limit`, `download=1`.

## 6. Three Contribution Paths

### 6.1 Partner Push Ingest (`POST /api/v1/signal/ingest`)
Authenticated via `Authorization: Bearer <contributor-key>` (or `X-OMS-Contributor-Key`). Accepts either or both:
- `samples`: raw anonymous observations (`lat`, `lon`, `reachable`, `carrier?`, `radio?`, `dbm?`, `level?`, `rttMs?`, `timestampMs?`). Server trims samples within 200m of batch start/end and caps at 3 samples/cell/batch.
- `cells`: pre-aggregated anonymous cell deltas (`latIdx`, `lonIdx`, `carrier`, `sampleCount`, `reachableCount`, optional `dbmSum`/`dbmCount`, `levelSum`/`levelCount`, `rttMsSum`/`rttCount`, `radio*Count`, `lastObservedDate`). Partners never need to transmit raw user coordinates.

### 6.2 Public Spot Report (`POST /api/v1/signal/spot-report`)
Rate-limited single-point observation (`lat`, `lon`, `carrier`, `status: good|weak|offline`) stored under `source_id = "community-spot"`. No IP address or user identifier is persisted.

### 6.3 Pull Federation (`https://`)
Partners unwilling to push to an external endpoint may host their own public `CC0-1.0` OMS GeoJSON or NDJSON feed over HTTPS. The hub validates the URL against private/loopback IP ranges and syncs it into that partner's isolated `source_id`.

## 7. Privacy & Safety Safeguards

1. No user ID, device ID, or trip ID is stored in `signal_cells`.
2. 200m endpoint trim on raw sample batches.
3. Max 3 samples per cell per batch.
4. Public dates coarsened to UTC `YYYY-MM-DD` (`lastObservedDate`).
5. Disclaimer: real-world measurements are for reference only and never guarantee connectivity or safety.
