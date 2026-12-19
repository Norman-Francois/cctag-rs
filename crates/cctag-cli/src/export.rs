//! Output formatters for `cctag` (text, JSON, CSV, Metashape, Meshroom, COLMAP).

use std::io::Write;

use cctag_core::{DetectedMarker, DetectionStatus};
use clap::ValueEnum;
use serde::Serialize;

/// Supported detection output formats.
#[derive(Copy, Clone, Debug, ValueEnum, PartialEq, Eq)]
pub enum OutputFormat {
    Text,
    Json,
    Csv,
    Metashape,
    Meshroom,
    Colmap,
}

/// Per-image result envelope used in batch mode.
#[derive(Serialize)]
pub struct BatchFileResult {
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub markers: Option<Vec<DetectedMarker>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elapsed_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Serialize)]
struct MeshroomEllipse {
    a: f32,
    b: f32,
    angle_rad: f32,
}

#[derive(Serialize)]
struct MeshroomObservation {
    marker_id: Option<usize>,
    status: &'static str,
    x: f32,
    y: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    outer_ellipse: Option<MeshroomEllipse>,
    quality: f32,
}

#[derive(Serialize)]
struct MeshroomImageEntry {
    image: String,
    observations: Vec<MeshroomObservation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Serialize)]
struct MeshroomExport {
    format: &'static str,
    images: Vec<MeshroomImageEntry>,
}

/// Resolve the effective output format from `--format`, `--json`, and `--csv`.
pub fn resolve_output_format(
    format: Option<OutputFormat>,
    json: bool,
    csv: bool,
) -> Result<OutputFormat, String> {
    if json && csv {
        return Err("--json and --csv are mutually exclusive".to_string());
    }
    if let Some(fmt) = format {
        if json && fmt != OutputFormat::Json {
            return Err(format!(
                "--json conflicts with --format {}",
                format_cli_name(fmt)
            ));
        }
        if csv && fmt != OutputFormat::Csv {
            return Err(format!(
                "--csv conflicts with --format {}",
                format_cli_name(fmt)
            ));
        }
        return Ok(fmt);
    }
    if json {
        Ok(OutputFormat::Json)
    } else if csv {
        Ok(OutputFormat::Csv)
    } else {
        Ok(OutputFormat::Text)
    }
}

fn format_cli_name(fmt: OutputFormat) -> &'static str {
    match fmt {
        OutputFormat::Text => "text",
        OutputFormat::Json => "json",
        OutputFormat::Csv => "csv",
        OutputFormat::Metashape => "metashape",
        OutputFormat::Meshroom => "meshroom",
        OutputFormat::Colmap => "colmap",
    }
}

pub fn status_name(status: DetectionStatus) -> &'static str {
    match status {
        DetectionStatus::Reliable => "Reliable",
        DetectionStatus::Unidentified => "Unidentified",
        DetectionStatus::NoSelectedCuts => "NoSelectedCuts",
        DetectionStatus::Rejected => "Rejected",
        _ => "Unknown",
    }
}

const CSV_HEADER: &[&str] = &[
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
];

const METASHAPE_HEADER: &[&str] = &["image", "marker_id", "x_px", "y_px", "status", "quality"];

fn new_csv_writer<W: Write>(out: W) -> csv::Writer<W> {
    csv::WriterBuilder::new()
        .has_headers(false)
        .from_writer(out)
}

fn write_csv_rows<W: Write>(
    wtr: &mut csv::Writer<W>,
    image_label: &str,
    markers: &[DetectedMarker],
) -> csv::Result<()> {
    for m in markers {
        let id_str = m.id.map_or_else(String::new, |v| v.to_string());
        let (a, b, angle) = m
            .outer_ellipse()
            .map(|e| (e.a, e.b, e.angle))
            .unwrap_or((0.0, 0.0, 0.0));
        wtr.write_record([
            image_label,
            id_str.as_str(),
            status_name(m.status),
            &format!("{:.6}", m.center.x),
            &format!("{:.6}", m.center.y),
            &format!("{a:.6}"),
            &format!("{b:.6}"),
            &format!("{angle:.6}"),
            &format!("{:.6}", m.quality),
            &m.pyramid_level.to_string(),
        ])?;
    }
    Ok(())
}

fn write_metashape_rows<W: Write>(
    wtr: &mut csv::Writer<W>,
    image_label: &str,
    markers: &[DetectedMarker],
) -> csv::Result<()> {
    for m in markers {
        let id_str = m.id.map_or_else(String::new, |v| v.to_string());
        wtr.write_record([
            image_label,
            id_str.as_str(),
            &format!("{:.6}", m.center.x),
            &format!("{:.6}", m.center.y),
            status_name(m.status),
            &format!("{:.6}", m.quality),
        ])?;
    }
    Ok(())
}

fn write_colmap_header(out: &mut impl Write) -> std::io::Result<()> {
    writeln!(out, "# cctag COLMAP 2D observations export")?;
    writeln!(
        out,
        "# Coordinates: pixel coordinates (x y) with origin at top-left of the image"
    )?;
    writeln!(out, "# Marker IDs: 0-based CCTag ID (-1 when unidentified)")?;
    writeln!(
        out,
        "# Sections: '# <image_path>' followed by '<x_px> <y_px> <marker_id>' lines"
    )
}

