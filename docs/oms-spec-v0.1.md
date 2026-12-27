# Open Mountain Signal (OMS) v0.1 Specification (Hub Edition)

- **Version**: `0.1`
- **Data License**: [`CC BY 4.0`](https://creativecommons.org/licenses/by/4.0/) (Credit: `© Open Mountain Signal`, short: `© OMS`)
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

## 4. Carrier Normalization Codes (Global 3-Tier Format)

OMS supports mobile networks worldwide using a 3-tier normalization model so Android MCC/MNC readings and iOS manual selections merge cleanly even for multi-MNC operators:

1. **Universal ITU E.212 fallback**: `mccmnc:<5–6 digits>` (valid for every carrier on Earth, e.g., `mccmnc:73001`).
2. **Canonical regional slugs (`<iso2>-<operator>`) + backward-compatible Japan slugs**: Known MCC/MNCs fold automatically into stable readable slugs (e.g., `44010` → `docomo`, `311480` → `us-verizon`, `22801` → `ch-swisscom`, `42901` → `np-ntc`). Custom `<iso2>-<slug>` codes such as `cl-entel` are also accepted.
3. **`unknown`**: Used when carrier information is unavailable or unset.

| Tier / Region | Representative Codes | MCC/MNC Examples | Networks |
| --- | --- | --- | --- |
| Japan (legacy compat) | `docomo`, `au`, `softbank`, `rakuten` | `44010`, `44050`–`44054`, `44020`–`44021`, `44011` | NTT docomo, KDDI au, SoftBank, Rakuten Mobile |
| North America | `us-verizon`, `us-att`, `us-tmobile`, `ca-telus`, `ca-bell`, `ca-rogers` | `311480`, `310410`, `310260`, `302220` | Verizon, AT&T, T-Mobile, TELUS, Bell, Rogers |
| Europe / Alps | `ch-swisscom`, `fr-orange`, `it-tim`, `at-a1`, `de-telekom`, `gb-ee`, `es-movistar`, `no-telenor` | `22801`, `20801`, `22201`, `23201`, `26201`, `23430` | Swisscom, Orange, TIM, A1, Telekom, EE, Movistar, Telenor |
| Oceania | `au-telstra`, `au-optus`, `nz-spark`, `nz-one`, `nz-2degrees` | `50501`, `50502`, `53005`, `53001`, `53024` | Telstra, Optus, Spark, One NZ, 2degrees |
| Asia (KR / TW / NP) | `kr-skt`, `kr-kt`, `kr-lgu`, `tw-cht`, `np-ntc`, `np-ncell` | `45005`, `45008`, `46692`, `42901`, `42902` | SKT, KT, LG U+, Chunghwa, Nepal Telecom, Ncell |
| Global fallback | `mccmnc:<5–6 digits>` | `73001` | Any unlisted carrier worldwide |
| Unset | `unknown` | — | Unset / unavailable |

## 5. Read APIs (`CC BY 4.0`, CORS `*`)

- `GET /api/v1/oms/tiles/{z}/{x}/{y}.png` (styled 512×512 Retina coverage tiles)
- `GET /api/v1/oms/tiles/{z}/{x}/{y}.mvt` (lean point-only MVT v2.1 vector tiles)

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
Partners unwilling to push to an external endpoint may host their own public `CC BY 4.0` OMS GeoJSON or NDJSON feed over HTTPS. The hub validates the URL against private/loopback IP ranges and syncs it into that partner's isolated `source_id`.

## 7. Privacy & Safety Safeguards

1. No user ID, device ID, or trip ID is stored in `signal_cells`.
2. 200m endpoint trim on raw sample batches.
3. Max 3 samples per cell per batch.
4. Public dates coarsened to UTC `YYYY-MM-DD` (`lastObservedDate`).
5. Disclaimer: real-world measurements are for reference only and never guarantee connectivity or safety.

## 8. Related Projects & Complementarity

OMS intentionally focuses on a clear gap — **trail-resolution (`0.0001°`) cellular reachability including confirmed offline dead zones, published under `CC BY 4.0` via a neutral two-way OSS hub** — and complements existing initiatives:

| Project / Category | Focus | License / Model | How OMS Complements It |
| --- | --- | --- | --- |
| **OpenStreetMap (OSM)** | Static trail, road, and terrain geometry | `ODbL` | OMS never duplicates trail geometry; it layers live signal measurements on top of OSM. |
| **OpenCelliD / beaconDB** | Cell tower & Wi-Fi locations for geolocation | `CC BY-SA 4.0` / Public Domain | Geolocation databases map where towers exist; OMS measures real reachability and confirmed `offline` zones on mountain trails. |
| **CellMapper / Opensignal / nPerf** | Signal strength, band, and speed maps | Proprietary / Commercial | Raw bulk datasets and backend hubs are closed; OMS is fully open (`Apache-2.0` + `CC BY 4.0`). |
| **Ookla Open Data** | Quarterly speed-test tiles | `CC BY-NC-SA 4.0` | Non-commercial license and active speed-test bias exclude offline dead zones and commercial safety apps. |
| **Regional Hiking Signal Maps** (e.g. Chizroid *Yama no Denpa Chizu* in Japan) | Community-logged hiking reception maps | Community web view / app ecosystem | Important pioneers in trail signal sharing; OMS adds an open `CC BY 4.0` API, iOS/Android SDK, and multi-app two-way hub. |

### Future Extensibility (`v0.2+`)
Direct-to-cell satellite services complement terrestrial networks in open sky but remain limited by heavy forest canopy, deep valleys, and upload bandwidth. Future OMS revisions may add `satellite` as a `radio` value alongside `5g`, `lte`, `3g`, and `none`.
