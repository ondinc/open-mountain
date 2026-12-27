use std::f64::consts::PI;
use std::io::Write;

use flate2::write::ZlibEncoder;
use flate2::Compression;

use crate::oms::OmsGeoJsonFeature;

/// Tile image dimension in pixels (served as `tileSize: 256` HiDPI/Retina in MapLibre).
pub const TILE_IMG_SIZE: usize = 512;

/// Disk radius in 512px image coordinates (= 2× CSS px).
/// Tuned so `2 * R` slightly exceeds cell spacing at each zoom level,
/// forming natural continuous coverage ribbons without bloating into blobs.
pub fn tile_disk_radius_px(z: u8) -> f64 {
    match z {
        0..=1 => 6.0,
        2 => 6.5,
        3 => 8.0,
        4 => 4.5,
        5 => 5.5,
        6 => 7.5,
        7 => 4.0,
        8 => 5.0,
        9 => 6.5,
        10 => 4.5,
        11 => 5.5,
        12 => 7.0,
        13 => 5.0,
        14 => 6.5,
        15 => 8.5,
        _ => 11.0,
    }
}

/// Degrees to expand the SQL bbox query so disks overlapping a tile edge
/// render identically across neighboring tiles.
pub fn tile_margin_degrees(z: u8) -> f64 {
    let n = (1u64 << z.min(16)) as f64;
    ((tile_disk_radius_px(z) + 2.0) / (TILE_IMG_SIZE as f64)) * (360.0 / n)
}

/// Returns `(draw_priority, [R, G, B])`.
/// Drawn in ascending priority order so weak/poor/offline zones paint cleanly
/// on top of good zones with pure, vivid colors (never muddy brown).
fn classify_color_priority(f: &OmsGeoJsonFeature) -> (u8, [u8; 3]) {
    let p = &f.properties;
    match p.status {
        "offline" => (5, [220, 38, 38]), // #dc2626
        "weak" if p.reachable_rate < 0.5 => (4, [234, 88, 12]), // #ea580c
        "weak" => (3, [234, 179, 8]), // #eab308
        "good"
            if p.avg_dbm.is_some_and(|d| d >= -85)
                || p.avg_level.is_some_and(|l| l >= 3.5) =>
        {
            (2, [21, 128, 61]) // #15803d
        }
        "good" => (1, [34, 197, 94]), // #22c55e
        _ => (0, [115, 115, 115]),    // #737373
    }
}

