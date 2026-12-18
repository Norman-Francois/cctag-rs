//! Générateur de mires CCTag imprimables et synthétiques (PNG / SVG).
//!
//! Génère des marqueurs strictement conformes aux tables officielles (`r_i = r_outer / ratio`) :
//! couronne la plus externe noire, alternance noir/blanc vers le disque central blanc.

use std::fmt::Write as _;

use image::{GrayImage, Luma};

use crate::bank::MarkerBank;
use crate::error::{CctagError, Result};

fn marker_radii(id: usize, n_crowns: usize, outer_radius: f32) -> Result<Vec<f32>> {
    let bank = MarkerBank::new(n_crowns)?;
    let ratios = bank.signature(id).ok_or_else(|| {
        CctagError::Bank(format!(
            "identifiant {id} hors limites pour {n_crowns} couronnes (max {})",
            bank.len().saturating_sub(1)
        ))
    })?;
    let mut radii = Vec::with_capacity(ratios.len() + 1);
    radii.push(outer_radius);
    for &ratio in ratios.iter().rev() {
        radii.push(outer_radius / ratio);
    }
    Ok(radii)
}

/// Génère une image en niveaux de gris (`size_px × size_px`) contenant le marqueur `id`
/// centré, sur-échantillonné `8×8` en convention pixel OpenCV.
///
/// - `margin_ratio` : fraction de `size_px` laissée en marge blanche de chaque côté (`0.0..0.45`).
///   Une marge recommandée est `0.12..0.20` (zone blanche de garde pour Canny et S7).
pub fn render_marker_gray(
    id: usize,
    n_crowns: usize,
    size_px: u32,
    margin_ratio: f32,
) -> Result<GrayImage> {
    render_marker_gray_with_cross(id, n_crowns, size_px, margin_ratio, false)
}

/// Variante de [`render_marker_gray`] permettant d'ajouter une petite croix grise
/// au centre du disque blanc (`add_cross = true`, équivalent à `--addCross` de CCTag).
pub fn render_marker_gray_with_cross(
    id: usize,
    n_crowns: usize,
    size_px: u32,
    margin_ratio: f32,
    add_cross: bool,
) -> Result<GrayImage> {
    if size_px < 16 {
        return Err(CctagError::Config("size_px doit être >= 16 pixels".into()));
    }
    if !margin_ratio.is_finite() || !(0.0..0.45).contains(&margin_ratio) {
        return Err(CctagError::Config(
            "margin_ratio doit être dans [0.0, 0.45)".into(),
        ));
    }

    let outer_radius = (size_px as f32 * 0.5) * (1.0 - 2.0 * margin_ratio);
    let radii = marker_radii(id, n_crowns, outer_radius)?;
    let inner_radius = *radii.last().unwrap_or(&outer_radius);
    let cross_arm = inner_radius * 0.35;
    let cross_half_stroke = (inner_radius * 0.045).max(0.5);
    let center = size_px as f32 * 0.5;
    let ss = 8usize;

    let mut image = GrayImage::from_pixel(size_px, size_px, Luma([255]));
    for y in 0..size_px {
        for x in 0..size_px {
            let mut acc = 0.0f32;
            for sy in 0..ss {
                let oy = (sy as f32 + 0.5) / ss as f32 - 0.5;
                for sx in 0..ss {
                    let ox = (sx as f32 + 0.5) / ss as f32 - 0.5;
                    let dx = (x as f32 + ox - center).abs();
                    let dy = (y as f32 + oy - center).abs();
                    let d = dx.hypot(dy);
                    let mut color = 255.0f32;
                    for (idx, &r) in radii.iter().enumerate() {
                        if d <= r {
                            color = if idx % 2 == 0 { 0.0 } else { 255.0 };
                        }
                    }
                    if add_cross
                        && ((dx <= cross_arm && dy <= cross_half_stroke)
                            || (dy <= cross_arm && dx <= cross_half_stroke))
                    {
                        color = 192.0;
                    }
                    acc += color;
                }
            }
            let val = (acc / (ss * ss) as f32).round().clamp(0.0, 255.0) as u8;
            image.put_pixel(x, y, Luma([val]));
        }
    }
    Ok(image)
}

/// Génère un document SVG vectoriel autonome dimensionné en millimètres, prêt à imprimer.
///
/// - `outer_radius_mm` : rayon de la couronne externe noire (`> 0`).
/// - `margin_mm` : marge blanche autour du marqueur (`>= 0`, recommandé `>= 0.25 * outer_radius_mm`).
/// - `show_id_label` : si `true` et `margin_mm >= 3.0`, inscrit discrètement `#id` en coin inférieur.
pub fn render_marker_svg(
    id: usize,
    n_crowns: usize,
    outer_radius_mm: f32,
    margin_mm: f32,
    show_id_label: bool,
) -> Result<String> {
    render_marker_svg_with_cross(
        id,
        n_crowns,
        outer_radius_mm,
        margin_mm,
        show_id_label,
        false,
    )
}