fn write_colmap_section(
    out: &mut impl Write,
    image_label: &str,
    markers: &[DetectedMarker],
) -> std::io::Result<()> {
    writeln!(out, "# {image_label}")?;
    for m in markers {
        let id_val = m.id.map_or(-1_isize, |v| v as isize);
        writeln!(out, "{:.6} {:.6} {id_val}", m.center.x, m.center.y)?;
    }
    Ok(())
}

fn to_meshroom_entry(
    image: String,
    markers: Option<&[DetectedMarker]>,
    error: Option<&str>,
) -> MeshroomImageEntry {
    let observations = markers
        .unwrap_or(&[])
        .iter()
        .map(|m| MeshroomObservation {
            marker_id: m.id,
            status: status_name(m.status),
            x: m.center.x,
            y: m.center.y,
            outer_ellipse: m.outer_ellipse().map(|e| MeshroomEllipse {
                a: e.a,
                b: e.b,
                angle_rad: e.angle,
            }),
            quality: m.quality,
        })
        .collect();
    MeshroomImageEntry {
        image,
        observations,
        error: error.map(ToOwned::to_owned),
    }
}

/// Write detection results for single-image mode.
pub fn write_single_output(
    out: &mut impl Write,
    format: OutputFormat,
    image_label: &str,
    markers: &[DetectedMarker],
) -> Result<(), Box<dyn std::error::Error>> {
    match format {
        OutputFormat::Text => {
            for marker in markers {
                writeln!(
                    out,
                    "id={:?} status={:?} center=({:.2}, {:.2}) quality={:.3}",
                    marker.id, marker.status, marker.center.x, marker.center.y, marker.quality
                )?;
            }
        }
        OutputFormat::Json => {
            writeln!(out, "{}", serde_json::to_string_pretty(markers)?)?;
        }
        OutputFormat::Csv => {
            let mut wtr = new_csv_writer(out);
            wtr.write_record(CSV_HEADER)?;
            write_csv_rows(&mut wtr, image_label, markers)?;
            wtr.flush()?;
        }
        OutputFormat::Metashape => {
            let mut wtr = new_csv_writer(out);
            wtr.write_record(METASHAPE_HEADER)?;
            write_metashape_rows(&mut wtr, image_label, markers)?;
            wtr.flush()?;
        }
        OutputFormat::Meshroom => {
            let export = MeshroomExport {
                format: "meshroom",
                images: vec![to_meshroom_entry(
                    image_label.to_string(),
                    Some(markers),
                    None,
                )],
            };
            writeln!(out, "{}", serde_json::to_string_pretty(&export)?)?;
        }
        OutputFormat::Colmap => {
            write_colmap_header(out)?;
            write_colmap_section(out, image_label, markers)?;
        }
    }
    Ok(())
}

/// Write detection results for batch mode.
pub fn write_batch_output(
    out: &mut impl Write,
    format: OutputFormat,
    results: &[BatchFileResult],
    quiet: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    match format {
        OutputFormat::Text => {
            for item in results {
                if let Some(err) = &item.error {
                    writeln!(out, "{}: ERROR {err}", item.path)?;
                } else if let Some(ms) = &item.markers {
                    let ms_str = item
                        .elapsed_ms
                        .map(|v| format!("{v:.1}ms"))
                        .unwrap_or_default();
                    writeln!(out, "{} ({} markers, {ms_str})", item.path, ms.len())?;
                    for marker in ms {
                        writeln!(
                            out,
                            "  id={:?} status={:?} center=({:.2}, {:.2}) quality={:.3}",
                            marker.id,
                            marker.status,
                            marker.center.x,
                            marker.center.y,
                            marker.quality
                        )?;
                    }
                }
            }
        }
        OutputFormat::Json => {
            writeln!(out, "{}", serde_json::to_string_pretty(results)?)?;
        }
        OutputFormat::Csv => {
            let mut wtr = new_csv_writer(out);
            wtr.write_record(CSV_HEADER)?;
            for item in results {
                if let Some(ms) = &item.markers {
                    write_csv_rows(&mut wtr, &item.path, ms)?;
                } else if let (Some(err), false) = (&item.error, quiet) {
                    eprintln!("{}: ERROR {err}", item.path);
                }
            }
            wtr.flush()?;
        }
        OutputFormat::Metashape => {
            let mut wtr = new_csv_writer(out);
            wtr.write_record(METASHAPE_HEADER)?;
            for item in results {
                if let Some(ms) = &item.markers {
                    write_metashape_rows(&mut wtr, &item.path, ms)?;
                } else if let (Some(err), false) = (&item.error, quiet) {
                    eprintln!("{}: ERROR {err}", item.path);
                }
            }
            wtr.flush()?;
        }
        OutputFormat::Meshroom => {
            let export = MeshroomExport {
                format: "meshroom",
                images: results
                    .iter()
                    .map(|item| {
                        to_meshroom_entry(
                            item.path.clone(),
                            item.markers.as_deref(),
                            item.error.as_deref(),
                        )
                    })
                    .collect(),
            };
            writeln!(out, "{}", serde_json::to_string_pretty(&export)?)?;
        }
        OutputFormat::Colmap => {
            write_colmap_header(out)?;
            for item in results {
                if let Some(ms) = &item.markers {
                    write_colmap_section(out, &item.path, ms)?;
                } else if let Some(err) = &item.error {
                    writeln!(out, "# {} (ERROR: {err})", item.path)?;
                    if !quiet {
                        eprintln!("{}: ERROR {err}", item.path);
                    }
                }
            }
        }
    }
    Ok(())
}
