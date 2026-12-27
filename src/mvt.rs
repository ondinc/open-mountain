use std::collections::HashMap;
use std::f64::consts::PI;

use crate::oms::OmsGeoJsonFeature;

const EXTENT: i32 = 4096;
const BUFFER: i32 = 64;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum MvtValue {
    String(String),
    DoubleBits(u64),
    Int(i64),
    SInt(i64),
}

impl MvtValue {
    fn double(v: f64) -> Self {
        Self::DoubleBits(v.to_bits())
    }

    fn int_auto(v: i64) -> Self {
        if v < 0 {
            Self::SInt(v)
        } else {
            Self::Int(v)
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16);
        match self {
            Self::String(s) => write_bytes_field(&mut out, 1, s.as_bytes()),
            Self::DoubleBits(bits) => {
                // field 3, wire type 1 (64-bit)
                write_tag(&mut out, 3, 1);
                out.extend_from_slice(&bits.to_le_bytes());
            }
            Self::Int(v) => {
                // field 4 (int_value), varint
                write_tag(&mut out, 4, 0);
                write_varint(&mut out, *v as u64);
            }
            Self::SInt(v) => {
                // field 6 (sint_value), zigzag varint
                write_tag(&mut out, 6, 0);
                write_varint(&mut out, zigzag(*v));
            }
        }
        out
    }
}

#[inline]
fn zigzag(n: i64) -> u64 {
    ((n << 1) ^ (n >> 63)) as u64
}

#[inline]
fn write_varint(buf: &mut Vec<u8>, mut v: u64) {
    loop {
        if v < 0x80 {
            buf.push(v as u8);
            break;
        }
        buf.push(((v as u8) & 0x7f) | 0x80);
        v >>= 7;
    }
}

#[inline]
fn write_tag(buf: &mut Vec<u8>, field_num: u32, wire_type: u32) {
    write_varint(buf, ((field_num << 3) | wire_type) as u64);
}

#[inline]
fn write_bytes_field(buf: &mut Vec<u8>, field_num: u32, data: &[u8]) {
    write_tag(buf, field_num, 2);
    write_varint(buf, data.len() as u64);
    buf.extend_from_slice(data);
}

#[inline]
fn write_packed_u32_field(buf: &mut Vec<u8>, field_num: u32, vals: &[u32]) {
    let mut tmp = Vec::with_capacity(vals.len() * 2);
    for &v in vals {
        write_varint(&mut tmp, v as u64);
    }
    write_bytes_field(buf, field_num, &tmp);
}

/// Project WGS84 (lon, lat) into tile pixel coordinates (0..=4096) for Web Mercator tile (z, x, y).
fn project_to_tile_px(lon: f64, lat: f64, z: u8, x: u32, y: u32) -> (i32, i32) {
    let n = (1u64 << z) as f64;
    let clamped_lat = lat.clamp(-85.051_128_78, 85.051_128_78);
    let world_x = (lon + 180.0) / 360.0 * n;
    let lat_rad = clamped_lat * PI / 180.0;
    let world_y = (1.0 - (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / PI) * 0.5 * n;
    let px = ((world_x - x as f64) * EXTENT as f64).round() as i32;
    let py = ((world_y - y as f64) * EXTENT as f64).round() as i32;
    (px, py)
}

fn push_feature_tags(
    feat: &OmsGeoJsonFeature,
    keys: &mut Vec<&'static str>,
    key_idx: &mut HashMap<&'static str, u32>,
    values: &mut Vec<MvtValue>,
    val_idx: &mut HashMap<MvtValue, u32>,
) -> Vec<u32> {
    let intern_key = |k: &'static str, keys: &mut Vec<&'static str>, key_idx: &mut HashMap<&'static str, u32>| -> u32 {
        if let Some(&i) = key_idx.get(k) {
            return i;
        }
        let i = keys.len() as u32;
        keys.push(k);
        key_idx.insert(k, i);
        i
    };
    let intern_val = |v: MvtValue, values: &mut Vec<MvtValue>, val_idx: &mut HashMap<MvtValue, u32>| -> u32 {
        if let Some(&i) = val_idx.get(&v) {
            return i;
        }
        let i = values.len() as u32;
        val_idx.insert(v.clone(), i);
        values.push(v);
        i
    };

    let p = &feat.properties;
    let mut tags: Vec<u32> = Vec::with_capacity(26);
    let mut push_kv = |k: &'static str, v: MvtValue| {
        tags.push(intern_key(k, keys, key_idx));
        tags.push(intern_val(v, values, val_idx));
    };

    push_kv("id", MvtValue::String(p.id.clone()));
    push_kv("carrier", MvtValue::String(p.carrier.clone()));
    push_kv("status", MvtValue::String(p.status.to_string()));
    push_kv("confidence", MvtValue::String(p.confidence.to_string()));
    push_kv("sampleCount", MvtValue::int_auto(p.sample_count));
    push_kv("reachableRate", MvtValue::double(p.reachable_rate));
    push_kv("dominantRadio", MvtValue::String(p.dominant_radio.to_string()));
    push_kv("lastObservedDate", MvtValue::String(p.last_observed_date.clone()));
    push_kv("sourceCount", MvtValue::int_auto(p.source_count as i64));
    if let Some(dbm) = p.avg_dbm {
        push_kv("avgDbm", MvtValue::int_auto(dbm));
    }
    if let Some(lvl) = p.avg_level {
        push_kv("avgLevel", MvtValue::double(lvl));
    }
    if let Some(rtt) = p.avg_rtt_ms {
        push_kv("avgRttMs", MvtValue::int_auto(rtt));
    }
    if !p.carrier_breakdown.is_empty() {
        if let Ok(json) = serde_json::to_string(&p.carrier_breakdown) {
            push_kv("carrierBreakdown", MvtValue::String(json));
        }
    }
    tags
}

