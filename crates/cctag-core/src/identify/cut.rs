//! Coupes radiales : échantillonnage, sélection et affinement sous-pixel.
//!
//! Port direct de `collectCuts`, `cutInterpolated`, `selectCutCheapUniform`,
//! `outerEdgeRefinement`, `convImageCut` et `getSortedOuterPoints` du C++.

use image::GrayImage;

use crate::geom::{Ellipse, Point2};
use crate::params::Params;

/// Nombre d'échantillons par coupe rectifiée (`_sampleCutLength`).
pub(crate) const SIGNAL_LENGTH: usize = 100;

/// Coupe image de `start` (centre) vers `stop` (point du contour externe).
#[derive(Clone, Debug)]
pub(crate) struct ImageCut {
    pub start: Point2,
    pub stop: Point2,
    pub begin_sig: f32,
    pub end_sig: f32,
    pub signal: Vec<f32>,
    pub out_of_bounds: bool,
    /// Gradient unitaire reconstruit à partir de l'ellipse (le C++ le porte
    /// directement sur ses `DirectedPoint2d`).
    pub gradient: Option<Point2>,
}

impl ImageCut {
    fn new(start: Point2, stop: Point2, begin_sig: f32, end_sig: f32, samples: usize) -> Self {
        Self {
            start,
            stop,
            begin_sig,
            end_sig,
            signal: vec![0.0; samples],
            out_of_bounds: false,
            gradient: None,
        }
    }
}

/// Interpolation bilinéaire. `min_coord` reproduit la différence entre
/// `cutInterpolated` (bornes >= 1) et `extractSignalUsingHomography` (>= 0).
pub(crate) fn bilinear(image: &GrayImage, x: f32, y: f32, min_coord: f32) -> Option<f32> {
    let width = image.width() as f32;
    let height = image.height() as f32;
    if !(x >= min_coord && y >= min_coord && x < width - 1.0 && y < height - 1.0) {
        return None;
    }
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let at = |xx: u32, yy: u32| image.get_pixel(xx, yy).0[0] as f32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let top = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
    let bottom = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
    Some(top * (1.0 - fy) + bottom * fy)
}

/// `cutInterpolated` : échantillonnage dans le plan image (pas d'homographie).
fn cut_interpolated(cut: &mut ImageCut, image: &GrayImage) {
    let diff_x = cut.stop.x - cut.start.x;
    let diff_y = cut.stop.y - cut.start.y;
    let (x_start, y_start) = if cut.begin_sig != 0.0 {
        (
            cut.start.x + diff_x * cut.begin_sig,
            cut.start.y + diff_y * cut.begin_sig,
        )
    } else {
        (cut.start.x, cut.start.y)
    };
    let (x_stop, y_stop) = if cut.end_sig != 1.0 {
        (
            cut.start.x + diff_x * cut.end_sig,
            cut.start.y + diff_y * cut.end_sig,
        )
    } else {
        (cut.stop.x, cut.stop.y)
    };

    let n = cut.signal.len();
    if n < 2 {
        return;
    }
    let step_x = (x_stop - x_start) / (n - 1) as f32;
    let step_y = (y_stop - y_start) / (n - 1) as f32;
    for (i, sample) in cut.signal.iter_mut().enumerate() {
        let x = x_start + i as f32 * step_x;
        let y = y_start + i as f32 * step_y;
        match bilinear(image, x, y, 1.0) {
            Some(value) => *sample = value,
            None => {
                // Le C++ s'arrête ici et laisse les échantillons restants à zéro.
                cut.out_of_bounds = true;
                break;
            }
        }
    }
}

/// `getSortedOuterPoints` : tri par angle puis sous-échantillonnage uniforme.
pub(crate) fn sorted_outer_points(
    points: &[Point2],
    center: Point2,
    requested: usize,
) -> Vec<Point2> {
    if points.is_empty() || requested == 0 {
        return Vec::new();
    }
    let mut angles: Vec<(f32, usize)> = points
        .iter()
        .enumerate()
        .map(|(i, p)| ((*p - center).angle(), i))
        .collect();
    angles.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));

    let n = requested.min(points.len());
    if n == 1 {
        return vec![points[angles[0].1]];
    }
    let step = (points.len() as f32 / (n - 1) as f32).max(1.0);
    let mut out = Vec::with_capacity(n);
    let mut k = 0usize;
    loop {
        let scaled = k as f32 * step;
        if !scaled.is_finite() {
            break;
        }
        let index = scaled as usize;
        if index >= angles.len() {
            break;
        }
        out.push(points[angles[index].1]);
        k += 1;
    }
    out
}

