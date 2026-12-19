//! Exemple de développement : exécute les étapes S1–S7 et exporte leurs sorties
//! intermédiaires pour comparaison avec l'oracle C++ (`scripts/compare_stages.py`).

use std::env;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::Path;

use cctag_core::detection::{
    build_candidates_with_rng, finalize_level_markers_with_rng, vote, Pcg32,
};
use cctag_core::imaging::{canny, EdgePointCollection, Pyramid};
use cctag_core::{detect, DetectionStatus, Ellipse, Params};
use image::GrayImage;

fn norm_ellipse(e: &Ellipse) -> (f32, f32, f32, f32, f32) {
    (e.center.x, e.center.y, e.a, e.b, e.angle)
}

fn load_gray(path: &Path) -> GrayImage {
    let mut f = File::open(path).expect("cannot open raw gray");
    let mut hdr = [0u8; 8];
    f.read_exact(&mut hdr).unwrap();
    let w = u32::from_le_bytes(hdr[0..4].try_into().unwrap());
    let h = u32::from_le_bytes(hdr[4..8].try_into().unwrap());
    let mut buf = vec![0u8; (w * h) as usize];
    f.read_exact(&mut buf).unwrap();
    GrayImage::from_raw(w, h, buf).unwrap()
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let s7_only = args.iter().skip(1).any(|a| a == "--s7-only");
    let pos: Vec<&str> = args
        .iter()
        .skip(1)
        .filter(|a| *a != "--s7-only")
        .map(String::as_str)
        .collect();
    if pos.len() < 3 {
        eprintln!("Usage: dump_stages <input.gray> <n_crowns> <out_dir> [n_layers] [--s7-only]");
        std::process::exit(1);
    }
    let in_path = Path::new(pos[0]);
    let n_crowns: usize = pos[1].parse().unwrap();
    let out_dir = Path::new(pos[2]);
    let layers: usize = pos.get(3).map(|s| s.parse().unwrap()).unwrap_or(4);
    fs::create_dir_all(out_dir).unwrap();

    let img0 = load_gray(in_path);
    let params = Params {
        n_crowns,
        number_of_multires_layers: layers,
        number_of_processed_multires_layers: layers,
        ..Params::default()
    };

    if !s7_only {
        let pyramid = Pyramid::build(&img0, &params).unwrap();
        let processed = pyramid.processed_levels(&params).len();

        let mut maps = Vec::with_capacity(processed);
        let mut collections = Vec::with_capacity(processed);

        for i in 0..processed {
            let lvl = pyramid.level(i);
            let w = lvl.image.width();
            let h = lvl.image.height();
            let mut s1 =
                BufWriter::new(File::create(out_dir.join(format!("s1_level_{i}.bin"))).unwrap());
            s1.write_all(&w.to_le_bytes()).unwrap();
            s1.write_all(&h.to_le_bytes()).unwrap();
            s1.write_all(lvl.image.as_raw()).unwrap();

            let map = canny(&lvl.image, &params).unwrap();
            let mut s2 =
                BufWriter::new(File::create(out_dir.join(format!("s2_level_{i}.bin"))).unwrap());
            s2.write_all(&w.to_le_bytes()).unwrap();
            s2.write_all(&h.to_le_bytes()).unwrap();
            for &v in &map.dx {
                s2.write_all(&(v as i16).to_le_bytes()).unwrap();
            }
            for &v in &map.dy {
                s2.write_all(&(v as i16).to_le_bytes()).unwrap();
            }
            for (&s, &wk) in map.strong.iter().zip(&map.weak) {
                s2.write_all(&[if s || wk { 255u8 } else { 0u8 }]).unwrap();
            }

            let col = EdgePointCollection::from_edge_map(&map, params.max_edges);
            maps.push(map);
            collections.push(col);
        }

        let mut rng = Pcg32::new(params.seed);
        for i in (0..processed).rev() {
            let lvl = pyramid.level(i);
            let col = &mut collections[i];
            let map = &maps[i];
            let vr = vote(col, map, &params);
            {
                let mut s3 = BufWriter::new(
                    File::create(out_dir.join(format!("s3_level_{i}.bin"))).unwrap(),
                );
                s3.write_all(&(col.len() as u32).to_le_bytes()).unwrap();
                s3.write_all(&(vr.seeds.len() as u32).to_le_bytes())
                    .unwrap();
                for id in 0..col.len() {
                    let b = vr.before[id].map(|v| v as i32).unwrap_or(-1);
                    let a = vr.after[id].map(|v| v as i32).unwrap_or(-1);
                    let votes = vr.voters[id].len() as u32;
                    let fl = col.get(id as u32).flow_length;
                    s3.write_all(&b.to_le_bytes()).unwrap();
                    s3.write_all(&a.to_le_bytes()).unwrap();
                    s3.write_all(&votes.to_le_bytes()).unwrap();
                    s3.write_all(&fl.to_le_bytes()).unwrap();
                }
                for &s in &vr.seeds {
                    s3.write_all(&s.to_le_bytes()).unwrap();
                }
            }

            let cands = build_candidates_with_rng(col, &vr, &params, &mut rng).unwrap_or_default();
            {
                let mut s4 = BufWriter::new(
                    File::create(out_dir.join(format!("s4_level_{i}.json"))).unwrap(),
                );
                writeln!(s4, "[").unwrap();
                for (k, c) in cands.iter().enumerate() {
                    let (cx, cy, a, b, ang) = norm_ellipse(&c.ellipse);
                    let comma = if k + 1 < cands.len() { "," } else { "" };
                    writeln!(
                    s4,
                    "  {{\"seed\":{},\"seg_len\":{},\"score\":{},\"filtered_len\":{},\"outer_len\":{},\"label\":{},\"ellipse\":{{\"cx\":{},\"cy\":{},\"a\":{},\"b\":{},\"angle\":{}}}}}{}",
                    c.seed, c.segment.len(), c.score, c.filtered.len(), c.outer_points.len(),
                    c.label.unwrap_or(0), cx, cy, a, b, ang, comma
                ).unwrap();
                }
                writeln!(s4, "]").unwrap();
            }

            let level_markers = finalize_level_markers_with_rng(
                &cands, col, &vr, &params, lvl.level, lvl.scale, &mut rng,
            );
            {
                let mut s5 = BufWriter::new(
                    File::create(out_dir.join(format!("s5_level_{i}.json"))).unwrap(),
                );
                writeln!(s5, "[").unwrap();
                for (k, m) in level_markers.iter().enumerate() {
                    let (cx, cy, a, b, ang) = norm_ellipse(&m.rescaled_outer_ellipse);
                    let comma = if k + 1 < level_markers.len() { "," } else { "" };
                    let outer_cnt = m.rings.last().map(Vec::len).unwrap_or(0);
                    writeln!(
                    s5,
                    "  {{\"cx\":{},\"cy\":{},\"rescaled\":{{\"cx\":{},\"cy\":{},\"a\":{},\"b\":{},\"angle\":{}}},\"outer_pts\":{}}}{}",
                    m.center_img.x, m.center_img.y, cx, cy, a, b, ang, outer_cnt, comma
                ).unwrap();
                }
                writeln!(s5, "]").unwrap();
            }
        }
    }

    let t0 = std::time::Instant::now();
    let markers = detect(&img0, &params).unwrap_or_default();
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    if s7_only {
        println!("ELAPSED_MS={elapsed_ms:.3}");
    }
    let mut s7 = BufWriter::new(File::create(out_dir.join("s7_markers.json")).unwrap());
    writeln!(s7, "[").unwrap();
    for (k, m) in markers.iter().enumerate() {
        let status = match m.status {
            DetectionStatus::Reliable => 1,
            DetectionStatus::Unidentified => -4,
            DetectionStatus::NoSelectedCuts => -2,
            DetectionStatus::Rejected => -3,
            _ => -1,
        };
        let id_val = m.id.map(|v| v as isize).unwrap_or(-1);
        write!(
            s7,
            "  {{\"id\":{},\"status\":{},\"center\":{{\"x\":{},\"y\":{}}},\"quality\":{},\"level\":{},\"scale\":{},\"ellipses\":[",
            id_val, status, m.center.x, m.center.y, m.quality, m.pyramid_level, m.scale
        ).unwrap();
        for (ei, e) in m.ellipses.iter().enumerate() {
            let comma_e = if ei + 1 < m.ellipses.len() { "," } else { "" };
            write!(
                s7,
                "{{\"cx\":{},\"cy\":{},\"a\":{},\"b\":{},\"angle\":{}}}{}",
                e.center.x, e.center.y, e.a, e.b, e.angle, comma_e
            )
            .unwrap();
        }
        let comma = if k + 1 < markers.len() { "," } else { "" };
        writeln!(s7, "]}}{}", comma).unwrap();
    }
    writeln!(s7, "]").unwrap();
}
