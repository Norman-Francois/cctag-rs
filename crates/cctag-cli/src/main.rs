//! # CLI `cctag` — Détecteur et générateur de marqueurs fiduciaires CCTag
//!
//! Interface en ligne de commande pour [`cctag_core`], utilisable aussi bien sur une
//! image isolée que sur un dossier complet de photogrammétrie haute résolution (24+ MP),
//! ainsi que pour générer des mires imprimables (SVG / PNG).
//!
//! ## Exemples d'utilisation
//!
//! ```text
//! # Image unique avec aperçu couleur annoté (ellipses, croix, ID) et statistiques
//! cctag -i photo.jpg --overlay controle.png --stats
//!
//! # Lot complet en parallèle avec export CSV pour photogrammétrie
//! cctag -i ./chantier_24mp -j 0 --max-concurrent-images 2 --csv > cibles.csv
//!
//! # Lot JSON avec sous-dossiers récursifs
//! cctag -i ./lot1 ./lot2 -n 4 --layers 5 --recursive --overlay ./overlays --json
//!
//! # Générer les 32 mires SVG 3 couronnes prêtes à imprimer (rayon 50 mm)
//! cctag generate --n-crowns 3 --ids all --format svg --radius-mm 50 --out ./cibles
//! ```

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use cctag_core::overlay::{render_overlay, OverlayStyle};
use cctag_core::{
    detect_with_bank, render_marker_gray, render_marker_svg, DetectedMarker, DetectionStatus,
    MarkerBank, Params,
};
use clap::{error::ErrorKind, CommandFactory, Parser, Subcommand, ValueEnum};
use rayon::prelude::*;
use serde::Serialize;

#[derive(Debug, Parser)]
#[command(name = "cctag", about = "Détection et génération de marqueurs CCTag")]
struct Args {
    #[command(subcommand)]
    command: Option<Command>,

    /// Image(s) ou dossier(s) d'entrée (PNG/JPEG/TIFF/BMP).
    #[arg(short, long, num_args = 1..)]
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

    /// Écrit les résultats au format CSV sur la sortie standard.
    #[arg(long)]
    csv: bool,

    /// Sauvegarde une image couleur annotée (fichier en mode simple, dossier en mode batch).
    #[arg(long)]
    overlay: Option<PathBuf>,

    /// Affiche aussi les candidats non identifiés (ADR-0024).
    #[arg(long)]
    all: bool,

    /// Affiche le temps d'exécution et les statistiques sur stderr.
    #[arg(long)]
    stats: bool,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Génère des mires CCTag imprimables (SVG vectoriel en mm ou PNG sur-échantillonné).
    Generate(GenerateArgs),
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum MarkerFormat {
    Svg,
    Png,
}

#[derive(Debug, Parser)]
struct GenerateArgs {
    /// Nombre de couronnes (3 → IDs 0..=31, 4 → IDs 0..=127).
    #[arg(short = 'n', long, default_value_t = 3)]
    n_crowns: usize,

    /// Identifiant(s) 0-based à générer : ex. "0", "0,5,12", "0..=31", "0..8" ou "all".
    #[arg(long, default_value = "all")]
    ids: String,

    /// Dossier de destination (créé si inexistant).
    #[arg(short, long, default_value = ".")]
    out: PathBuf,

    /// Format de sortie (`svg` vectoriel mm ou `png` raster 8×8).
    #[arg(long, value_enum, default_value_t = MarkerFormat::Svg)]
    format: MarkerFormat,

    /// Rayon externe en millimètres (SVG).
    #[arg(long, default_value_t = 50.0)]
    radius_mm: f32,

    /// Marge blanche en millimètres (SVG).
    #[arg(long, default_value_t = 15.0)]
    margin_mm: f32,

    /// Taille de l'image carrée en pixels (PNG).
    #[arg(long, default_value_t = 512)]
    size_px: u32,

    /// Fraction de marge blanche de chaque côté (PNG, 0.0..0.45).
    #[arg(long, default_value_t = 0.15)]
    margin_ratio: f32,

    /// Masque l'étiquette texte `#id` en marge des fichiers SVG.
    #[arg(long)]
    no_label: bool,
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

fn parse_ids_spec(spec: &str, max_id_exclusive: usize) -> std::result::Result<Vec<usize>, String> {
    let trimmed = spec.trim();
    if trimmed.eq_ignore_ascii_case("all") {
        return Ok((0..max_id_exclusive).collect());
    }
    let mut ids = Vec::new();
    for part in trimmed.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if let Some((a, b)) = part.split_once("..=") {
            let start: usize = a.parse().map_err(|_| format!("ID invalide : {a}"))?;
            let end: usize = b.parse().map_err(|_| format!("ID invalide : {b}"))?;
            ids.extend(start..=end);
        } else if let Some((a, b)) = part.split_once("..") {
            let start: usize = a.parse().map_err(|_| format!("ID invalide : {a}"))?;
            let end: usize = b.parse().map_err(|_| format!("ID invalide : {b}"))?;
            ids.extend(start..end);
        } else {
            let id: usize = part.parse().map_err(|_| format!("ID invalide : {part}"))?;
            ids.push(id);
        }
    }
    if ids.is_empty() {
        return Err("aucun identifiant fourni".into());
    }
    Ok(ids)
}

fn run_generate(gen: &GenerateArgs) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let bank = MarkerBank::new(gen.n_crowns)?;
    let ids = parse_ids_spec(&gen.ids, bank.len()).map_err(std::io::Error::other)?;
    fs::create_dir_all(&gen.out)?;

