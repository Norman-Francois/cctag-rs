//! # CLI `cctag` — Détecteur de marqueurs fiduciaires CCTag
//!
//! Interface en ligne de commande pour [`cctag_core`], utilisable aussi bien sur une
//! image isolée que sur un dossier complet de photogrammétrie haute résolution (24+ MP).
//!
//! ## Exemples d'utilisation
//!
//! ```text
//! # Image unique avec aperçu visuel et statistiques
//! cctag -i photo.jpg --overlay controle.png --stats
//!
//! # Lot complet en parallèle (tous les cœurs, RAM bornée à 2 images simultanées)
//! cctag -i ./chantier_24mp -j 0 --max-concurrent-images 2 --stats --json > resultats.json
//!
//! # Marqueurs 4 couronnes avec 5 niveaux de pyramide, parcours récursif
//! cctag -i ./lot1 ./lot2 -n 4 --layers 5 --recursive --overlay ./overlays --json
//! ```
//!
//! ## Options principales
//!
//! - `-i, --input <CHEMIN>...` : un ou plusieurs fichiers (`png`, `jpg`, `jpeg`, `bmp`, `tif`, `tiff`) et/ou dossiers.
//! - `-n, --n-crowns <3|4>` : type de marqueurs (`3` par défaut → IDs `0..31` ; `4` → IDs `0..127`).
//! - `-j, --jobs <N>` *(alias `--threads`)* : `0` = auto, `1` = séquentiel, `N ≥ 2` = `N` threads.
//! - `--max-concurrent-images <K>` *(alias `--concurrent-images`, défaut `2`)* : images décodées simultanément en batch.
//! - `--layers <N>` : nombre de niveaux de pyramide multi-résolution (défaut `4`).
//! - `--bank <FICHIER>` : banque personnalisée (une signature par ligne).
//! - `--recursive`, `--json`, `--overlay <CHEMIN>`, `--all`, `--stats`.
//!
//! ## Dimensionnement RAM recommandé (batch haute résolution)
//!
//! - Machine 8 Go RAM sur photos 24 MP : `-j 0 --max-concurrent-images 1` (`~800 MiB`).
//! - Machine 16 Go RAM sur photos 24 MP : `-j 0 --max-concurrent-images 2` *(défaut, `~2,45 GiB`)*.
//! - Pour la documentation complète côté bibliothèque, voir [`cctag_core`].

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use cctag_core::{detect_with_bank, DetectedMarker, DetectionStatus, MarkerBank, Params};
use clap::Parser;
use rayon::prelude::*;
use serde::Serialize;

#[derive(Debug, Parser)]
#[command(name = "cctag", about = "Détection de marqueurs CCTag")]
struct Args {
    /// Image(s) ou dossier(s) d'entrée (PNG/JPEG/TIFF/BMP).
    #[arg(short, long, required = true, num_args = 1..)]
    input: Vec<PathBuf>,

    /// Nombre de couronnes des marqueurs (3 ou 4).
    #[arg(short = 'n', long, default_value_t = 3)]
    n_crowns: usize,

    /// Fichier de banque de signatures (une ligne par marqueur).
    #[arg(long)]
    bank: Option<PathBuf>,

    /// Nombre de threads CPU (0 = automatique, 1 = séquentiel, N >= 2 = N threads).
    #[arg(short = 'j', long, visible_alias = "threads")]
    jobs: Option<usize>,

    /// Nombre maximal d'images décodées/traitées simultanément en batch (>= 1).
    #[arg(long, visible_alias = "concurrent-images", default_value_t = 2)]
    max_concurrent_images: usize,

    /// Nombre de niveaux de pyramide multi-résolution traités.
    #[arg(long)]
    layers: Option<usize>,

    /// Parcourt récursivement les sous-dossiers en mode dossier.
    #[arg(long)]
    recursive: bool,

    /// Écrit les résultats au format JSON sur la sortie standard.
    #[arg(long)]
    json: bool,

    /// Sauvegarde une image d'overlay (fichier en mode simple, dossier en mode batch).
    #[arg(long)]
    overlay: Option<PathBuf>,

    /// Affiche aussi les candidats non identifiés (ADR-0024).
    #[arg(long)]
    all: bool,

    /// Affiche le temps d'exécution et les statistiques sur stderr.
    #[arg(long)]
    stats: bool,
}

