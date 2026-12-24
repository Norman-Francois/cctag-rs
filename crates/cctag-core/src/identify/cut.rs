//! Coupes radiales : échantillonnage, sélection et affinement sous-pixel.
//!
//! Port direct de `collectCuts`, `cutInterpolated`, `selectCutCheapUniform`,
//! `outerEdgeRefinement`, `convImageCut` et `getSortedOuterPoints` du C++.

use image::GrayImage;

use crate::geom::{Ellipse, Point2};
use crate::params::Params;

/// Point du contour externe avec son gradient Canny.
#[derive(Copy, Clone, Debug)]
pub struct OuterPoint {
    /// Sub-pixel edge position in level-0 image coordinates.
    pub pos: Point2,
    /// Canny gradient vector `(dx, dy)` at this contour point.
    pub grad: Point2,
}

/// Coupe image de `start` (centre) vers `stop` (point du contour externe).
#[derive(Clone, Debug)]
pub(crate) struct ImageCut {
    pub start: Point2,
    pub stop: Point2,
    pub begin_sig: f32,
    pub end_sig: f32,
    pub signal: Vec<f32>,
    pub out_of_bounds: bool,
    /// Gradient Canny `(dX, dY)` du point de contour.
    pub gradient: Option<Point2>,
}

impl ImageCut {
    fn new(
        start: Point2,
        stop: Point2,
        gradient: Option<Point2>,
        begin_sig: f32,
        end_sig: f32,
        samples: usize,
    ) -> Self {
        Self {
            start,
            stop,
            begin_sig,
            end_sig,
            signal: vec![0.0; samples],
            out_of_bounds: false,
            gradient,
        }
    }
}

/// Interpolation bilinéaire (`Identification.hpp:195-220`, division par 2 incluse).
pub(crate) fn bilinear(image: &GrayImage, x: f32, y: f32, min_coord: f32) -> Option<f32> {
    let width = image.width() as f32;
    let height = image.height() as f32;
    if !(x >= min_coord && y >= min_coord && x < width - 1.0 && y < height - 1.0) {
        return None;
    }
    let x0 = x as u32;
    let y0 = y as u32;
    let at = |xx: u32, yy: u32| image.get_pixel(xx, yy).0[0] as f32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let top = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
    let bottom = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
    Some((top * (1.0 - fy) + bottom * fy) / 2.0)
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
    points: &[OuterPoint],
    center: Point2,
    requested: usize,
) -> Vec<OuterPoint> {
    if points.is_empty() || requested == 0 {
        return Vec::new();
    }
    let mut angles: Vec<(f32, usize)> = points
        .iter()
        .enumerate()
        .map(|(i, p)| ((p.pos - center).angle(), i))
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

/// `pointOnEllipse` : projection sur l'ellipse (`EllipseFromPoints.cpp:29-49`).
pub(crate) fn point_on_ellipse(ellipse: &Ellipse, p: Point2) -> Point2 {
    let x = p.x - ellipse.center.x;
    let y = p.y - ellipse.center.y;
    let ca = ellipse.angle.cos();
    let sa = ellipse.angle.sin();
    let tx = x * ca + y * sa;
    let ty = -x * sa + y * ca;
    let cs = ((tx * tx) / (ellipse.a * ellipse.a) + (ty * ty) / (ellipse.b * ellipse.b)).sqrt();
    if !cs.is_finite() || cs <= f32::EPSILON {
        return ellipse.center + Point2::new(ellipse.a * ca, ellipse.a * sa);
    }
    let ux = tx / cs;
    let uy = ty / cs;
    Point2::new(
        ux * ca - uy * sa + ellipse.center.x,
        ux * sa + uy * ca + ellipse.center.y,
    )
}

/// `collectCuts` : signaux initiaux dans le plan image, utilisés pour la variance.
pub(crate) fn collect_cuts(
    image: &GrayImage,
    center: Point2,
    outer: &[OuterPoint],
    begin_sig: f32,
    sample_cut_length: usize,
) -> Vec<ImageCut> {
    let mut cuts = Vec::with_capacity(outer.len());
    for &point in outer {
        let mut cut = ImageCut::new(
            center,
            point.pos,
            Some(point.grad),
            begin_sig,
            1.0,
            sample_cut_length,
        );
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
    let raw_grad = match cut.gradient {
        Some(g) => g,
        None => return false,
    };
    let g_norm = raw_grad.norm();
    if samples < 2
        || !scale.is_finite()
        || scale <= 0.0
        || !g_norm.is_finite()
        || g_norm <= f32::EPSILON
    {
        return false;
    }
    let grad = Point2::new(raw_grad.x / g_norm, raw_grad.y / g_norm);

    let cut_length = 3.0 * 2.0_f32.sqrt() * scale;
    let half_width = cut_length / 2.0;
    let start = cut.stop - grad * half_width;
    let stop = cut.stop + grad * half_width;
    let mut normal_cut = ImageCut::new(start, stop, cut.gradient, 0.0, 1.0, samples);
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
        let points: Vec<OuterPoint> = (0..10)
            .map(|i| {
                let a = i as f32 * 0.1;
                OuterPoint {
                    pos: Point2::new(a.cos(), a.sin()),
                    grad: Point2::new(a.cos(), a.sin()),
                }
            })
            .collect();
        // pas = 10 / (5-1) = 2.5 -> indices 0, 2, 5, 7 puis sortie.
        let out = sorted_outer_points(&points, center, 5);
        assert_eq!(out.len(), 4);
        assert_eq!(out[0].pos, points[0].pos);
        assert_eq!(out[1].pos, points[2].pos);
        assert_eq!(out[2].pos, points[5].pos);
        assert_eq!(out[3].pos, points[7].pos);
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

    #[test]
    fn collect_cuts_honors_sample_cut_length() {
        let image = GrayImage::from_pixel(64, 64, image::Luma([100]));
        let outer = [OuterPoint {
            pos: Point2::new(48.0, 32.0),
            grad: Point2::new(1.0, 0.0),
        }];
        let cuts = collect_cuts(&image, Point2::new(32.0, 32.0), &outer, 0.25, 42);
        assert_eq!(cuts.len(), 1);
        assert_eq!(cuts[0].signal.len(), 42);
    }
}