    for id in &ids {
        match gen.format {
            MarkerFormat::Svg => {
                let svg = render_marker_svg(
                    *id,
                    gen.n_crowns,
                    gen.radius_mm,
                    gen.margin_mm,
                    !gen.no_label,
                )?;
                let path = gen.out.join(format!("cctag{}_{id:04}.svg", gen.n_crowns));
                fs::write(path, svg)?;
            }
            MarkerFormat::Png => {
                let img = render_marker_gray(*id, gen.n_crowns, gen.size_px, gen.margin_ratio)?;
                let path = gen.out.join(format!("cctag{}_{id:04}.png", gen.n_crowns));
                img.save(path)?;
            }
        }
    }
    println!(
        "{} mire(s) générée(s) dans {}",
        ids.len(),
        gen.out.display()
    );
    Ok(())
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

fn status_name(status: DetectionStatus) -> &'static str {
    match status {
        DetectionStatus::Reliable => "Reliable",
        DetectionStatus::Unidentified => "Unidentified",
        DetectionStatus::NoSelectedCuts => "NoSelectedCuts",
        DetectionStatus::Rejected => "Rejected",
    }
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn print_csv_rows(image_label: &str, markers: &[DetectedMarker]) {
    let escaped = csv_escape(image_label);
    for m in markers {
        let id_str = m.id.map_or_else(String::new, |v| v.to_string());
        let (a, b, angle) = m
            .outer_ellipse()
            .map(|e| (e.a, e.b, e.angle))
            .unwrap_or((0.0, 0.0, 0.0));
        println!(
            "{escaped},{id_str},{},{:.6},{:.6},{a:.6},{b:.6},{angle:.6},{:.6},{}",
            status_name(m.status),
            m.center.x,
            m.center.y,
            m.quality,
            m.pyramid_level
        );
    }
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    if let Some(Command::Generate(gen)) = &args.command {
        return run_generate(gen);
    }
    if args.input.is_empty() {
        Args::command()
            .error(
                ErrorKind::MissingRequiredArgument,
                "l'argument '-i, --input' est requis (ou utilisez la sous-commande 'generate')",
            )
            .exit();
    }
    if args.json && args.csv {
        Args::command()
            .error(
                ErrorKind::ArgumentConflict,
                "--json et --csv sont mutuellement exclusifs",
            )
            .exit();
    }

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
    let overlay_style = OverlayStyle::default();

    // Mode fichier unique : compatibilité stricte de sortie avec la v0.1.
    if args.input.len() == 1 && !args.input[0].is_dir() {
        let t0 = Instant::now();
        let dyn_img = image::open(&args.input[0])?;
        let image = dyn_img.to_luma8();
        let markers = filter_markers(detect_with_bank(&image, &params, &bank)?, args.all);
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        drop(image);

        if let Some(path) = &args.overlay {
            render_overlay(&dyn_img, &markers, &overlay_style).save(path)?;
        }
        if args.json {
            println!("{}", serde_json::to_string_pretty(&markers)?);
        } else if args.csv {
            println!("image,id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level");
            print_csv_rows(&args.input[0].display().to_string(), &markers);
        } else {
            for marker in &markers {
                println!(
                    "id={:?} status={:?} center=({:.2}, {:.2}) quality={:.3}",
                    marker.id, marker.status, marker.center.x, marker.center.y, marker.quality
                );
            }
        }
        if args.stats {
            let reliable = markers.iter().filter(|m| m.is_reliable()).count();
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
                if let Err(err) = render_overlay(img, &detected, &overlay_style).save(&out_path) {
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
    } else if args.csv {
        println!("image,id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level");
        for item in &results {
            if let Some(ms) = &item.markers {
                print_csv_rows(&item.path, ms);
            } else if let Some(err) = &item.error {
                eprintln!("{}: ERREUR {err}", item.path);
            }
        }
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
            .filter(|m| m.is_reliable())
            .count();
        eprintln!(
            "images={} ok={ok_count} reliable={reliable_total} wall_ms={total_ms:.1} threads={}",
            results.len(),
            num_threads.map_or_else(|| "auto".to_string(), |n| n.to_string())
        );
    }
    Ok(())
}
