//! # `cctag` CLI — Pure-Rust CCTag fiducial marker detector and generator
//!
//! Command-line interface for [`cctag_core`], suitable for single images and
//! high-resolution photogrammetry batches (24+ MP) with bounded RAM usage,
//! as well as generating printable SVG/PNG calibration targets.
//!
//! ## Examples
//!
//! ```text
//! # Single image with annotated color overlay and stats
//! cctag -i photo.jpg --overlay preview.png --stats
//!
//! # Parallel batch with bounded RAM and CSV output
//! cctag -i ./survey_24mp -j 0 --max-concurrent-images 2 --csv -o targets.csv
//!
//! # Recursive JSON batch with 4-crown preset
//! cctag -i ./batch1 ./batch2 -n 4 --layers 5 --recursive --overlay ./overlays --json
//!
//! # Generate all 32 printable 3-crown SVG targets (50 mm radius)
//! cctag generate --n-crowns 3 --ids all --format svg --radius-mm 50 --out ./targets
//! ```

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use cctag_core::overlay::{render_overlay, OverlayStyle};
use cctag_core::{
    detect_with_bank, render_marker_gray_with_cross, render_marker_svg_with_cross, DetectedMarker,
    DetectionStatus, MarkerBank, Params,
};
use clap::{error::ErrorKind, CommandFactory, Parser, Subcommand, ValueEnum};
use rayon::prelude::*;
use serde::Serialize;

#[derive(Copy, Clone, Debug, ValueEnum, PartialEq, Eq)]
enum ParamsPreset {
    Default,
    LowContrast,
    LargeMarkers,
    LowMemory,
    LocalizeOnly,
}

#[derive(Debug, Parser)]
#[command(
    name = "cctag",
    version,
    about = "Pure-Rust CCTag concentric fiducial marker detector and generator"
)]
struct Args {
    #[command(subcommand)]
    command: Option<Command>,

    /// Input image(s) or directory(ies) (PNG/JPEG/TIFF/BMP).
    #[arg(short, long, num_args = 1..)]
    input: Vec<PathBuf>,

    /// Number of marker rings/crowns (3 or 4).
    #[arg(short = 'n', long)]
    n_crowns: Option<usize>,

    /// Built-in parameter preset.
    #[arg(long, value_enum, default_value_t = ParamsPreset::Default)]
    preset: ParamsPreset,

    /// Optional JSON file containing serialized `Params` overrides.
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,

    /// Custom marker signature bank file (one signature per line).
    #[arg(long)]
    bank: Option<PathBuf>,

    /// CPU thread count (0 = automatic, 1 = sequential, N >= 2 = N threads).
    #[arg(short = 'j', long, visible_alias = "threads")]
    jobs: Option<usize>,

    /// Maximum number of images decoded/processed concurrently in batch mode (>= 1).
    #[arg(long, visible_alias = "concurrent-images", default_value_t = 2)]
    max_concurrent_images: usize,

    /// Number of multi-resolution pyramid layers to process.
    #[arg(long)]
    layers: Option<usize>,

    /// Recursively scan subdirectories when an input is a directory.
    #[arg(long)]
    recursive: bool,

    /// Write results as JSON.
    #[arg(long)]
    json: bool,

    /// Write results as CSV.
    #[arg(long)]
    csv: bool,

    /// Write text/JSON/CSV output to a file instead of stdout.
    #[arg(short = 'o', long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Save an annotated color overlay image (file in single mode, directory in batch mode).
    #[arg(long)]
    overlay: Option<PathBuf>,

    /// Include unidentified/rejected candidates in output.
    #[arg(long)]
    all: bool,

    /// Print execution timing and summary statistics to stderr.
    #[arg(long)]
    stats: bool,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Generate printable CCTag targets (vector SVG in mm or oversampled raster PNG).
    Generate(GenerateArgs),
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum MarkerFormat {
    Svg,
    Png,
}

#[derive(Debug, Parser)]
struct GenerateArgs {
    /// Number of crowns (3 -> IDs 0..=31, 4 -> IDs 0..=127).
    #[arg(short = 'n', long, default_value_t = 3)]
    n_crowns: usize,