/// Variante de [`render_marker_svg`] permettant d'ajouter une petite croix grise centrée
/// (`add_cross = true`, équivalent à `--addCross` dans `alicevision/CCTag`).
pub fn render_marker_svg_with_cross(
    id: usize,
    n_crowns: usize,
    outer_radius_mm: f32,
    margin_mm: f32,
    show_id_label: bool,
    add_cross: bool,
) -> Result<String> {
    if !outer_radius_mm.is_finite() || outer_radius_mm <= 0.0 {
        return Err(CctagError::Config(
            "outer_radius_mm doit être strictement positif".into(),
        ));
    }
    if !margin_mm.is_finite() || margin_mm < 0.0 {
        return Err(CctagError::Config(
            "margin_mm doit être positif ou nul".into(),
        ));
    }

    let radii = marker_radii(id, n_crowns, outer_radius_mm)?;
    let inner_radius = *radii.last().unwrap_or(&outer_radius_mm);
    let size_mm = 2.0 * (outer_radius_mm + margin_mm);
    let c = size_mm * 0.5;

    let mut svg = String::with_capacity(1024);
    writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size_mm:.3}mm\" height=\"{size_mm:.3}mm\" viewBox=\"0 0 {size_mm:.4} {size_mm:.4}\">"
    )
    .expect("format String");
    writeln!(
        svg,
        "  <rect width=\"{size_mm:.4}\" height=\"{size_mm:.4}\" fill=\"#ffffff\"/>"
    )
    .expect("format String");
    for (idx, &r) in radii.iter().enumerate() {
        let fill = if idx % 2 == 0 { "#000000" } else { "#ffffff" };
        writeln!(
            svg,
            "  <circle cx=\"{c:.4}\" cy=\"{c:.4}\" r=\"{r:.4}\" fill=\"{fill}\"/>"
        )
        .unwrap();
    }
    if add_cross {
        let arm = inner_radius * 0.35;
        let stroke_w = (inner_radius * 0.04).clamp(0.15, 0.6);
        writeln!(
            svg,
            "  <line x1=\"{:.4}\" y1=\"{c:.4}\" x2=\"{:.4}\" y2=\"{c:.4}\" stroke=\"#b8b8b8\" stroke-width=\"{stroke_w:.3}\"/>",
            c - arm,
            c + arm
        )
        .unwrap();
        writeln!(
            svg,
            "  <line x1=\"{c:.4}\" y1=\"{:.4}\" x2=\"{c:.4}\" y2=\"{:.4}\" stroke=\"#b8b8b8\" stroke-width=\"{stroke_w:.3}\"/>",
            c - arm,
            c + arm
        )
        .unwrap();
    }
    if show_id_label && margin_mm >= 3.0 {
        let font_mm = (margin_mm * 0.45).clamp(1.8, 5.0);
        let tx = margin_mm * 0.35;
        let ty = size_mm - margin_mm * 0.30;
        writeln!(
            svg,
            "  <text x=\"{tx:.3}\" y=\"{ty:.3}\" font-family=\"monospace\" font-size=\"{font_mm:.2}\" fill=\"#666666\">CCTag{n_crowns} #{id}</text>"
        )
        .unwrap();
    }
    writeln!(svg, "</svg>").unwrap();
    Ok(svg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{detect, Params};

    #[test]
    fn rendered_gray_marker_is_detected_with_exact_id() {
        let img = render_marker_gray(17, 3, 256, 0.15).unwrap();
        let reliable: Vec<_> = detect(&img, &Params::three_crowns())
            .unwrap()
            .into_iter()
            .filter(|m| m.is_reliable())
            .collect();
        assert_eq!(reliable.len(), 1);
        assert_eq!(reliable[0].id, Some(17));
        let err = (reliable[0].center.x - 128.0).hypot(reliable[0].center.y - 128.0);
        assert!(err < 0.25, "err={err}");
    }

    #[test]
    fn rendered_svg_contains_all_circles() {
        let svg = render_marker_svg(5, 3, 50.0, 15.0, true).unwrap();
        assert!(svg.contains("<svg "));
        assert_eq!(svg.matches("<circle ").count(), 6);
        assert!(svg.contains("CCTag3 #5"));
        assert!(render_marker_svg(32, 3, 50.0, 15.0, false).is_err());
    }

    #[test]
    fn center_cross_preserves_detection_and_renders_gray_cross() {
        let img_no_cross = render_marker_gray_with_cross(5, 3, 256, 0.15, false).unwrap();
        let img_cross = render_marker_gray_with_cross(5, 3, 256, 0.15, true).unwrap();

        let center_px = img_cross.get_pixel(128, 128).0[0];
        assert!(
            (150..=230).contains(&center_px),
            "pixel central attendu gris clair, reçu {center_px}"
        );
        assert_eq!(img_no_cross.get_pixel(128, 128).0[0], 255);

        let m_ref: Vec<_> = detect(&img_no_cross, &Params::three_crowns())
            .unwrap()
            .into_iter()
            .filter(|m| m.is_reliable())
            .collect();
        let m_cross: Vec<_> = detect(&img_cross, &Params::three_crowns())
            .unwrap()
            .into_iter()
            .filter(|m| m.is_reliable())
            .collect();
        assert_eq!(m_cross.len(), 1);
        assert_eq!(m_cross[0].id, Some(5));
        let dist_gt = (m_cross[0].center.x - 128.0).hypot(m_cross[0].center.y - 128.0);
        let dist_ref = (m_cross[0].center - m_ref[0].center).norm();
        assert!(dist_gt < 0.25, "dist_gt={dist_gt}");
        assert!(dist_ref < 0.1, "dist_ref={dist_ref}");

        let svg = render_marker_svg_with_cross(5, 3, 50.0, 15.0, true, true).unwrap();
        assert_eq!(svg.matches("<line ").count(), 2);
        assert!(svg.contains("stroke=\"#b8b8b8\""));
    }
}
