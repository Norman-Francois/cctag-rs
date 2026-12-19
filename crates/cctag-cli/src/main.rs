//! # `cctag` CLI — Pure-Rust CCTag fiducial marker detector and generator
//!
//! Command-line interface for [`cctag_core`], suitable for single images and
//! high-resolution photogrammetry batches (24+ MP) with bounded RAM usage,
//! photogrammetry exports, debug diagnostics, and generating printable SVG/PNG
//! calibration targets.
//!
//! ## Examples
//!
//! ```text
//! # Single image with annotated color overlay and stats (backward-compatible)
//! cctag -i photo.jpg --overlay preview.png --stats
//!
//! # Explicit detect subcommand with Metashape CSV export
//! cctag detect -i ./survey_24mp --format metashape -o targets.csv
//!
//! # Batch from a file list with debug diagnostics
//! cctag detect --from-file images.txt --debug-dir ./debug --format meshroom -o out.json
//!
//! # Generate a starter params.json config
//! cctag init-config --preset low-contrast -n 4 -o params.json
//!
//! # Generate shell completions
//! cctag completions bash > ~/.local/share/bash-completion/completions/cctag
//!
//! # Generate all 32 printable 3-crown SVG targets (50 mm radius)
//! cctag generate --n-crowns 3 --ids all --format svg --radius-mm 50 --out ./targets
//!
//! # Generate a printable A4 PDF marker sheet
//! cctag generate --n-crowns 3 --ids 0..=8 --format pdf --paper a4 --out ./targets
//! ```

#![forbid(unsafe_code)]

mod completions;
mod debug;
mod export;

use std::collections::HashMap;
use std::fs;
use std::io::{self, BufRead, BufReader, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use cctag_core::overlay::{render_overlay, OverlayStyle};
use cctag_core::{
    detect_with_bank, render_marker_gray_with_cross, render_marker_sheet_pdf,
    render_marker_svg_with_cross, DetectedMarker, DetectionStatus, Detector, MarkerBank, PaperSize,
    Params, PdfSheetOptions,
};
use clap::{error::ErrorKind, CommandFactory, Parser, Subcommand, ValueEnum};
use image::DynamicImage;
use indicatif::{ProgressBar, ProgressDrawTarget, ProgressStyle};
use rayon::prelude::*;
use walkdir::WalkDir;

use completions::{generate_completion_script, CompletionShell};
use export::{
    resolve_output_format, write_batch_output, write_single_output, BatchFileResult, OutputFormat,
};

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

    #[command(flatten)]
    detect: DetectArgs,
}

#[derive(Debug, Parser)]
struct DetectArgs {
    /// Input image(s) or directory(ies) (PNG/JPEG/TIFF/BMP).
    #[arg(short, long, num_args = 1..)]
    input: Vec<PathBuf>,

    /// Read image paths one per line from a file (ignores blank lines and `#` comments; `-` for stdin).
    /// Runs in batch mode for predictable output schemas.
    #[arg(long, value_name = "FILE")]
    from_file: Option<PathBuf>,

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

    /// Output format (`text`, `json`, `csv`, `metashape`, `meshroom`, or `colmap`).
    #[arg(long, value_enum)]
    format: Option<OutputFormat>,

    /// Write results as JSON (shortcut for `--format json`).
    #[arg(long)]
    json: bool,

    /// Write results as CSV (shortcut for `--format csv`).
    #[arg(long)]
    csv: bool,

    /// Write text/JSON/CSV/export output to a file instead of stdout.
    #[arg(short = 'o', long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Save an annotated color overlay image (file in single mode, directory in batch mode).
    #[arg(long)]
    overlay: Option<PathBuf>,

    /// Include unidentified/rejected candidates in output.
    #[arg(long)]
    all: bool,

    /// Apply min/max linear scaling to 8-bit for 16-bit scientific images (TIFF/PNG).
    #[arg(long)]
    normalize_16bit: bool,

    /// Write per-image diagnostic summary JSON and an overlay PNG including ALL candidates.
    #[arg(long, value_name = "DIR")]
    debug_dir: Option<PathBuf>,

    /// Suppress progress and informational messages on stderr.
    #[arg(short = 'q', long)]
    quiet: bool,