    /// 0-based marker ID(s) to generate: e.g. "0", "0,5,12", "0..=31", "0..8", or "all".
    #[arg(long, default_value = "all")]
    ids: String,

    /// Destination directory (created if it does not exist).
    #[arg(short, long, default_value = ".")]
    out: PathBuf,

    /// Output format (`svg` vector in mm or `png` 8x8 oversampled raster).
    #[arg(long, value_enum, default_value_t = MarkerFormat::Svg)]
    format: MarkerFormat,

    /// Outer marker radius in millimeters (SVG).
    #[arg(long, default_value_t = 50.0)]
    radius_mm: f32,

    /// White margin around the marker in millimeters (SVG).
    #[arg(long, default_value_t = 15.0)]
    margin_mm: f32,

    /// Square image size in pixels (PNG).
    #[arg(long, default_value_t = 512)]
    size_px: u32,

    /// White margin ratio on each side (PNG, 0.0..0.45).
    #[arg(long, default_value_t = 0.15)]
    margin_ratio: f32,

    /// Hide the `#id` text label in SVG margins.
    #[arg(long)]
    no_label: bool,

    /// Add a centered gray cross inside the white inner disk (equivalent to `--addCross`).
    #[arg(long)]
    add_cross: bool,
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
            let start: usize = a.parse().map_err(|_| format!("invalid ID: {a}"))?;
            let end: usize = b.parse().map_err(|_| format!("invalid ID: {b}"))?;
            ids.extend(start..=end);
        } else if let Some((a, b)) = part.split_once("..") {
            let start: usize = a.parse().map_err(|_| format!("invalid ID: {a}"))?;
            let end: usize = b.parse().map_err(|_| format!("invalid ID: {b}"))?;
            ids.extend(start..end);
        } else {
            let id: usize = part.parse().map_err(|_| format!("invalid ID: {part}"))?;
            ids.push(id);
        }
    }
    if ids.is_empty() {
        return Err("no marker IDs provided".into());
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
                let svg = render_marker_svg_with_cross(
                    *id,
                    gen.n_crowns,
                    gen.radius_mm,
                    gen.margin_mm,
                    !gen.no_label,
                    gen.add_cross,
                )?;
                let path = gen.out.join(format!("cctag{}_{id:04}.svg", gen.n_crowns));
                fs::write(path, svg)?;
            }
            MarkerFormat::Png => {
                let img = render_marker_gray_with_cross(
                    *id,
                    gen.n_crowns,
                    gen.size_px,
                    gen.margin_ratio,
                    gen.add_cross,
                )?;
                let path = gen.out.join(format!("cctag{}_{id:04}.png", gen.n_crowns));
                img.save(path)?;
            }
        }
    }
    println!("Generated {} marker(s) in {}", ids.len(), gen.out.display());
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

fn build_params(args: &Args) -> std::result::Result<Params, Box<dyn std::error::Error>> {
    let crowns = args.n_crowns.unwrap_or(3);
    let mut params = if let Some(config_path) = &args.config {
        let raw = fs::read_to_string(config_path)?;
        let mut loaded: Params = serde_json::from_str(&raw)?;
        if let Some(n) = args.n_crowns {
            loaded.n_crowns = n;
        }
        loaded
    } else {
        match args.preset {
            ParamsPreset::Default => Params {
                n_crowns: crowns,
                ..Params::default()
            },
            ParamsPreset::LowContrast => Params::for_low_contrast(crowns),
            ParamsPreset::LargeMarkers => Params::for_large_markers(crowns),
            ParamsPreset::LowMemory => Params::low_memory(crowns),
            ParamsPreset::LocalizeOnly => Params::localize_only(crowns),
        }
    };

    if let Some(jobs) = args.jobs {
        params.num_threads = if jobs == 0 { None } else { Some(jobs) };
    }
    params.max_concurrent_images = args.max_concurrent_images;
    if let Some(layers) = args.layers {
        params.number_of_multires_layers = layers;
        params.number_of_processed_multires_layers = layers;
    }
    params.validate()?;
    Ok(params)
}

