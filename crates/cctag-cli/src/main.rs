//! CLI de détection CCTag.
//!
//! Rôle minimal : lire une image, appeler le core, écrire le résultat.

use std::path::PathBuf;

use cctag_core::{detect, detect_with_bank, MarkerBank, Params};
use clap::Parser;

#[derive(Debug, Parser)]
#[command(name = "cctag", about = "Détection de marqueurs CCTag")]
struct Args {
    /// Image d'entrée (PNG/JPEG).
    #[arg(short, long)]
    input: PathBuf,

    /// Nombre de couronnes des marqueurs (3 ou 4).
    #[arg(short = 'n', long, default_value_t = 3)]
    n_crowns: usize,

    /// Fichier de banque de signatures (une ligne par marqueur).
    #[arg(long)]
    bank: Option<PathBuf>,

    /// écrit les résultats au format JSON sur la sortie standard.
    #[arg(long)]
    json: bool,

    /// Sauvegarde une image d'overlay avec les ellipses détectées.
    #[arg(long)]
    overlay: Option<PathBuf>,

    /// Affiche aussi les candidats non identifiés (ADR-0024).
    #[arg(long)]
    all: bool,
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let mut params = Params::default();
    params.n_crowns = args.n_crowns;
    params.validate()?;

    let image = image::open(&args.input)?.to_luma8();
    let markers = match &args.bank {
        Some(path) => {
            let file = std::fs::File::open(path)?;
            let bank = MarkerBank::from_reader(file)?;
            detect_with_bank(&image, &params, &bank)?
        }
        None => detect(&image, &params)?,
    };

    let markers: Vec<_> = if args.all {
        markers
    } else {
        markers
            .into_iter()
            .filter(|marker| marker.status == cctag_core::DetectionStatus::Reliable)
            .collect()
    };

    if let Some(path) = &args.overlay {
        let mut rgb = image::DynamicImage::ImageLuma8(image.clone()).to_rgb8();
        for marker in &markers {
            for ellipse in &marker.ellipses {
                draw_ellipse(&mut rgb, ellipse);
            }
        }
        rgb.save(path)?;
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