fn encode_layer(
    name: &str,
    encoded_features: &[Vec<u8>],
    keys: &[&'static str],
    values: &[MvtValue],
) -> Vec<u8> {
    let mut layer = Vec::with_capacity(encoded_features.len() * 48 + 128);
    // field 15: version = 2
    write_tag(&mut layer, 15, 0);
    write_varint(&mut layer, 2);
    // field 1: name
    write_bytes_field(&mut layer, 1, name.as_bytes());
    // field 2: features
    for f in encoded_features {
        write_bytes_field(&mut layer, 2, f);
    }
    // field 3: keys
    for k in keys {
        write_bytes_field(&mut layer, 3, k.as_bytes());
    }
    // field 4: values
    for v in values {
        let vb = v.encode();
        write_bytes_field(&mut layer, 4, &vb);
    }
    // field 5: extent = 4096
    write_tag(&mut layer, 5, 0);
    write_varint(&mut layer, EXTENT as u64);
    layer
}

/// Encodes OMS features as a Mapbox Vector Tile v2.1 binary protobuf:
/// - Layer `"oms"` (POINT): encoded at all zooms (`z >= 0`), used by globe view, coverage surface, and micro-dots.
/// - Layer `"oms_grid"` (POLYGON): encoded for `z >= 5`, representing exact non-overlapping grid cells for mesh rendering.
/// Returns an empty `Vec<u8>` when there are no features inside the buffered tile bounds.
pub fn encode_oms_tile(
    z: u8,
    x: u32,
    y: u32,
    grid_degrees: f64,
    features: &[OmsGeoJsonFeature],
) -> Vec<u8> {
    if features.is_empty() {
        return Vec::new();
    }

    let mut pt_keys: Vec<&'static str> = Vec::with_capacity(14);
    let mut pt_key_idx: HashMap<&'static str, u32> = HashMap::with_capacity(14);
    let mut pt_values: Vec<MvtValue> = Vec::new();
    let mut pt_val_idx: HashMap<MvtValue, u32> = HashMap::new();
    let mut pt_features: Vec<Vec<u8>> = Vec::with_capacity(features.len());

    let include_grid = z >= 5 && grid_degrees.is_finite() && grid_degrees > 0.0;
    let half = grid_degrees * 0.5;
    let mut gr_keys: Vec<&'static str> = Vec::with_capacity(14);
    let mut gr_key_idx: HashMap<&'static str, u32> = HashMap::with_capacity(14);
    let mut gr_values: Vec<MvtValue> = Vec::new();
    let mut gr_val_idx: HashMap<MvtValue, u32> = HashMap::new();
    let mut gr_features: Vec<Vec<u8>> = if include_grid {
        Vec::with_capacity(features.len())
    } else {
        Vec::new()
    };

    for (idx, feat) in features.iter().enumerate() {
        let [lon, lat] = feat.geometry.coordinates;
        let (px, py) = project_to_tile_px(lon, lat, z, x, y);

        if px >= -BUFFER && px <= EXTENT + BUFFER && py >= -BUFFER && py <= EXTENT + BUFFER {
            let tags = push_feature_tags(feat, &mut pt_keys, &mut pt_key_idx, &mut pt_values, &mut pt_val_idx);
            let mut fbuf = Vec::with_capacity(64);
            // field 1: optional uint64 id (1-based)
            write_tag(&mut fbuf, 1, 0);
            write_varint(&mut fbuf, (idx as u64) + 1);
            // field 2: packed tags
            write_packed_u32_field(&mut fbuf, 2, &tags);
            // field 3: GeomType POINT = 1
            write_tag(&mut fbuf, 3, 0);
            write_varint(&mut fbuf, 1);
            // field 4: packed geometry: MoveTo(1) = 9, dx, dy
            let geom = [9u32, zigzag(px as i64) as u32, zigzag(py as i64) as u32];
            write_packed_u32_field(&mut fbuf, 4, &geom);
            pt_features.push(fbuf);
        }

        if include_grid {
            let (x0, y0) = project_to_tile_px(lon - half, lat + half, z, x, y);
            let (x1, y1) = project_to_tile_px(lon + half, lat - half, z, x, y);
            let w = (x1 - x0).max(16);
            let h = (y1 - y0).max(16);
            let gx1 = x0 + w;
            let gy1 = y0 + h;
            if gx1 < -BUFFER || x0 > EXTENT + BUFFER || gy1 < -BUFFER || y0 > EXTENT + BUFFER {
                continue;
            }
            let tags = push_feature_tags(feat, &mut gr_keys, &mut gr_key_idx, &mut gr_values, &mut gr_val_idx);
            let mut fbuf = Vec::with_capacity(72);
            write_tag(&mut fbuf, 1, 0);
            write_varint(&mut fbuf, (idx as u64) + 1);
            write_packed_u32_field(&mut fbuf, 2, &tags);
            // field 3: GeomType POLYGON = 3
            write_tag(&mut fbuf, 3, 0);
            write_varint(&mut fbuf, 3);
            // Clockwise exterior ring in screen coords (+y down):
            // MoveTo(1)=9, (x0,y0), LineTo(3)=(3<<3)|2=26, (+w,0), (0,+h), (-w,0), ClosePath(1)=(1<<3)|7=15
            let geom = [
                9u32,
                zigzag(x0 as i64) as u32,
                zigzag(y0 as i64) as u32,
                26u32,
                zigzag(w as i64) as u32,
                zigzag(0) as u32,
                zigzag(0) as u32,
                zigzag(h as i64) as u32,
                zigzag((-w) as i64) as u32,
                zigzag(0) as u32,
                15u32,
            ];
            write_packed_u32_field(&mut fbuf, 4, &geom);
            gr_features.push(fbuf);
        }
    }

    if pt_features.is_empty() && gr_features.is_empty() {
        return Vec::new();
    }

    let mut tile = Vec::with_capacity((pt_features.len() + gr_features.len()) * 64 + 256);
    if !pt_features.is_empty() {
        let layer = encode_layer("oms", &pt_features, &pt_keys, &pt_values);
        write_bytes_field(&mut tile, 3, &layer);
    }
    if !gr_features.is_empty() {
        let layer = encode_layer("oms_grid", &gr_features, &gr_keys, &gr_values);
        write_bytes_field(&mut tile, 3, &layer);
    }
    tile
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oms::{CarrierBreakdownItem, OmsFeatureProperties, OmsGeoJsonGeometry};

    fn sample_kyoto() -> OmsGeoJsonFeature {
        OmsGeoJsonFeature {
            feat_type: "Feature",
            geometry: OmsGeoJsonGeometry {
                geom_type: "Point",
                coordinates: [135.7985, 35.0262],
            },
            properties: OmsFeatureProperties {
                id: "oms:350262:1357985".to_string(),
                lat_idx: 350262,
                lon_idx: 1357985,
                carrier: "all".to_string(),
                status: "good",
                confidence: "medium",
                sample_count: 5,
                reachable_rate: 1.0,
                avg_dbm: Some(-89),
                avg_level: Some(3.0),
                avg_rtt_ms: None,
                dominant_radio: "lte-m",
                last_observed_date: "2026-12-27".to_string(),
                source_count: 1,
                carrier_breakdown: vec![CarrierBreakdownItem {
                    carrier: "docomo".to_string(),
                    status: "good",
                    sample_count: 5,
                    reachable_rate: 1.0,
                    avg_dbm: Some(-89),
                    avg_level: Some(3.0),
                    avg_rtt_ms: None,
                    dominant_radio: "lte-m",
                }],
            },
        }
    }

    #[test]
    fn empty_features_returns_empty_vec() {
        assert!(encode_oms_tile(13, 7186, 3244, 0.001, &[]).is_empty());
    }

    #[test]
    fn encodes_dual_layer_at_z13_and_point_only_at_z3() {
        let bytes = encode_oms_tile(13, 7186, 3244, 0.001, &[sample_kyoto()]);
        assert!(!bytes.is_empty());
        assert!(bytes.windows(3).any(|w| w == b"oms"));
        assert!(bytes.windows(8).any(|w| w == b"oms_grid"));
        assert!(bytes.windows(18).any(|w| w == b"oms:350262:1357985"));
        // Negative sint64 zigzag(-89) = 177 = [0xb1, 0x01] after field 6 tag (0x30)
        assert!(bytes.windows(3).any(|w| w == [0x30, 0xb1, 0x01]));

        // Low zoom z=3 emits only point layer "oms" (no "oms_grid")
        let low = encode_oms_tile(3, 7, 3, 1.0, &[sample_kyoto()]);
        assert!(!low.is_empty());
        assert!(low.windows(3).any(|w| w == b"oms"));
        assert!(!low.windows(8).any(|w| w == b"oms_grid"));

        // Out-of-bounds tile returns empty
        let far = encode_oms_tile(13, 0, 0, 0.001, &[sample_kyoto()]);
        assert!(far.is_empty());
    }
}
