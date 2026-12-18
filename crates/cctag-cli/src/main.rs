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
    image: &image::GrayImage,
    markers: &[DetectedMarker],
    path: &Path,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut rgb = image::DynamicImage::ImageLuma8(image.clone()).to_rgb8();
    for marker in markers {
        for ellipse in &marker.ellipses {
            draw_ellipse(&mut rgb, ellipse);
        }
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
        let image = image::open(&args.input[0])?.to_luma8();
        let markers = filter_markers(detect_with_bank(&image, &params, &bank)?, args.all);
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

        if let Some(path) = &args.overlay {
            save_overlay(&image, &markers, path)?;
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
        let loaded = match image::open(path) {
            Ok(img) => img.to_luma8(),
            Err(err) => {
                return BatchFileResult {
                    path: path.display().to_string(),
                    markers: None,
                    elapsed_ms: None,
                    error: Some(err.to_string()),
                };
            }
        };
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
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        if let Some(overlay_dir) = &args.overlay {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("overlay");
            let out_path = overlay_dir.join(format!("{stem}_overlay.png"));
            if let Err(err) = save_overlay(&loaded, &detected, &out_path) {
                return BatchFileResult {
                    path: path.display().to_string(),
                    markers: None,
                    elapsed_ms: Some(elapsed_ms),
                    error: Some(err.to_string()),
                };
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
fn draw_ellipse(image: &mut image::RgbImage, ellipse: &cctag_core::Ellipse) {
    use imageproc::drawing::draw_line_segment_mut;
    let samples = 128usize;
    let color = image::Rgb([0, 255, 0]);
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