/// Project WGS84 (lon, lat) into tile image coordinates `[0, 512)` for Web Mercator tile `(z, x, y)`.
fn project_to_img(lon: f64, lat: f64, z: u8, x: u32, y: u32) -> (f64, f64) {
    let n = (1u64 << z) as f64;
    let clamped_lat = lat.clamp(-85.051_128_78, 85.051_128_78);
    let world_x = (lon + 180.0) / 360.0 * n;
    let lat_rad = clamped_lat * PI / 180.0;
    let world_y = (1.0 - (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / PI) * 0.5 * n;
    let px = (world_x - x as f64) * TILE_IMG_SIZE as f64;
    let py = (world_y - y as f64) * TILE_IMG_SIZE as f64;
    (px, py)
}

/// Maps accumulated disk hit count to capped translucency:
/// - 1 hit: ~0.54 (map and trails clearly visible through single points)
/// - 2 hits: ~0.69 (overlaps stand out naturally)
/// - 3 hits: ~0.76
/// - 5+ hits: asymptotically capped at 0.82 (dense bands remain legible, never 100% opaque)
#[inline]
fn hit_count_to_alpha(hits: f32) -> f32 {
    if hits <= 0.0 {
        0.0
    } else if hits <= 1.0 {
        hits * 0.54
    } else {
        0.54 + 0.28 * (1.0 - (-0.75 * (hits - 1.0)).exp())
    }
}

fn render_rgba(z: u8, x: u32, y: u32, features: &[OmsGeoJsonFeature]) -> Option<Vec<u8>> {
    if features.is_empty() {
        return None;
    }

    let r = tile_disk_radius_px(z);
    let r_inner = (r - 0.5).max(0.0);
    let r_outer = r + 0.5;
    let r_inner_sq = r_inner * r_inner;
    let r_outer_sq = r_outer * r_outer;
    let size_f = TILE_IMG_SIZE as f64;
    let max_coord = (TILE_IMG_SIZE - 1) as f64;

    let mut draw_list: Vec<(u8, [u8; 3], f64, f64)> = Vec::with_capacity(features.len());
    for feat in features {
        let [lon, lat] = feat.geometry.coordinates;
        let (cx, cy) = project_to_img(lon, lat, z, x, y);
        if cx + r_outer < 0.0 || cx - r_outer >= size_f || cy + r_outer < 0.0 || cy - r_outer >= size_f {
            continue;
        }
        let (prio, rgb) = classify_color_priority(feat);
        draw_list.push((prio, rgb, cx, cy));
    }

    if draw_list.is_empty() {
        return None;
    }

    draw_list.sort_unstable_by_key(|item| item.0);

    let pixel_count = TILE_IMG_SIZE * TILE_IMG_SIZE;
    let mut rgb_buf = vec![0u8; pixel_count * 3];
    let mut hits = vec![0.0f32; pixel_count];

    for (_prio, rgb, cx, cy) in draw_list {
        let y0 = (cy - r_outer).floor().max(0.0) as usize;
        let y1 = (cy + r_outer).ceil().min(max_coord) as usize;
        let x0 = (cx - r_outer).floor().max(0.0) as usize;
        let x1 = (cx + r_outer).ceil().min(max_coord) as usize;

        for py in y0..=y1 {
            let dy = (py as f64 + 0.5) - cy;
            let dy2 = dy * dy;
            let row_off = py * TILE_IMG_SIZE;
            for px in x0..=x1 {
                let dx = (px as f64 + 0.5) - cx;
                let d2 = dx * dx + dy2;
                if d2 > r_outer_sq {
                    continue;
                }
                let idx = row_off + px;
                let p = idx * 3;
                if d2 <= r_inner_sq {
                    // Pure color overwrite keeps critical weak/offline hues vivid.
                    rgb_buf[p] = rgb[0];
                    rgb_buf[p + 1] = rgb[1];
                    rgb_buf[p + 2] = rgb[2];
                    hits[idx] += 1.0;
                } else {
                    let cov = (r_outer - d2.sqrt()).clamp(0.0, 1.0) as f32;
                    if cov <= 0.0 {
                        continue;
                    }
                    if hits[idx] <= 0.0 {
                        rgb_buf[p] = rgb[0];
                        rgb_buf[p + 1] = rgb[1];
                        rgb_buf[p + 2] = rgb[2];
                    } else {
                        let inv = 1.0 - cov;
                        rgb_buf[p] = (rgb[0] as f32 * cov + rgb_buf[p] as f32 * inv)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                        rgb_buf[p + 1] = (rgb[1] as f32 * cov + rgb_buf[p + 1] as f32 * inv)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                        rgb_buf[p + 2] = (rgb[2] as f32 * cov + rgb_buf[p + 2] as f32 * inv)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                    }
                    hits[idx] += cov;
                }
            }
        }
    }

    let mut rgba = vec![0u8; pixel_count * 4];
    for idx in 0..pixel_count {
        let h = hits[idx];
        if h <= 0.0 {
            continue;
        }
        let p = idx * 3;
        let off = idx * 4;
        rgba[off] = rgb_buf[p];
        rgba[off + 1] = rgb_buf[p + 1];
        rgba[off + 2] = rgb_buf[p + 2];
        rgba[off + 3] = (hit_count_to_alpha(h) * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    Some(rgba)
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xedb8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn write_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let checksum = crc32(&out[start..]);
    out.extend_from_slice(&checksum.to_be_bytes());
}

fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let stride = (width as usize) * 4;
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    for y in 0..(height as usize) {
        let _ = encoder.write_all(&[0u8]); // Filter type 0 (None)
        let row = &rgba[y * stride..(y + 1) * stride];
        let _ = encoder.write_all(row);
    }
    let idat = encoder.finish().unwrap_or_default();

    let mut out = Vec::with_capacity(idat.len() + 64);
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 6; // color type RGBA
    ihdr[10] = 0; // compression deflate
    ihdr[11] = 0; // filter adaptive
    ihdr[12] = 0; // no interlace
    write_chunk(&mut out, b"IHDR", &ihdr);
    write_chunk(&mut out, b"IDAT", &idat);
    write_chunk(&mut out, b"IEND", &[]);
    out
}

/// Encodes OMS features as a crisp 512×512 RGBA PNG coverage tile with capped overlap deepening.
/// Returns an empty `Vec<u8>` when no feature draws inside the tile bounds (serve as `204 No Content`).
pub fn encode_oms_png(z: u8, x: u32, y: u32, features: &[OmsGeoJsonFeature]) -> Vec<u8> {
    let Some(rgba) = render_rgba(z, x, y, features) else {
        return Vec::new();
    };
    encode_rgba_png(TILE_IMG_SIZE as u32, TILE_IMG_SIZE as u32, &rgba)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oms::{OmsFeatureProperties, OmsGeoJsonGeometry};

    fn make_feature(lon: f64, lat: f64, status: &'static str, rate: f64, avg_dbm: Option<i64>) -> OmsGeoJsonFeature {
        OmsGeoJsonFeature {
            feat_type: "Feature",
            geometry: OmsGeoJsonGeometry {
                geom_type: "Point",
                coordinates: [lon, lat],
            },
            properties: OmsFeatureProperties {
                id: "oms:test".to_string(),
                lat_idx: (lat * 10000.0).round() as i32,
                lon_idx: (lon * 10000.0).round() as i32,
                carrier: "all".to_string(),
                status,
                confidence: "high",
                sample_count: 10,
                reachable_rate: rate,
                avg_dbm,
                avg_level: None,
                avg_rtt_ms: None,
                dominant_radio: "lte",
                last_observed_date: "2026-12-27".to_string(),
                source_count: 1,
                carrier_breakdown: vec![],
            },
        }
    }

    fn center_px(lon: f64, lat: f64) -> usize {
        let (cx, cy) = project_to_img(lon, lat, 13, 7186, 3244);
        (cy.floor() as usize * TILE_IMG_SIZE + cx.floor() as usize) * 4
    }

    #[test]
    fn empty_features_returns_empty_vec() {
        assert!(encode_oms_png(13, 7186, 3244, &[]).is_empty());
    }

    #[test]
    fn single_and_overlapping_alpha_capped_with_priority_color() {
        let good = make_feature(135.7985, 35.0262, "good", 1.0, Some(-95));
        let offline = make_feature(135.7985, 35.0262, "offline", 0.0, None);
        let off = center_px(135.7985, 35.0262);

        // Single hit -> ~54% opacity (~138)
        let rgba1 = render_rgba(13, 7186, 3244, &[good.clone()]).unwrap();
        assert_eq!(&rgba1[off..off + 3], &[34, 197, 94]);
        assert!((130..=145).contains(&rgba1[off + 3]), "got alpha {}", rgba1[off + 3]);

        // Two hits (good + offline) -> pure red [220, 38, 38] and deeper ~69% (~175)
        let rgba2 = render_rgba(13, 7186, 3244, &[offline.clone(), good.clone()]).unwrap();
        assert_eq!(&rgba2[off..off + 3], &[220, 38, 38]);
        assert!((170..=182).contains(&rgba2[off + 3]), "got alpha {}", rgba2[off + 3]);

        // 10 stacked hits -> capped asymptotically at ~82% (<= 212, never opaque 255)
        let stack = vec![good.clone(); 10];
        let rgba10 = render_rgba(13, 7186, 3244, &stack).unwrap();
        assert!(rgba10[off + 3] > rgba2[off + 3]);
        assert!(rgba10[off + 3] <= 212, "alpha exceeded cap: {}", rgba10[off + 3]);

        // Valid PNG signature & non-empty bytes
        let png = encode_oms_png(13, 7186, 3244, &[good, offline]);
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(png.len() > 64);

        // Out-of-bounds tile returns empty bytes (204 No Content)
        assert!(encode_oms_png(13, 0, 0, &[make_feature(135.7985, 35.0262, "good", 1.0, None)]).is_empty());
    }
}
