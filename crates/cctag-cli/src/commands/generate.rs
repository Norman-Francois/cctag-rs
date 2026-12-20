use std::fs;
use std::io;
use std::path::PathBuf;

use cctag_core::{
    render_marker_gray_with_cross, render_marker_sheet_pdf, render_marker_svg_with_cross,
    MarkerBank, PaperSize, PdfSheetOptions,
};
use clap::{Parser, ValueEnum};

#[derive(Copy, Clone, Debug, ValueEnum)]
pub(crate) enum MarkerFormat {
    Svg,
    Png,
    Pdf,
}

#[derive(Copy, Clone, Debug, ValueEnum)]
pub(crate) enum PaperArg {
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
pub(crate) struct GenerateArgs {
    /// Number of crowns (3 -> IDs 0..=31, 4 -> IDs 0..=127).
    #[arg(short = 'n', long, default_value_t = 3)]
    pub(crate) n_crowns: usize,

    /// 0-based marker ID(s) to generate: e.g. "0", "0,5,12", "0..=31", "0..8", or "all".
    #[arg(long, default_value = "all")]
    pub(crate) ids: String,

    /// Destination directory (created if it does not exist).
    #[arg(short, long, default_value = ".")]
    pub(crate) out: PathBuf,

    /// Output format (`svg` vector in mm, `png` 8x8 oversampled raster, or `pdf` marker sheet).
    #[arg(long, value_enum, default_value_t = MarkerFormat::Svg)]
    pub(crate) format: MarkerFormat,

    /// Paper format for PDF marker sheets (`a4`, `letter`, or `a3`).
    #[arg(long, value_enum, default_value_t = PaperArg::A4)]
    pub(crate) paper: PaperArg,

    /// Outer marker radius in millimeters (default: 50 for SVG, 35 for PDF).
    #[arg(long)]
    pub(crate) radius_mm: Option<f32>,

    /// White margin around each marker in millimeters (default: 15 for SVG, 12 for PDF).
    #[arg(long)]
    pub(crate) margin_mm: Option<f32>,

    /// Square image size in pixels (PNG).
    #[arg(long, default_value_t = 512)]
    pub(crate) size_px: u32,

    /// White margin ratio on each side (PNG, 0.0..0.45).
    #[arg(long, default_value_t = 0.15)]
    pub(crate) margin_ratio: f32,

    /// Hide the `#id` text label in SVG/PDF margins.
    #[arg(long)]
    pub(crate) no_label: bool,

    /// Add a centered gray cross inside the white inner disk (equivalent to `--addCross`).
    #[arg(long)]
    pub(crate) add_cross: bool,
}

pub(crate) fn parse_ids_spec(spec: &str, max_id_exclusive: usize) -> Result<Vec<usize>, String> {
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

pub(crate) fn run_generate(gen: &GenerateArgs) -> Result<(), Box<dyn std::error::Error>> {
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