#[derive(Serialize)]
struct BatchFileResult {
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    markers: Option<Vec<DetectedMarker>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    elapsed_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "bmp" | "tif" | "tiff"
            )
        })
        .unwrap_or(false)
}

fn collect_dir_images(dir: &Path, recursive: bool, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .collect();
    entries.sort();
    for entry in entries {
        if entry.is_dir() {
            if recursive {
                collect_dir_images(&entry, true, out)?;
            }
        } else if entry.is_file() && is_supported_image(&entry) {
            out.push(entry);
        }
    }
    Ok(())
}

fn run_in_pool<R: Send>(jobs: Option<usize>, f: impl FnOnce() -> R + Send) -> R {
    match jobs {
        Some(1) | None => f(),
        Some(n) => {
            if let Ok(pool) = rayon::ThreadPoolBuilder::new().num_threads(n).build() {
                pool.install(f)
            } else {
                f()
            }
        }
    }
}

fn filter_markers(markers: Vec<DetectedMarker>, include_all: bool) -> Vec<DetectedMarker> {
    if include_all {
        markers
    } else {
        markers
            .into_iter()
            .filter(|marker| marker.status == DetectionStatus::Reliable)
            .collect()
    }
}

fn save_overlay(
    dyn_img: &image::DynamicImage,
    markers: &[DetectedMarker],
    path: &Path,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut rgb = dyn_img.to_rgb8();
    for marker in markers {
        let ellipse_color = if marker.status == DetectionStatus::Reliable {
            image::Rgb([0, 255, 0])
        } else {
            image::Rgb([255, 165, 0])
        };
        for ellipse in &marker.ellipses {
            draw_ellipse(&mut rgb, ellipse, ellipse_color);
        }
        let outer_a = marker.ellipses.last().map(|e| e.a).unwrap_or(40.0);
        let cross_arm = (outer_a * 0.12).round().clamp(5.0, 18.0);
        draw_cross(
            &mut rgb,
            marker.center,
            cross_arm,
            image::Rgb([255, 40, 40]),
        );

        let label = match marker.id {
            Some(id) => id.to_string(),
            None => "?".to_string(),
        };
        let scale = (outer_a / 20.0).round().clamp(2.0, 5.0) as i32;
        let label_w = (label.len() as i32) * 6 * scale;
        let label_h = 7 * scale;
        let max_x = (rgb.width() as i32 - label_w - 2).max(0);
        let max_y = (rgb.height() as i32 - label_h - 2).max(0);
        let tx = ((marker.center.x + cross_arm + 4.0).round() as i32).clamp(2, max_x);
        let ty = ((marker.center.y - label_h as f32 * 0.5).round() as i32).clamp(2, max_y);
        draw_label(&mut rgb, tx, ty, &label, scale, image::Rgb([255, 230, 0]));
    }
    rgb.save(path)?;
    Ok(())
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let num_threads = match args.jobs {
        None | Some(0) => None,
        Some(n) => Some(n),
    };
    let mut params = Params {
        n_crowns: args.n_crowns,
        num_threads,
        max_concurrent_images: args.max_concurrent_images,
        ..Params::default()
    };
    if let Some(layers) = args.layers {
        params.number_of_multires_layers = layers;
        params.number_of_processed_multires_layers = layers;
    }
    params.validate()?;

    let bank = match &args.bank {
        Some(path) => MarkerBank::from_reader(fs::File::open(path)?)?,
        None => MarkerBank::new(params.n_crowns)?,
    };

    // Mode fichier unique : compatibilité stricte de sortie avec la v0.1.
    if args.input.len() == 1 && !args.input[0].is_dir() {
        let t0 = Instant::now();
        let dyn_img = image::open(&args.input[0])?;
        let image = dyn_img.to_luma8();
        let markers = filter_markers(detect_with_bank(&image, &params, &bank)?, args.all);
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        drop(image);

        if let Some(path) = &args.overlay {
            save_overlay(&dyn_img, &markers, path)?;
        }
        if args.json {
            println!("{}", serde_json::to_string_pretty(&markers)?);
        } else {
            for marker in &markers {
                println!(
                    "id={:?} status={:?} center=({:.2}, {:.2}) quality={:.3}",
                    marker.id, marker.status, marker.center.x, marker.center.y, marker.quality
                );
            }
        }
        if args.stats {
            let reliable = markers
                .iter()
                .filter(|m| m.status == DetectionStatus::Reliable)
                .count();
            eprintln!(
                "image=1 reliable={reliable} elapsed_ms={elapsed_ms:.1} threads={}",
                num_threads.map_or_else(|| "auto".to_string(), |n| n.to_string())
            );
        }
        return Ok(());
    }

    // Mode batch : collecte déterministe triée, traitement parallèle puis restitution ordonnée.
    let mut files = Vec::new();
    for path in &args.input {
        if path.is_dir() {
            collect_dir_images(path, args.recursive, &mut files)?;
        } else {
            files.push(path.clone());
        }
    }
    files.sort();
    files.dedup();
    if files.is_empty() {
        return Err("aucune image trouvée dans les entrées fournies".into());
    }
    if let Some(overlay_dir) = &args.overlay {
        fs::create_dir_all(overlay_dir)?;
    }

    let t_total = Instant::now();
    let process_one = |path: &PathBuf| -> BatchFileResult {
        let t0 = Instant::now();
        let mut dyn_img = match image::open(path) {
            Ok(img) => Some(img),
            Err(err) => {
                return BatchFileResult {
                    path: path.display().to_string(),
                    markers: None,
                    elapsed_ms: None,
                    error: Some(err.to_string()),
                };
            }
        };
        let loaded = dyn_img.as_ref().expect("image ouverte").to_luma8();
        if args.overlay.is_none() {
            dyn_img = None;
        }
        let detected = match detect_with_bank(&loaded, &params, &bank) {
            Ok(ms) => filter_markers(ms, args.all),
            Err(err) => {
                return BatchFileResult {
                    path: path.display().to_string(),
                    markers: None,
                    elapsed_ms: None,
                    error: Some(err.to_string()),
                };
            }
        };
        drop(loaded);
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        if let Some(overlay_dir) = &args.overlay {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("overlay");
            let out_path = overlay_dir.join(format!("{stem}_overlay.png"));
            if let Some(img) = dyn_img.as_ref() {
                if let Err(err) = save_overlay(img, &detected, &out_path) {
                    return BatchFileResult {
                        path: path.display().to_string(),
                        markers: None,
                        elapsed_ms: Some(elapsed_ms),
                        error: Some(err.to_string()),
                    };
                }
            }
        }
        BatchFileResult {
            path: path.display().to_string(),
            markers: Some(detected),
            elapsed_ms: Some(elapsed_ms),
            error: None,
        }
    };

    let concurrency = if num_threads == Some(1) {
        1
    } else {
        params.max_concurrent_images
    };
    let results: Vec<BatchFileResult> = run_in_pool(num_threads, || {
        let mut out = Vec::with_capacity(files.len());
        if num_threads == Some(1) {
            for path in &files {
                out.push(process_one(path));
            }
        } else {
            for chunk in files.chunks(concurrency) {
                let mut chunk_res: Vec<BatchFileResult> =
                    chunk.par_iter().map(process_one).collect();
                out.append(&mut chunk_res);
            }
        }
        out
    });
    let total_ms = t_total.elapsed().as_secs_f64() * 1000.0;

    if args.json {
        println!("{}", serde_json::to_string_pretty(&results)?);
    } else {
        for item in &results {
            if let Some(err) = &item.error {
                println!("{}: ERREUR {err}", item.path);
            } else if let Some(ms) = &item.markers {
                let ms_str = item
                    .elapsed_ms
                    .map(|v| format!("{v:.1}ms"))
                    .unwrap_or_default();
                println!("{} ({} marqueurs, {ms_str})", item.path, ms.len());
                for marker in ms {
                    println!(
                        "  id={:?} status={:?} center=({:.2}, {:.2}) quality={:.3}",
                        marker.id, marker.status, marker.center.x, marker.center.y, marker.quality
                    );
                }
            }
        }
    }

    if args.stats {
        let ok_count = results.iter().filter(|r| r.error.is_none()).count();
        let reliable_total: usize = results
            .iter()
            .filter_map(|r| r.markers.as_ref())
            .flat_map(|ms| ms.iter())
            .filter(|m| m.status == DetectionStatus::Reliable)
            .count();
        eprintln!(
            "images={} ok={ok_count} reliable={reliable_total} wall_ms={total_ms:.1} threads={}",
            results.len(),
            num_threads.map_or_else(|| "auto".to_string(), |n| n.to_string())
        );
    }
    Ok(())
}