fn unique_overlay_names(files: &[PathBuf]) -> Vec<String> {
    let mut stem_counts: HashMap<String, usize> = HashMap::new();
    for path in files {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("overlay")
            .to_string();
        *stem_counts.entry(stem).or_insert(0) += 1;
    }

    files
        .iter()
        .enumerate()
        .map(|(idx, path)| {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("overlay");
            if stem_counts.get(stem).copied().unwrap_or(0) > 1 {
                format!("{idx:04}_{stem}_overlay.png")
            } else {
                format!("{stem}_overlay.png")
            }
        })
        .collect()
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
        _ => "Unknown",
    }
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn write_csv_rows(
    out: &mut impl Write,
    image_label: &str,
    markers: &[DetectedMarker],
) -> std::io::Result<()> {
    let escaped = csv_escape(image_label);
    for m in markers {
        let id_str = m.id.map_or_else(String::new, |v| v.to_string());
        let (a, b, angle) = m
            .outer_ellipse()
            .map(|e| (e.a, e.b, e.angle))
            .unwrap_or((0.0, 0.0, 0.0));
        writeln!(
            out,
            "{escaped},{id_str},{},{:.6},{:.6},{a:.6},{b:.6},{angle:.6},{:.6},{}",
            status_name(m.status),
            m.center.x,
            m.center.y,
            m.quality,
            m.pyramid_level
        )?;
    }
    Ok(())
}