/// `pointOnEllipse` : projection radiale sur l'ellipse (direction globale).
pub(crate) fn point_on_ellipse(ellipse: &Ellipse, p: Point2) -> Point2 {
    let d = p - ellipse.center;
    if d.norm_squared() <= f32::EPSILON {
        return ellipse.center + Point2::new(ellipse.a, 0.0);
    }
    let theta = d.angle();
    let radius = ellipse.radius_in_direction(theta);
    ellipse.center + Point2::new(theta.cos(), theta.sin()) * radius
}

/// Normale extérieure de la conique en un point du contour. Les points de
/// contour du C++ portent un gradient normalisé ; ici on le reconstruit
/// depuis l'ellipse (les positions seules sont disponibles).
fn ellipse_normal(ellipse: &Ellipse, p: Point2) -> Option<Point2> {
    let conic = ellipse.conic();
    let gx = conic[(0, 0)] * p.x + conic[(0, 1)] * p.y + conic[(0, 2)];
    let gy = conic[(1, 0)] * p.x + conic[(1, 1)] * p.y + conic[(1, 2)];
    let norm = gx.hypot(gy);
    if !norm.is_finite() || norm <= f32::EPSILON {
        None
    } else {
        Some(Point2::new(gx / norm, gy / norm))
    }
}

/// `collectCuts` : signaux initiaux dans le plan image, utilisés pour la variance.
pub(crate) fn collect_cuts(
    image: &GrayImage,
    center: Point2,
    outer: &[Point2],
    begin_sig: f32,
) -> Vec<ImageCut> {
    let mut cuts = Vec::with_capacity(outer.len());
    for &point in outer {
        let mut cut = ImageCut::new(center, point, begin_sig, 1.0, SIGNAL_LENGTH);
        cut_interpolated(&mut cut, image);
        if !cut.out_of_bounds {
            cuts.push(cut);
        }
    }
    cuts
}

/// Variance (moment central d'ordre 2, comme `boost::accumulators::variance`).
fn variance(signal: &[f32]) -> f32 {
    if signal.len() < 2 {
        return 0.0;
    }
    let mean = signal.iter().sum::<f32>() / signal.len() as f32;
    signal.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / signal.len() as f32
}

/// `convImageCut` : convolue avec du bord constant et renvoie
/// (valeur maximale, indice du maximum).
fn conv_image_cut(kernel: &[f32], signal: &[f32]) -> (f32, f32) {
    if signal.is_empty() {
        return (0.0, 0.0);
    }
    let half = (kernel.len() - 1) / 2;
    let last = signal.len() - 1;
    let mut output = Vec::with_capacity(signal.len());
    for i in 0..signal.len() {
        let mut value = 0.0f32;
        for (j, &k) in kernel.iter().enumerate() {
            let index = (i as isize - half as isize + j as isize).clamp(0, last as isize);
            value += signal[index as usize] * k;
        }
        output.push(value);
    }
    let mut best = (0usize, output[0]);
    for (i, &v) in output.iter().enumerate() {
        if v > best.1 {
            best = (i, v);
        }
    }
    (best.1, best.0 as f32)
}