/// Trace le contour d'une ellipse sur l'image de debug.
fn draw_ellipse(image: &mut image::RgbImage, ellipse: &cctag_core::Ellipse, color: image::Rgb<u8>) {
    use imageproc::drawing::draw_line_segment_mut;
    let samples = 128usize;
    for i in 0..samples {
        let t0 = i as f32 * std::f32::consts::TAU / samples as f32;
        let t1 = (i + 1) as f32 * std::f32::consts::TAU / samples as f32;
        let p0 = ellipse_point(ellipse, t0);
        let p1 = ellipse_point(ellipse, t1);
        draw_line_segment_mut(
            image,
            (p0.x.max(0.0), p0.y.max(0.0)),
            (p1.x.max(0.0), p1.y.max(0.0)),
            color,
        );
    }
}

/// Trace une croix centrée sur `center` avec un fin contour sombre pour la lisibilité.
fn draw_cross(
    image: &mut image::RgbImage,
    center: cctag_core::Point2,
    arm: f32,
    color: image::Rgb<u8>,
) {
    use imageproc::drawing::draw_line_segment_mut;
    let shadow = image::Rgb([0, 0, 0]);
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        draw_line_segment_mut(
            image,
            (center.x - arm + dx, center.y + dy),
            (center.x + arm + dx, center.y + dy),
            shadow,
        );
        draw_line_segment_mut(
            image,
            (center.x + dx, center.y - arm + dy),
            (center.x + dx, center.y + arm + dy),
            shadow,
        );
    }
    draw_line_segment_mut(
        image,
        (center.x - arm, center.y),
        (center.x + arm, center.y),
        color,
    );
    draw_line_segment_mut(
        image,
        (center.x, center.y - arm),
        (center.x, center.y + arm),
        color,
    );
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
        ],
        '3' => [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        _ => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b00100, 0b00000, 0b00100,
        ],
    }
}