fn open_output_writer(path: Option<&Path>) -> std::io::Result<Box<dyn Write>> {
    match path {
        Some(p) => {
            if let Some(parent) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
                fs::create_dir_all(parent)?;
            }
            Ok(Box::new(std::io::BufWriter::new(fs::File::create(p)?)))
        }
        None => Ok(Box::new(std::io::BufWriter::new(std::io::stdout().lock()))),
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
                "'-i, --input' is required (or use the 'generate' subcommand)",
            )
            .exit();
    }
    if args.json && args.csv {
        Args::command()
            .error(
                ErrorKind::ArgumentConflict,
                "--json and --csv are mutually exclusive",
            )
            .exit();
    }

    let params = build_params(&args)?;
    let num_threads = params.num_threads;

    let bank = match &args.bank {
        Some(path) => MarkerBank::from_reader(fs::File::open(path)?)?,
        None => MarkerBank::new(params.n_crowns)?,
    };
    let overlay_style = OverlayStyle::default();
    let mut out_writer = open_output_writer(args.output.as_deref())?;

    // Single-file mode: preserves clean flat JSON array output.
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
            writeln!(out_writer, "{}", serde_json::to_string_pretty(&markers)?)?;
        } else if args.csv {
            writeln!(
                out_writer,
                "image,id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level"
            )?;
            write_csv_rows(
                &mut out_writer,
                &args.input[0].display().to_string(),
                &markers,
            )?;
        } else {
            for marker in &markers {
                writeln!(
                    out_writer,
                    "id={:?} status={:?} center=({:.2}, {:.2}) quality={:.3}",
                    marker.id, marker.status, marker.center.x, marker.center.y, marker.quality
                )?;
            }
        }
        out_writer.flush()?;
        if args.stats {
            let reliable = markers.iter().filter(|m| m.is_reliable()).count();
            eprintln!(
                "image=1 reliable={reliable} elapsed_ms={elapsed_ms:.1} threads={}",
                num_threads.map_or_else(|| "auto".to_string(), |n| n.to_string())
            );
        }
        return Ok(());
    }

    // Batch mode: deterministic sorted collection, bounded-RAM parallel processing.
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
        return Err("no supported images found in the provided inputs".into());
    }
    if let Some(overlay_dir) = &args.overlay {
        fs::create_dir_all(overlay_dir)?;
    }

    let overlay_names = unique_overlay_names(&files);
    let jobs_indexed: Vec<(usize, &PathBuf, &str)> = files
        .iter()
        .zip(overlay_names.iter())
        .enumerate()
        .map(|(idx, (path, name))| (idx, path, name.as_str()))
        .collect();

    let t_total = Instant::now();
    let process_one = |&(_idx, path, overlay_name): &(usize, &PathBuf, &str)| -> BatchFileResult {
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
        let loaded = dyn_img.as_ref().expect("opened image").to_luma8();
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
            let out_path = overlay_dir.join(overlay_name);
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
        let mut out = Vec::with_capacity(jobs_indexed.len());
        if num_threads == Some(1) {
            for item in &jobs_indexed {
                out.push(process_one(item));
            }
        } else {
            for chunk in jobs_indexed.chunks(concurrency) {
                let mut chunk_res: Vec<BatchFileResult> =
                    chunk.par_iter().map(process_one).collect();
                out.append(&mut chunk_res);
            }
        }
        out
    });
    let total_ms = t_total.elapsed().as_secs_f64() * 1000.0;

    if args.json {
        writeln!(out_writer, "{}", serde_json::to_string_pretty(&results)?)?;
    } else if args.csv {
        writeln!(
            out_writer,
            "image,id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level"
        )?;
        for item in &results {
            if let Some(ms) = &item.markers {
                write_csv_rows(&mut out_writer, &item.path, ms)?;
            } else if let Some(err) = &item.error {
                eprintln!("{}: ERROR {err}", item.path);
            }
        }
    } else {
        for item in &results {
            if let Some(err) = &item.error {
                writeln!(out_writer, "{}: ERROR {err}", item.path)?;
            } else if let Some(ms) = &item.markers {
                let ms_str = item
                    .elapsed_ms
                    .map(|v| format!("{v:.1}ms"))
                    .unwrap_or_default();
                writeln!(out_writer, "{} ({} markers, {ms_str})", item.path, ms.len())?;
                for marker in ms {
                    writeln!(
                        out_writer,
                        "  id={:?} status={:?} center=({:.2}, {:.2}) quality={:.3}",
                        marker.id, marker.status, marker.center.x, marker.center.y, marker.quality
                    )?;
                }
            }
        }
    }
    out_writer.flush()?;

    let error_count = results.iter().filter(|r| r.error.is_some()).count();
    if args.stats {
        let ok_count = results.len() - error_count;
        let reliable_total: usize = results
            .iter()
            .filter_map(|r| r.markers.as_ref())
            .flat_map(|ms| ms.iter())
            .filter(|m| m.is_reliable())
            .count();
        eprintln!(
            "images={} ok={ok_count} errors={error_count} reliable={reliable_total} wall_ms={total_ms:.1} threads={}",
            results.len(),
            num_threads.map_or_else(|| "auto".to_string(), |n| n.to_string())
        );
    }

    if error_count > 0 {
        return Err(format!("{error_count} image(s) failed during batch processing").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ids_spec_supports_single_ranges_and_all() {
        assert_eq!(parse_ids_spec("0", 32).unwrap(), vec![0]);
        assert_eq!(parse_ids_spec("0, 5, 12", 32).unwrap(), vec![0, 5, 12]);
        assert_eq!(parse_ids_spec("2..5", 32).unwrap(), vec![2, 3, 4]);
        assert_eq!(parse_ids_spec("2..=4", 32).unwrap(), vec![2, 3, 4]);
        assert_eq!(parse_ids_spec("all", 4).unwrap(), vec![0, 1, 2, 3]);
        assert!(parse_ids_spec("abc", 32).is_err());
        assert!(parse_ids_spec("   ", 32).is_err());
    }

    #[test]
    fn supported_image_extensions_are_case_insensitive() {
        assert!(is_supported_image(Path::new("a.png")));
        assert!(is_supported_image(Path::new("a.JPG")));
        assert!(is_supported_image(Path::new("a.tiff")));
        assert!(is_supported_image(Path::new("a.BMP")));
        assert!(!is_supported_image(Path::new("a.txt")));
    }

    #[test]
    fn unique_overlay_names_disambiguates_collisions() {
        let files = vec![
            PathBuf::from("dir1/img.jpg"),
            PathBuf::from("dir2/img.jpg"),
            PathBuf::from("dir2/other.png"),
        ];
        assert_eq!(
            unique_overlay_names(&files),
            vec![
                "0000_img_overlay.png",
                "0001_img_overlay.png",
                "other_overlay.png"
            ]
        );
    }

    #[test]
    fn csv_escape_handles_special_chars() {
        assert_eq!(csv_escape("simple.png"), "simple.png");
        assert_eq!(csv_escape("a,b.png"), "\"a,b.png\"");
        assert_eq!(csv_escape("a\"b.png"), "\"a\"\"b.png\"");
    }

    #[test]
    fn clap_command_debug_assert() {
        Args::command().debug_assert();
    }
}