/// `outerEdgeRefinement` : déplace `stop` sur le maximum de dérivée gaussienne
/// le long de la normale locale. `scale` est le facteur d'échelle pleine
/// résolution du marqueur (`3*sqrt(2)*scale`).
fn outer_edge_refinement(
    cut: &mut ImageCut,
    image: &GrayImage,
    scale: f32,
    samples: usize,
) -> bool {
    let grad = match cut.gradient {
        Some(g) => g,
        None => return false,
    };
    if samples < 2 || !scale.is_finite() || scale <= 0.0 {
        return false;
    }

    let cut_length = 3.0 * 2.0_f32.sqrt() * scale;
    let half_width = cut_length / 2.0;
    let start = cut.stop - grad * half_width;
    let stop = cut.stop + grad * half_width;
    let mut normal_cut = ImageCut::new(start, stop, 0.0, 1.0, samples);
    cut_interpolated(&mut normal_cut, image);
    if normal_cut.out_of_bounds {
        return false;
    }

    #[rustfmt::skip]
    const KERNELS: [[f32; 9]; 3] = [
        [-0.0000, -0.0003, -0.1065, -0.7863, 0.0, 0.7863, 0.1065, 0.0003, 0.0000],
        [-0.0044, -0.0540, -0.2376, -0.3450, 0.0, 0.3450, 0.2376, 0.0540, 0.0044],
        [-0.0366, -0.1113, -0.1801, -0.1594, 0.0, 0.1594, 0.1801, 0.1113, 0.0366],
    ];

    // Le C++ insère les trois pics dans une map et prend le dernier élément,
    // donc le pic de plus grande valeur.
    let mut best: Option<(f32, f32)> = None;
    for kernel in &KERNELS {
        let (peak, location) = conv_image_cut(kernel, &normal_cut.signal);
        if best.map(|(value, _)| peak > value).unwrap_or(true) {
            best = Some((peak, location));
        }
    }
    let (_, location) = best.unwrap_or((0.0, 0.0));
    let step = cut_length / (samples - 1) as f32;
    cut.stop = start + grad * (step * location);
    true
}

/// `selectCutCheapUniform` : variance, affinement du bord, filtrage puis
/// sous-échantillonnage uniforme des coupes retenues.
pub(crate) fn select_cuts(
    image: &GrayImage,
    ellipse: &Ellipse,
    mut cuts: Vec<ImageCut>,
    params: &Params,
    scale: f32,
) -> Vec<ImageCut> {
    let select_size = params.num_cuts_in_ident_step.min(cuts.len());
    if select_size == 0 {
        return Vec::new();
    }
    let variances: Vec<f32> = cuts.iter().map(|cut| variance(&cut.signal)).collect();
    let var_max = variances.iter().copied().fold(0.0f32, f32::max);
    if !var_max.is_finite() || var_max <= f32::EPSILON {
        return Vec::new();
    }

    let mut indices = Vec::with_capacity(cuts.len());
    for (i, cut) in cuts.iter_mut().enumerate() {
        cut.stop = point_on_ellipse(ellipse, cut.stop);
        cut.gradient = ellipse_normal(ellipse, cut.stop);
        if outer_edge_refinement(
            cut,
            image,
            scale,
            params.num_samples_outer_edge_points_refinement,
        ) && variances[i] / var_max > 0.5
        {
            indices.push(i);
        }
    }
    if indices.is_empty() {
        return Vec::new();
    }

    let step = (indices.len() as f32 / select_size as f32).max(1.0);
    let mut selected = Vec::with_capacity(select_size);
    let mut k = 0usize;
    loop {
        let scaled = k as f32 * step;
        if !scaled.is_finite() {
            break;
        }
        let index = scaled as usize;
        if index >= indices.len() || selected.len() >= select_size {
            break;
        }
        selected.push(cuts[indices[index]].clone());
        k += 1;
    }
    selected
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorted_points_are_uniform_in_angle() {
        let center = Point2::new(0.0, 0.0);
        let points: Vec<Point2> = (0..10)
            .map(|i| {
                let a = i as f32 * 0.1;
                Point2::new(a.cos(), a.sin())
            })
            .collect();
        // pas = 10 / (5-1) = 2.5 -> indices 0, 2, 5, 7 puis sortie.
        let out = sorted_outer_points(&points, center, 5);
        assert_eq!(out.len(), 4);
        assert_eq!(out[0], points[0]);
        assert_eq!(out[1], points[2]);
        assert_eq!(out[2], points[5]);
        assert_eq!(out[3], points[7]);
    }

    #[test]
    fn point_on_ellipse_is_radial() {
        let e = Ellipse::new(Point2::new(1.0, 2.0), 4.0, 2.0, 0.0).unwrap();
        let p = point_on_ellipse(&e, Point2::new(9.0, 2.0));
        assert!((p.x - 5.0).abs() < 1e-4);
        assert!((p.y - 2.0).abs() < 1e-4);
    }

    #[test]
    fn variance_is_population_variance() {
        assert!((variance(&[1.0, 3.0]) - 1.0).abs() < 1e-6);
    }
}