/// Dessine une chaîne ASCII courte (`0..9`, `?`) avec contour sombre en police bitmap 5×7.
fn draw_label(
    image: &mut image::RgbImage,
    x0: i32,
    y0: i32,
    text: &str,
    scale: i32,
    color: image::Rgb<u8>,
) {
    let w = image.width() as i32;
    let h = image.height() as i32;
    let shadow = image::Rgb([0, 0, 0]);
    let mut plot_block = |px: i32, py: i32, c: image::Rgb<u8>| {
        for dy in 0..scale {
            for dx in 0..scale {
                let x = px + dx;
                let y = py + dy;
                if x >= 0 && x < w && y >= 0 && y < h {
                    image.put_pixel(x as u32, y as u32, c);
                }
            }
        }
    };

    for (ci, ch) in text.chars().enumerate() {
        let rows = glyph_5x7(ch);
        let cx = x0 + (ci as i32) * 6 * scale;
        // Contour sombre (1 px autour de chaque bloc)
        for (ry, &bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits >> (4 - rx)) & 1 == 1 {
                    let px = cx + rx * scale;
                    let py = y0 + (ry as i32) * scale;
                    for oy in -1..=1 {
                        for ox in -1..=1 {
                            if ox != 0 || oy != 0 {
                                plot_block(px + ox, py + oy, shadow);
                            }
                        }
                    }
                }
            }
        }
        // Avant-plan
        for (ry, &bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits >> (4 - rx)) & 1 == 1 {
                    let px = cx + rx * scale;
                    let py = y0 + (ry as i32) * scale;
                    plot_block(px, py, color);
                }
            }
        }
    }
}

fn ellipse_point(ellipse: &cctag_core::Ellipse, t: f32) -> cctag_core::Point2 {
    let ct = t.cos();
    let st = t.sin();
    let c = ellipse.angle.cos();
    let s = ellipse.angle.sin();
    let u = ellipse.a * ct;
    let v = ellipse.b * st;
    cctag_core::Point2::new(
        ellipse.center.x + c * u - s * v,
        ellipse.center.y + s * u + c * v,
    )
}