    /// Print execution timing and summary statistics to stderr.
    #[arg(long)]
    stats: bool,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Detect CCTag markers in image(s), directory(ies), or a path list file.
    Detect(DetectArgs),
    /// Generate printable CCTag targets (vector SVG in mm, raster PNG, or multi-page PDF sheet).
    Generate(GenerateArgs),
    /// Print or save an editable starter `params.json` configuration.
    InitConfig(InitConfigArgs),
    /// Generate shell completion scripts via `clap_complete`.
    Completions(CompletionsArgs),
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum MarkerFormat {
    Svg,
    Png,
    Pdf,
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum PaperArg {
    A4,
    Letter,
    A3,
}

impl PaperArg {
    fn into_paper_size(self) -> PaperSize {
        match self {
            Self::A4 => PaperSize::A4,
            Self::Letter => PaperSize::Letter,
            Self::A3 => PaperSize::A3,
        }
    }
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

    /// Output format (`svg` vector in mm, `png` 8x8 oversampled raster, or `pdf` marker sheet).
    #[arg(long, value_enum, default_value_t = MarkerFormat::Svg)]
    format: MarkerFormat,

    /// Paper format for PDF marker sheets (`a4`, `letter`, or `a3`).
    #[arg(long, value_enum, default_value_t = PaperArg::A4)]
    paper: PaperArg,

    /// Outer marker radius in millimeters (default: 50 for SVG, 35 for PDF).
    #[arg(long)]
    radius_mm: Option<f32>,

    /// White margin around each marker in millimeters (default: 15 for SVG, 12 for PDF).
    #[arg(long)]
    margin_mm: Option<f32>,

    /// Square image size in pixels (PNG).
    #[arg(long, default_value_t = 512)]
    size_px: u32,

    /// White margin ratio on each side (PNG, 0.0..0.45).
    #[arg(long, default_value_t = 0.15)]
    margin_ratio: f32,

    /// Hide the `#id` text label in SVG/PDF margins.
    #[arg(long)]
    no_label: bool,

    /// Add a centered gray cross inside the white inner disk (equivalent to `--addCross`).
    #[arg(long)]
    add_cross: bool,
}

#[derive(Debug, Parser)]
struct InitConfigArgs {
    /// Built-in parameter preset to emit.
    #[arg(long, value_enum, default_value_t = ParamsPreset::Default)]
    preset: ParamsPreset,

    /// Number of marker rings/crowns (3 or 4).
    #[arg(short = 'n', long, default_value_t = 3)]
    n_crowns: usize,

    /// Write JSON config to a file instead of stdout.
    #[arg(short = 'o', long, value_name = "FILE")]
    output: Option<PathBuf>,
}

#[derive(Debug, Parser)]
struct CompletionsArgs {
    /// Target shell (`bash`, `zsh`, `fish`, or `powershell`).
    #[arg(value_enum)]
    shell: CompletionShell,
}

fn params_from_preset(preset: ParamsPreset, n_crowns: usize) -> Params {
    match preset {
        ParamsPreset::Default => Params {
            n_crowns,
            ..Params::default()
        },
        ParamsPreset::LowContrast => Params::for_low_contrast(n_crowns),
        ParamsPreset::LargeMarkers => Params::for_large_markers(n_crowns),
        ParamsPreset::LowMemory => Params::low_memory(n_crowns),
        ParamsPreset::LocalizeOnly => Params::localize_only(n_crowns),
    }
}

fn parse_ids_spec(spec: &str, max_id_exclusive: usize) -> Result<Vec<usize>, String> {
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

fn run_generate(gen: &GenerateArgs) -> Result<(), Box<dyn std::error::Error>> {
    let bank = MarkerBank::new(gen.n_crowns)?;
    let ids = parse_ids_spec(&gen.ids, bank.len()).map_err(io::Error::other)?;
    fs::create_dir_all(&gen.out)?;

    if matches!(gen.format, MarkerFormat::Pdf) {
        let paper = gen.paper.into_paper_size();
        let defaults = PdfSheetOptions::default();
        let options = PdfSheetOptions {
            paper,
            outer_radius_mm: gen.radius_mm.unwrap_or(defaults.outer_radius_mm),
            cell_margin_mm: gen.margin_mm.unwrap_or(defaults.cell_margin_mm),
            show_id_label: !gen.no_label,
            add_cross: gen.add_cross,
            ..defaults
        };
        let pdf = render_marker_sheet_pdf(&ids, gen.n_crowns, &options)?;
        let paper_slug = paper.label().to_ascii_lowercase();
        let path = gen
            .out
            .join(format!("cctag{}_sheet_{paper_slug}.pdf", gen.n_crowns));
        fs::write(&path, pdf)?;
        println!(
            "Generated PDF sheet with {} marker(s) at {}",
            ids.len(),
            path.display()
        );
        return Ok(());
    }

    let radius_mm = gen.radius_mm.unwrap_or(50.0);
    let margin_mm = gen.margin_mm.unwrap_or(15.0);
    for id in &ids {
        match gen.format {
            MarkerFormat::Svg => {
                let svg = render_marker_svg_with_cross(
                    *id,
                    gen.n_crowns,
                    radius_mm,
                    margin_mm,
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
            MarkerFormat::Pdf => unreachable!("handled above"),
        }
    }
    println!("Generated {} marker(s) in {}", ids.len(), gen.out.display());
    Ok(())
}

fn run_init_config(cfg: &InitConfigArgs) -> Result<(), Box<dyn std::error::Error>> {
    let params = params_from_preset(cfg.preset, cfg.n_crowns);
    params.validate()?;
    let json = serde_json::to_string_pretty(&params)?;
    let mut writer = open_output_writer(cfg.output.as_deref())?;
    writeln!(writer, "{json}")?;
    writer.flush()?;
    Ok(())
}

fn run_completions(args: &CompletionsArgs) -> Result<(), Box<dyn std::error::Error>> {
    let script = generate_completion_script(args.shell);
    let mut stdout = io::stdout().lock();
    stdout.write_all(script.as_bytes())?;
    stdout.flush()?;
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

fn collect_dir_images(dir: &Path, recursive: bool, out: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut walker = WalkDir::new(dir).follow_links(false).sort_by_file_name();
    if !recursive {
        walker = walker.max_depth(1);
    }
    let mut found = Vec::new();
    for entry_res in walker {
        match entry_res {
            Ok(entry) => {
                if entry.file_type().is_file() && is_supported_image(entry.path()) {
                    found.push(entry.into_path());
                }
            }
            Err(err) if err.depth() == 0 => return Err(io::Error::from(err)),
            Err(_) => continue,
        }
    }
    found.sort();
    out.extend(found);
    Ok(())
}

fn parse_path_list(reader: impl BufRead) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        paths.push(PathBuf::from(trimmed));
    }
    Ok(paths)
}

fn read_paths_from_file(path: &Path) -> io::Result<Vec<PathBuf>> {
    if path == Path::new("-") {
        parse_path_list(io::stdin().lock())
    } else {
        let file = fs::File::open(path)?;
        parse_path_list(BufReader::new(file))
    }
}

fn build_params(args: &DetectArgs) -> Result<Params, Box<dyn std::error::Error>> {
    let crowns = args.n_crowns.unwrap_or(3);
    let mut params = if let Some(config_path) = &args.config {
        let raw = fs::read_to_string(config_path)?;
        let mut loaded: Params = serde_json::from_str(&raw)?;
        if let Some(n) = args.n_crowns {
            loaded.n_crowns = n;
        }
        loaded
    } else {
        params_from_preset(args.preset, crowns)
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

fn unique_base_stems(files: &[PathBuf]) -> Vec<String> {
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
                format!("{idx:04}_{stem}")
            } else {
                stem.to_string()
            }
        })
        .collect()
}

/// Runs `f` inside at most one Rayon thread pool for the entire batch.
///
/// Inside `f`, callers pass `num_threads: None` (unless sequential `Some(1)`)
/// so per-image detection reuses the already-installed pool and never spawns
/// a nested or redundant thread pool per image.
fn run_in_batch_pool<R: Send>(jobs: Option<usize>, quiet: bool, f: impl FnOnce() -> R + Send) -> R {
    match jobs {
        Some(1) | None => f(),
        Some(n) => match rayon::ThreadPoolBuilder::new().num_threads(n).build() {
            Ok(pool) => pool.install(f),
            Err(err) => {
                if !quiet {
                    eprintln!(
                        "warning: failed to build {n}-thread Rayon pool ({err}); falling back to global pool"
                    );
                }
                f()
            }
        },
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

fn open_output_writer(path: Option<&Path>) -> io::Result<Box<dyn Write>> {
    match path {
        Some(p) => {
            if let Some(parent) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
                fs::create_dir_all(parent)?;
            }
            Ok(Box::new(io::BufWriter::new(fs::File::create(p)?)))
        }
        None => Ok(Box::new(io::BufWriter::new(io::stdout().lock()))),
    }
}

fn run_detect(args: &DetectArgs) -> Result<(), Box<dyn std::error::Error>> {
    if args.input.is_empty() && args.from_file.is_none() {
        Args::command()
            .error(
                ErrorKind::MissingRequiredArgument,
                "'-i, --input' or '--from-file' is required (or use a subcommand: detect, generate, init-config, completions)",
            )
            .exit();
    }

    let output_format =
        resolve_output_format(args.format, args.json, args.csv).unwrap_or_else(|msg| {
            Args::command()
                .error(ErrorKind::ArgumentConflict, msg)
                .exit();
        });

    let params = build_params(args)?;
    let num_threads = params.num_threads;

    let bank = match &args.bank {
        Some(path) => MarkerBank::from_reader(fs::File::open(path)?)?,
        None => MarkerBank::new(params.n_crowns)?,
    };
    let overlay_style = OverlayStyle::default();
    let mut out_writer = open_output_writer(args.output.as_deref())?;

    // Single-file mode: preserves clean flat JSON array output for `--json` / `--format json`.
    if args.from_file.is_none() && args.input.len() == 1 && !args.input[0].is_dir() {
        let t0 = Instant::now();
        let path = &args.input[0];
        let dyn_img = image::open(path)?;
        let is_16bit = debug::is_16bit_image(&dyn_img);
        let (gray, normalized_16bit) = debug::to_luma8_with_options(&dyn_img, args.normalize_16bit);
        let img_stats = args
            .debug_dir
            .as_ref()
            .map(|_| debug::compute_image_stats(&gray));

        let all_markers = detect_with_bank(&gray, &params, &bank)?;
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let need_overlay_buf = args.overlay.is_some() || args.debug_dir.is_some();
        let normalized_overlay = if need_overlay_buf && normalized_16bit {
            Some(DynamicImage::ImageLuma8(gray))
        } else {
            drop(gray);
            None
        };
        let overlay_source = normalized_overlay.as_ref().unwrap_or(&dyn_img);

        if let Some(debug_dir) = &args.debug_dir {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("image");
            debug::write_debug_artifacts(&debug::DebugArtifactRequest {
                debug_dir,
                base_stem: stem,
                image_label: &path.display().to_string(),
                overlay_source,
                stats: img_stats.expect("stats computed when debug_dir is set"),
                is_16bit_source: is_16bit,
                normalized_16bit,
                params: &params,
                all_markers: &all_markers,
                overlay_style: &overlay_style,
            })?;
            if !args.quiet {
                eprintln!("Wrote debug diagnostics to {}", debug_dir.display());
            }
        }

        let markers = filter_markers(all_markers, args.all);
        if let Some(overlay_path) = &args.overlay {
            if let Some(parent) = overlay_path.parent().filter(|d| !d.as_os_str().is_empty()) {
                fs::create_dir_all(parent)?;
            }
            render_overlay(overlay_source, &markers, &overlay_style).save(overlay_path)?;
        }

        write_single_output(
            &mut out_writer,
            output_format,
            &path.display().to_string(),
            &markers,
        )?;
        out_writer.flush()?;
        if args.stats && !args.quiet {
            let reliable = markers.iter().filter(|m| m.is_reliable()).count();
            eprintln!(
                "image=1 reliable={reliable} elapsed_ms={elapsed_ms:.1} threads={}",
                num_threads.map_or_else(|| "auto".to_string(), |n| n.to_string())
            );
        }
        return Ok(());
    }

    // Batch mode: deterministic sorted collection, bounded-RAM single-pool parallel processing.
    let mut raw_inputs = args.input.clone();
    if let Some(list_path) = &args.from_file {
        raw_inputs.extend(read_paths_from_file(list_path)?);
    }

    let mut files = Vec::new();
    for path in &raw_inputs {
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
    if let Some(debug_dir) = &args.debug_dir {
        fs::create_dir_all(debug_dir)?;
    }

    let base_stems = unique_base_stems(&files);
    let jobs_indexed: Vec<(usize, &PathBuf, &str)> = files
        .iter()
        .zip(base_stems.iter())
        .enumerate()
        .map(|(idx, (path, stem))| (idx, path, stem.as_str()))
        .collect();

    // Reuse a single Detector inside a single Rayon pool. When running inside the
    // batch pool, set `num_threads` to `None` (unless sequential `Some(1)`) so
    // `detect_pipeline` never tries to create a second pool per image.
    let pool_params = Params {
        num_threads: if num_threads == Some(1) {
            Some(1)
        } else {
            None
        },
        ..params.clone()
    };
    let detector = Detector::with_bank(pool_params, bank)?;

    let show_progress = io::stderr().is_terminal() && !args.quiet && !args.stats;
    let progress = ProgressBar::with_draw_target(
        Some(jobs_indexed.len() as u64),
        if show_progress {
            ProgressDrawTarget::stderr()
        } else {
            ProgressDrawTarget::hidden()
        },
    );
    if show_progress {
        if let Ok(style) = ProgressStyle::with_template(
            "[{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({per_sec}, {eta}) {msg}",
        ) {
            progress.set_style(style.progress_chars("#>-"));
        }
    }
    let need_overlay_buf = args.overlay.is_some() || args.debug_dir.is_some();

    let report_progress = |path: &Path| {
        if show_progress {
            let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("image");
            progress.set_message(name.to_string());
        }
        progress.inc(1);
    };

    let t_total = Instant::now();
    let process_one = |&(_idx, path, base_stem): &(usize, &PathBuf, &str)| -> BatchFileResult {
        let t0 = Instant::now();
        let mut dyn_img = match image::open(path) {
            Ok(img) => Some(img),
            Err(err) => {
                report_progress(path);
                return BatchFileResult {
                    path: path.display().to_string(),
                    markers: None,
                    elapsed_ms: None,
                    error: Some(err.to_string()),
                };
            }
        };

        let is_16bit = debug::is_16bit_image(dyn_img.as_ref().expect("opened image"));
        let (loaded, normalized_16bit) = debug::to_luma8_with_options(
            dyn_img.as_ref().expect("opened image"),
            args.normalize_16bit,
        );
        let img_stats = args
            .debug_dir
            .as_ref()
            .map(|_| debug::compute_image_stats(&loaded));

        if !need_overlay_buf || normalized_16bit {
            dyn_img = None;
        }

        let all_markers = match detector.detect(&loaded) {
            Ok(ms) => ms,
            Err(err) => {
                report_progress(path);
                return BatchFileResult {
                    path: path.display().to_string(),
                    markers: None,
                    elapsed_ms: None,
                    error: Some(err.to_string()),
                };
            }
        };

        let normalized_overlay = if need_overlay_buf && normalized_16bit {
            Some(DynamicImage::ImageLuma8(loaded))
        } else {
            drop(loaded);
            None
        };
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let overlay_source = normalized_overlay.as_ref().or(dyn_img.as_ref());
        if let (Some(debug_dir), Some(img)) = (&args.debug_dir, overlay_source) {
            if let Err(err) = debug::write_debug_artifacts(&debug::DebugArtifactRequest {
                debug_dir,
                base_stem,
                image_label: &path.display().to_string(),
                overlay_source: img,
                stats: img_stats.expect("stats computed when debug_dir is set"),
                is_16bit_source: is_16bit,
                normalized_16bit,
                params: &params,
                all_markers: &all_markers,
                overlay_style: &overlay_style,
            }) {
                report_progress(path);
                return BatchFileResult {
                    path: path.display().to_string(),
                    markers: None,
                    elapsed_ms: Some(elapsed_ms),
                    error: Some(err.to_string()),
                };
            }
        }

        let detected = filter_markers(all_markers, args.all);
        if let (Some(overlay_dir), Some(img)) = (&args.overlay, overlay_source) {
            let out_path = overlay_dir.join(format!("{base_stem}_overlay.png"));
            if let Err(err) = render_overlay(img, &detected, &overlay_style).save(&out_path) {
                report_progress(path);
                return BatchFileResult {
                    path: path.display().to_string(),
                    markers: None,
                    elapsed_ms: Some(elapsed_ms),
                    error: Some(err.to_string()),
                };
            }
        }

        report_progress(path);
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
    let results: Vec<BatchFileResult> = run_in_batch_pool(num_threads, args.quiet, || {
        let mut out = Vec::with_capacity(jobs_indexed.len());
        if concurrency <= 1 {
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
    progress.finish_and_clear();
    let total_ms = t_total.elapsed().as_secs_f64() * 1000.0;

    if let Some(debug_dir) = &args.debug_dir {
        if !args.quiet {
            eprintln!("Wrote debug diagnostics to {}", debug_dir.display());
        }
    }

    write_batch_output(&mut out_writer, output_format, &results, args.quiet)?;
    out_writer.flush()?;

    let error_count = results.iter().filter(|r| r.error.is_some()).count();
    if args.stats && !args.quiet {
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    match &args.command {
        Some(Command::Generate(gen)) => run_generate(gen),
        Some(Command::InitConfig(cfg)) => run_init_config(cfg),
        Some(Command::Completions(comp)) => run_completions(comp),
        Some(Command::Detect(detect_args)) => run_detect(detect_args),
        None => run_detect(&args.detect),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Luma, Rgb, Rgba};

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
    fn unique_base_stems_disambiguates_collisions() {
        let files = vec![
            PathBuf::from("dir1/img.jpg"),
            PathBuf::from("dir2/img.jpg"),
            PathBuf::from("dir2/other.png"),
        ];
        assert_eq!(
            unique_base_stems(&files),
            vec!["0000_img", "0001_img", "other"]
        );
    }

    #[test]
    fn csv_and_metashape_escape_commas_quotes_and_newlines() {
        let img = cctag_core::render_marker_gray(2, 3, 256, 0.15).expect("render marker");
        let bank = MarkerBank::new(3).expect("bank");
        let params = Params::default();
        let markers = detect_with_bank(&img, &params, &bank).expect("detect");
        assert_eq!(markers.len(), 1);

        let tricky_names = [
            "simple.png",
            "dir/a,b.png",
            "dir/a\"b.png",
            "dir/a, \"b\"\nc.png",
        ];

        for fmt in [OutputFormat::Csv, OutputFormat::Metashape] {
            for label in tricky_names {
                let mut buf = Vec::new();
                write_single_output(&mut buf, fmt, label, &markers).expect("write csv");
                let mut rdr = csv::ReaderBuilder::new().from_reader(buf.as_slice());
                let expected_header = match fmt {
                    OutputFormat::Csv => {
                        vec![
                            "image",
                            "id",
                            "status",
                            "x",
                            "y",
                            "a_outer",
                            "b_outer",
                            "angle_rad",
                            "quality",
                            "pyramid_level",
                        ]
                    }
                    OutputFormat::Metashape => {
                        vec!["image", "marker_id", "x_px", "y_px", "status", "quality"]
                    }
                    _ => unreachable!(),
                };
                let headers: Vec<&str> = rdr.headers().expect("headers").iter().collect();
                assert_eq!(headers, expected_header);
                let rows: Vec<csv::StringRecord> =
                    rdr.records().map(|r| r.expect("valid csv row")).collect();
                assert_eq!(rows.len(), 1);
                assert_eq!(&rows[0][0], label);
                assert_eq!(&rows[0][1], "2");
                if fmt == OutputFormat::Csv {
                    assert_eq!(&rows[0][2], "Reliable");
                    assert_eq!(rows[0].len(), 10);
                } else {
                    assert_eq!(&rows[0][4], "Reliable");
                    assert_eq!(rows[0].len(), 6);
                }
            }
        }
    }

    #[test]
    fn resolve_output_format_handles_shortcuts_and_conflicts() {
        assert_eq!(
            resolve_output_format(None, false, false).unwrap(),
            OutputFormat::Text
        );
        assert_eq!(
            resolve_output_format(None, true, false).unwrap(),
            OutputFormat::Json
        );
        assert_eq!(
            resolve_output_format(None, false, true).unwrap(),
            OutputFormat::Csv
        );
        assert_eq!(
            resolve_output_format(Some(OutputFormat::Json), true, false).unwrap(),
            OutputFormat::Json
        );
        assert_eq!(
            resolve_output_format(Some(OutputFormat::Csv), false, true).unwrap(),
            OutputFormat::Csv
        );
        assert_eq!(
            resolve_output_format(Some(OutputFormat::Metashape), false, false).unwrap(),
            OutputFormat::Metashape
        );
        assert!(resolve_output_format(None, true, true).is_err());
        assert!(resolve_output_format(Some(OutputFormat::Colmap), true, false).is_err());
        assert!(resolve_output_format(Some(OutputFormat::Meshroom), false, true).is_err());
    }

    #[test]
    fn parse_path_list_ignores_comments_and_blank_lines() {
        let input = "\n  # header comment\nimg1.png\n   \n# another\n  dir/img2.tif  \r\n";
        let parsed = parse_path_list(io::Cursor::new(input)).unwrap();
        assert_eq!(
            parsed,
            vec![PathBuf::from("img1.png"), PathBuf::from("dir/img2.tif")]
        );
    }

    #[test]
    fn normalize_16bit_scales_all_16bit_variants() {
        // 12-bit range [100, 4095] in Luma16
        let l16 = ImageBuffer::from_fn(2, 1, |x, _| Luma([if x == 0 { 100u16 } else { 4095u16 }]));
        let (out, applied) = debug::to_luma8_with_options(&DynamicImage::ImageLuma16(l16), true);
        assert!(applied);
        assert_eq!(out.get_pixel(0, 0)[0], 0);
        assert_eq!(out.get_pixel(1, 0)[0], 255);

        // LumaA16
        let la16 = ImageBuffer::from_fn(2, 1, |x, _| {
            image::LumaA([if x == 0 { 200u16 } else { 1200u16 }, 65535])
        });
        let (out, applied) = debug::to_luma8_with_options(&DynamicImage::ImageLumaA16(la16), true);
        assert!(applied);
        assert_eq!(out.get_pixel(0, 0)[0], 0);
        assert_eq!(out.get_pixel(1, 0)[0], 255);

        // Rgb16
        let rgb16 = ImageBuffer::from_fn(2, 1, |x, _| {
            let v = if x == 0 { 500u16 } else { 2500u16 };
            Rgb([v, v, v])
        });
        let (out, applied) = debug::to_luma8_with_options(&DynamicImage::ImageRgb16(rgb16), true);
        assert!(applied);
        assert_eq!(out.get_pixel(0, 0)[0], 0);
        assert_eq!(out.get_pixel(1, 0)[0], 255);

        // Rgba16
        let rgba16 = ImageBuffer::from_fn(2, 1, |x, _| {
            let v = if x == 0 { 0u16 } else { 4000u16 };
            Rgba([v, v, v, 12345])
        });
        let (out, applied) = debug::to_luma8_with_options(&DynamicImage::ImageRgba16(rgba16), true);
        assert!(applied);
        assert_eq!(out.get_pixel(0, 0)[0], 0);
        assert_eq!(out.get_pixel(1, 0)[0], 255);

        // Disabled flag preserves standard to_luma8()
        let l16_raw =
            ImageBuffer::from_fn(2, 1, |x, _| Luma([if x == 0 { 100u16 } else { 4095u16 }]));
        let dyn_raw = DynamicImage::ImageLuma16(l16_raw);
        let expected_raw = dyn_raw.to_luma8();
        let (out_raw, applied_raw) = debug::to_luma8_with_options(&dyn_raw, false);
        assert!(!applied_raw);
        assert_eq!(out_raw, expected_raw);
    }

    #[test]
    fn completions_cover_all_shells_and_key_tokens() {
        for shell in [
            CompletionShell::Bash,
            CompletionShell::Zsh,
            CompletionShell::Fish,
            CompletionShell::Powershell,
        ] {
            let script = generate_completion_script(shell);
            for token in [
                "detect",
                "generate",
                "init-config",
                "completions",
                "metashape",
                "meshroom",
                "colmap",
                "--from-file",
                "--normalize-16bit",
                "--debug-dir",
                "--quiet",
                "--paper",
                "--preset",
                "pdf",
            ] {
                let needle = if shell == CompletionShell::Fish {
                    token.trim_start_matches('-')
                } else {
                    token
                };
                assert!(
                    script.contains(needle),
                    "shell {shell:?} completion missing token `{needle}`"
                );
            }
            // `clap_complete`'s PowerShell generator omits enum value completions,
            // and both Fish and PowerShell omit positional enum values.
            if shell != CompletionShell::Powershell {
                assert!(
                    script.contains("low-contrast"),
                    "shell {shell:?} completion missing enum value `low-contrast`"
                );
            }
            if matches!(shell, CompletionShell::Bash | CompletionShell::Zsh) {
                assert!(
                    script.contains("powershell"),
                    "shell {shell:?} completion missing positional value `powershell`"
                );
            }
        }
    }

    #[test]
    fn clap_command_debug_assert() {
        Args::command().debug_assert();
    }
}
