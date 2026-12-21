//! Optimisation conjointe du centre imagé et de l'homographie.
//!
//! Port de `computeHomographyFromEllipseAndImagedCenter`, `conditionerFromEllipse`,
//! `getNearbyPoints`, `extractSignalUsingHomography`, `costFunctionGlob`,
//! `imageCenterOptimizationGlob` et `refineConicFamilyGlob`.

use image::GrayImage;
use nalgebra::Matrix3;

use crate::geom::{Ellipse, Point2};
use crate::params::Params;

use super::cut::{bilinear, ImageCut};

/// Applique une homographie 3x3 à un point affine.
pub(crate) fn apply_homography(h: &Matrix3<f32>, p: Point2) -> Point2 {
    let x = h[(0, 0)] * p.x + h[(0, 1)] * p.y + h[(0, 2)];
    let y = h[(1, 0)] * p.x + h[(1, 1)] * p.y + h[(1, 2)];
    let w = h[(2, 0)] * p.x + h[(2, 1)] * p.y + h[(2, 2)];
    if !w.is_finite() || w.abs() <= f32::EPSILON {
        Point2::new(f32::NAN, f32::NAN)
    } else {
        Point2::new(x / w, y / w)
    }
}

/// `Ellipse::getCanonicForm` (Ellipse.cpp 161-214), formules exactes.
fn canonic_form(ellipse: &Ellipse) -> (Matrix3<f32>, Matrix3<f32>, Matrix3<f32>) {
    let c = ellipse.conic();
    let q1 = c[(0, 0)];
    let q2 = c[(0, 1)];
    let q3 = c[(0, 2)];
    let q4 = c[(1, 1)];
    let q5 = c[(1, 2)];
    let q6 = c[(2, 2)];

    let (par1, par2, par3) = (q1, 2.0 * q2, q4);
    let (par4, par5) = (2.0 * q3, 2.0 * q5);
    let theta = 0.5 * (par2.atan2(par1 - par3));
    let ct = theta.cos();
    let st = theta.sin();
    let (sin2, cos2, cos_sin) = (st * st, ct * ct, st * ct);

    let au = par4 * ct + par5 * st;
    let av = -par4 * st + par5 * ct;
    let auu = par1 * cos2 + par3 * sin2 + par2 * cos_sin;
    let avv = par1 * sin2 + par3 * cos2 - par2 * cos_sin;
    let tu = if auu.abs() > f32::EPSILON {
        -au / (2.0 * auu)
    } else {
        0.0
    };
    let tv = if avv.abs() > f32::EPSILON {
        -av / (2.0 * avv)
    } else {
        0.0
    };
    let uc = tu * ct - tv * st;
    let vc = tu * st + tv * ct;

    let qt1 = ct * (ct * q1 + q2 * st) + st * (ct * q2 + q4 * st);
    let qt2 = ct * (ct * q2 + q4 * st) - st * (ct * q1 + q2 * st);
    let qt3 = ct * q3 + q5 * st + uc * (ct * q1 + q2 * st) + vc * (ct * q2 + q4 * st);
    let qt4 = ct * (ct * q4 - q2 * st) - st * (ct * q2 - q1 * st);
    let qt5 = ct * q5 - q3 * st + uc * (ct * q2 - q1 * st) + vc * (ct * q4 - q2 * st);
    let qt6 =
        q6 + uc * (q3 + q1 * uc + q2 * vc) + vc * (q5 + q2 * uc + q4 * vc) + q3 * uc + q5 * vc;

    let canonic = Matrix3::new(qt1, qt2, qt3, qt2, qt4, qt5, qt3, qt5, qt6);
    let t_primal = Matrix3::new(
        ct,
        st,
        -ct * uc - st * vc,
        -st,
        ct,
        st * uc - ct * vc,
        0.0,
        0.0,
        ct * ct + st * st,
    );
    let t_inv = Matrix3::new(ct, -st, uc, st, ct, vc, 0.0, 0.0, 1.0);
    (canonic, t_primal, t_inv)
}

/// `computeHomographyFromEllipseAndImagedCenter`.
///
/// La matrice renvoyée transforme les coordonnées du plan du marqueur vers
/// l'image (convention du C++). Son inverse transforme l'image vers le plan.
pub(crate) fn homography_from_ellipse_and_center(
    ellipse: &Ellipse,
    center: Point2,
) -> Option<Matrix3<f32>> {
    let (canonic, t_can, t_inv_can) = canonic_form(ellipse);
    let (xc, yc) = {
        let p = apply_homography(&t_can, center);
        (p.x, p.y)
    };
    if !xc.is_finite() || !yc.is_finite() {
        return None;
    }

    let q11 = canonic[(0, 0)];
    let q22 = canonic[(1, 1)];
    let q33 = canonic[(2, 2)];
    let mut base = Matrix3::new(
        q33,
        q22 * xc * yc,
        -q33 * xc,
        0.0,
        -q11 * xc * xc - q33,
        -q33 * yc,
        -q11 * xc,
        q22 * yc,
        -q33,
    );
    let d0 = (q22 * q33 / q11 * (q11 * xc * xc + q22 * yc * yc + q33)).sqrt();
    let d1 = q33;
    let d2 = (-q22 * (q11 * xc * xc + q33)).sqrt();
    for (column, scale) in [d0, d1, d2].into_iter().enumerate() {
        if !scale.is_finite() || scale.abs() <= f32::EPSILON {
            return None;
        }
        for row in 0..3 {
            base[(row, column)] *= scale;
        }
    }
    let h = t_inv_can * base;
    if h.iter().all(|v| v.is_finite()) {
        Some(h)
    } else {
        None
    }
}

/// `conditionerFromEllipse` : translation + mise à l'échelle isotrope.
fn conditioner(ellipse: &Ellipse) -> Matrix3<f32> {
    let sqrt2 = 2.0_f32.sqrt();
    let mean_ab = (ellipse.a + ellipse.b) / 2.0;
    Matrix3::new(
        sqrt2 / mean_ab,
        0.0,
        -sqrt2 * ellipse.center.x / mean_ab,
        0.0,
        sqrt2 / mean_ab,
        -sqrt2 * ellipse.center.y / mean_ab,
        0.0,
        0.0,
        1.0,
    )
}

/// `getNearbyPoints` : grille `(grid x grid)` dans le repère conditionné,
/// puis retour dans le repère image.
fn nearby_points(
    ellipse: &Ellipse,
    center: Point2,
    neighbour_size: f32,
    grid: usize,
) -> Vec<Point2> {
    if grid < 2 {
        return vec![center];
    }
    let t = conditioner(ellipse);
    let t_inv = t.try_inverse().unwrap_or_else(Matrix3::identity);

    // transformedEllipse : T^-T * C * T^-1 (cf. projectiveTransform du C++).
    let transformed_conic = t_inv.transpose() * ellipse.conic() * t_inv;
    let transformed = Ellipse::from_conic(&transformed_conic).unwrap_or(*ellipse);
    let width = neighbour_size * transformed.a.max(transformed.b);
    if !width.is_finite() || width <= 0.0 {
        return vec![center];
    }
    let half = width / 2.0;
    let step = width / (grid - 1) as f32;
    let cond_center = apply_homography(&t, center);

    let mut points = Vec::with_capacity(grid * grid);
    for i in 0..grid {
        for j in 0..grid {
            let p = Point2::new(
                cond_center.x - half + i as f32 * step,
                cond_center.y - half + j as f32 * step,
            );
            points.push(apply_homography(&t_inv, p));
        }
    }
    points
}

/// `extractSignalUsingHomography` / `getSignals` : signal rectifié d'une coupe.
///
/// `h` est plan → image. Le drapeau `out_of_bounds` est réinitialisé au début de
/// chaque appel pour qu'un mauvais candidat de grille n'empoisonne pas les
/// candidats suivants ni le vote d'Orazio.
fn rectify_signal_with_inv(
    cut: &mut ImageCut,
    h: &Matrix3<f32>,
    h_inv: Option<&Matrix3<f32>>,
    image: &GrayImage,
    sample_cut_length: usize,
) {
    cut.out_of_bounds = false;
    let n = sample_cut_length;
    if n < 2 {
        cut.out_of_bounds = true;
        return;
    }
    let h_inv = match h_inv {
        Some(inv) => inv,
        None => {
            cut.out_of_bounds = true;
            return;
        }
    };
    let stop = apply_homography(h_inv, cut.stop);
    if !stop.x.is_finite() || !stop.y.is_finite() {
        cut.out_of_bounds = true;
        return;
    }

    let (x_start, y_start) = if cut.begin_sig != 0.0 {
        (stop.x * cut.begin_sig, stop.y * cut.begin_sig)
    } else {
        (0.0, 0.0)
    };
    let (x_stop, y_stop) = if cut.end_sig != 1.0 {
        (stop.x * cut.end_sig, stop.y * cut.end_sig)
    } else {
        (stop.x, stop.y)
    };

    if cut.signal.len() != n {
        cut.signal.resize(n, 0.0);
    }
    let step_x = (x_stop - x_start) / (n - 1) as f32;
    let step_y = (y_stop - y_start) / (n - 1) as f32;
    for (i, sample) in cut.signal.iter_mut().enumerate() {
        let p = apply_homography(
            h,
            Point2::new(x_start + i as f32 * step_x, y_start + i as f32 * step_y),
        );
        match bilinear(image, p.x, p.y, 0.0) {
            Some(value) => *sample = value,
            None => cut.out_of_bounds = true,
        }
    }
}

#[cfg(test)]
fn rectify_signal(
    cut: &mut ImageCut,
    h: &Matrix3<f32>,
    image: &GrayImage,
    sample_cut_length: usize,
) {
    let h_inv = h.try_inverse();
    rectify_signal_with_inv(cut, h, h_inv.as_ref(), image, sample_cut_length);
}

fn rectify_all(
    cuts: &mut [ImageCut],
    h: &Matrix3<f32>,
    image: &GrayImage,
    sample_cut_length: usize,
) {
    let h_inv = h.try_inverse();
    for cut in cuts.iter_mut() {
        rectify_signal_with_inv(cut, h, h_inv.as_ref(), image, sample_cut_length);
    }
}

/// `costFunctionGlob` : somme des différences au carré sur toutes les paires
/// de coupes valides, normalisée par le nombre de paires.
fn cost_function(
    h: &Matrix3<f32>,
    cuts: &mut [ImageCut],
    image: &GrayImage,
    sample_cut_length: usize,
) -> Option<f32> {
    rectify_all(cuts, h, image, sample_cut_length);
    let mut total = 0.0f32;
    let mut pairs = 0usize;
    for i in 0..cuts.len() {
        for j in i + 1..cuts.len() {
            if cuts[i].out_of_bounds || cuts[j].out_of_bounds {
                continue;
            }
            for k in 0..sample_cut_length {
                let d = cuts[i].signal[k] - cuts[j].signal[k];
                total += d * d;
            }
            pairs += 1;
        }
    }
    if pairs == 0 || !total.is_finite() {
        None
    } else {
        Some(total / pairs as f32)
    }
}

/// Chemin générique scalaire de `imageCenterOptimizationGlob` (utilisé quand `points.len() != 25`).
fn optimize_one_step_scalar(
    h: &mut Matrix3<f32>,
    cuts: &mut [ImageCut],
    center: &mut Point2,
    points: &[Point2],
    image: &GrayImage,
    ellipse: &Ellipse,
    params: &Params,
) -> Option<f32> {
    let mut best: Option<(Point2, Matrix3<f32>, f32)> = None;
    for &point in points {
        let candidate = match homography_from_ellipse_and_center(ellipse, point) {
            Some(h) => h,
            None => continue,
        };
        if let Some(cost) = cost_function(&candidate, cuts, image, params.sample_cut_length) {
            if best.as_ref().map(|(_, _, c)| cost < *c).unwrap_or(true) {
                best = Some((point, candidate, cost));
            }
        }
    }
    let (point, matrix, cost) = best?;
    *center = point;
    *h = matrix;
    Some(cost)
}

/// Évalue les 25 points d'une grille 5×5 en lock-step pour casser la chaîne de
/// latence flottante tout en restant bit-à-bit identique à [`optimize_one_step_scalar`].
fn optimize_one_step_batched_25(
    h: &mut Matrix3<f32>,
    cuts: &[ImageCut],
    center: &mut Point2,
    points: &[Point2],
    image: &GrayImage,
    ellipse: &Ellipse,
    params: &Params,
) -> Option<f32> {
    debug_assert_eq!(points.len(), 25);
    let n = params.sample_cut_length;
    if n < 2 {
        return None;
    }
    let mut candidates: Vec<(Point2, Matrix3<f32>, Matrix3<f32>)> = Vec::with_capacity(25);
    for &point in points {
        let cand_h = match homography_from_ellipse_and_center(ellipse, point) {
            Some(cand) => cand,
            None => continue,
        };
        let cand_inv = match cand_h.try_inverse() {
            Some(inv) => inv,
            None => continue,
        };
        candidates.push((point, cand_h, cand_inv));
    }
    let m = candidates.len();
    if m == 0 {
        return None;
    }

    let n_cuts = cuts.len();
    // Disposition contiguë selon p ∈ 0..25 pour faciliter l'auto-vectorisation LLVM.
    let mut signals = vec![0.0f32; n_cuts * n * 25];
    let mut valid = vec![false; n_cuts * 25];

    for (p, &(_, cand_h, cand_inv)) in candidates.iter().enumerate() {
        for (c, cut) in cuts.iter().enumerate() {
            let stop = apply_homography(&cand_inv, cut.stop);
            if !stop.x.is_finite() || !stop.y.is_finite() {
                continue;
            }
            let (x_start, y_start) = if cut.begin_sig != 0.0 {
                (stop.x * cut.begin_sig, stop.y * cut.begin_sig)
            } else {
                (0.0, 0.0)
            };
            let (x_stop, y_stop) = if cut.end_sig != 1.0 {
                (stop.x * cut.end_sig, stop.y * cut.end_sig)
            } else {
                (stop.x, stop.y)
            };
            let step_x = (x_stop - x_start) / (n - 1) as f32;
            let step_y = (y_stop - y_start) / (n - 1) as f32;
            let mut oob = false;
            let cut_base = c * n * 25 + p;
            for k in 0..n {
                let pt = apply_homography(
                    &cand_h,
                    Point2::new(x_start + k as f32 * step_x, y_start + k as f32 * step_y),
                );
                match bilinear(image, pt.x, pt.y, 0.0) {
                    Some(value) => signals[cut_base + k * 25] = value,
                    None => oob = true,
                }
            }
            valid[c * 25 + p] = !oob;
        }
    }

    let mut totals = [0.0f32; 25];
    let mut pairs = [0usize; 25];
    for i in 0..n_cuts {
        let valid_i = &valid[i * 25..][..25];
        let sig_i_base = i * n * 25;
        for j in (i + 1)..n_cuts {
            let valid_j = &valid[j * 25..][..25];
            let mut pair_mask = [false; 25];
            let mut any_valid = false;
            for p in 0..25 {
                let ok = p < m && valid_i[p] && valid_j[p];
                pair_mask[p] = ok;
                any_valid |= ok;
                pairs[p] += ok as usize;
            }
            if !any_valid {
                continue;
            }
            let sig_j_base = j * n * 25;
            for k in 0..n {
                let si = &signals[sig_i_base + k * 25..][..25];
                let sj = &signals[sig_j_base + k * 25..][..25];
                for p in 0..25 {
                    let d = si[p] - sj[p];
                    totals[p] += if pair_mask[p] { d * d } else { 0.0 };
                }
            }
        }
    }

    let mut best: Option<(Point2, Matrix3<f32>, f32)> = None;
    for (p, &(point, matrix, _)) in candidates.iter().enumerate() {
        if pairs[p] == 0 || !totals[p].is_finite() {
            continue;
        }
        let cost = totals[p] / pairs[p] as f32;
        if best.as_ref().map(|(_, _, c)| cost < *c).unwrap_or(true) {
            best = Some((point, matrix, cost));
        }
    }
    let (point, matrix, cost) = best?;
    *center = point;
    *h = matrix;
    Some(cost)
}

/// `imageCenterOptimizationGlob`.
fn optimize_one_step(
    h: &mut Matrix3<f32>,
    cuts: &mut [ImageCut],
    center: &mut Point2,
    neighbour_size: f32,
    image: &GrayImage,
    ellipse: &Ellipse,
    params: &Params,
) -> Option<f32> {
    let grid = params.imaged_center_n_grid_sample;
    let points = nearby_points(ellipse, *center, neighbour_size, grid);
    if points.len() == 25 {
        optimize_one_step_batched_25(h, cuts, center, &points, image, ellipse, params)
    } else {
        optimize_one_step_scalar(h, cuts, center, &points, image, ellipse, params)
    }
}

fn median(values: &mut [f32]) -> f32 {
    values.sort_by(|a, b| a.total_cmp(b));
    let n = values.len();
    if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    }
}

/// `refineConicFamilyGlob` : grilles grossières → fines, puis normalisation
/// du résidual par le contraste du barcode médian.
pub(crate) fn refine_conic_family(
    ellipse: &Ellipse,
    cuts: &mut [ImageCut],
    image: &GrayImage,
    params: &Params,
    initial_center: Point2,
) -> Option<(Point2, Matrix3<f32>, f32)> {
    let mut center = initial_center;
    let mut h = homography_from_ellipse_and_center(ellipse, center)?;
    let mut residual = f32::MAX;
    let mut neighbour_size = params.imaged_center_neighbour_size;
    let max_axis = ellipse.a.max(ellipse.b);
    let grid = params.imaged_center_n_grid_sample;
    let divisor = ((grid as isize - 1) / 2).max(1) as f32; // division entière du C++
    let mut iterations = 0usize;

    while neighbour_size * max_axis > 0.02 {
        residual = optimize_one_step(
            &mut h,
            cuts,
            &mut center,
            neighbour_size,
            image,
            ellipse,
            params,
        )?;
        neighbour_size /= divisor;
        iterations += 1;
        if iterations > 64 || !neighbour_size.is_finite() || neighbour_size <= 0.0 {
            break;
        }
    }
    if iterations == 0 {
        residual = cost_function(&h, cuts, image, params.sample_cut_length)?;
    }

    let sample_cut_length = params.sample_cut_length;
    if sample_cut_length < 2 {
        return None;
    }

    // Signaux définitifs au centre optimal (`getSignals` en fin de fonction).
    rectify_all(cuts, &h, image, sample_cut_length);
    let mut barcode = vec![0.0f32; sample_cut_length];
    let mut column = Vec::with_capacity(cuts.len());
    for (i, value) in barcode.iter_mut().enumerate() {
        column.clear();
        for cut in cuts.iter() {
            if !cut.out_of_bounds {
                column.push(cut.signal[i]);
            }
        }
        if column.is_empty() {
            return None;
        }
        *value = median(&mut column);
    }
    let v_min = barcode.iter().copied().fold(f32::INFINITY, f32::min);
    let v_max = barcode.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let magnitude = v_max - v_min;
    if !magnitude.is_finite() || magnitude <= f32::EPSILON {
        return None;
    }
    residual = residual.sqrt() / magnitude;
    if !residual.is_finite() || residual > 2.7 {
        return None;
    }
    Some((center, h, residual))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn homography_maps_unit_circle_to_ellipse() {
        let ellipse = Ellipse::new(Point2::new(3.0, -2.0), 8.0, 4.0, 0.3).unwrap();
        let h = homography_from_ellipse_and_center(&ellipse, ellipse.center).unwrap();
        let plane_point = Point2::new(1.0, 0.0);
        let image_point = apply_homography(&h, plane_point);
        assert!((ellipse.radial_distance(image_point)).abs() < 0.1);
        let back = apply_homography(&h.try_inverse().unwrap(), image_point);
        assert!((back.x - plane_point.x).abs() < 1e-2);
        assert!((back.y - plane_point.y).abs() < 1e-2);
    }

    #[test]
    fn conditioner_centers_and_scales() {
        let ellipse = Ellipse::new(Point2::new(5.0, 5.0), 4.0, 4.0, 0.0).unwrap();
        let points = nearby_points(&ellipse, ellipse.center, 0.2, 5);
        assert_eq!(points.len(), 25);
        let mean_x = points.iter().map(|p| p.x).sum::<f32>() / 25.0;
        let mean_y = points.iter().map(|p| p.y).sum::<f32>() / 25.0;
        assert!((mean_x - 5.0).abs() < 1e-4);
        assert!((mean_y - 5.0).abs() < 1e-4);
    }

    #[test]
    fn rectify_signal_resets_out_of_bounds_for_subsequent_candidates() {
        let image = GrayImage::from_pixel(64, 64, image::Luma([128]));
        let ellipse = Ellipse::circle(Point2::new(32.0, 32.0), 16.0).unwrap();
        let valid_h = homography_from_ellipse_and_center(&ellipse, ellipse.center).unwrap();
        let mut cut = ImageCut {
            start: Point2::new(32.0, 32.0),
            stop: Point2::new(48.0, 32.0),
            begin_sig: 0.25,
            end_sig: 1.0,
            signal: vec![0.0; 100],
            out_of_bounds: false,
            gradient: None,
        };

        // First call with singular homography marks cut out of bounds.
        rectify_signal(&mut cut, &Matrix3::zeros(), &image, 100);
        assert!(cut.out_of_bounds);

        // Second call with a valid homography must clear out_of_bounds.
        rectify_signal(&mut cut, &valid_h, &image, 100);
        assert!(
            !cut.out_of_bounds,
            "rectify_signal must reset out_of_bounds at the start of each call"
        );
        assert!(cut.signal.iter().all(|&v| (v - 64.0).abs() < 1e-4));
    }

    #[test]
    fn refine_conic_family_honors_sample_cut_length() {
        let mut image = GrayImage::from_pixel(128, 128, image::Luma([220]));
        for y in 0..128u32 {
            for x in 0..128u32 {
                let dx = x as f32 - 64.0;
                let dy = y as f32 - 64.0;
                let r = (dx * dx + dy * dy).sqrt();
                if r < 18.0 || (r > 28.0 && r < 38.0) {
                    image.put_pixel(x, y, image::Luma([20]));
                }
            }
        }
        let ellipse = Ellipse::circle(Point2::new(64.0, 64.0), 40.0).unwrap();
        let mut cuts: Vec<ImageCut> = (0..8)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                ImageCut {
                    start: ellipse.center,
                    stop: Point2::new(64.0 + 40.0 * a.cos(), 64.0 + 40.0 * a.sin()),
                    begin_sig: 0.25,
                    end_sig: 1.0,
                    signal: vec![0.0; 64],
                    out_of_bounds: false,
                    gradient: None,
                }
            })
            .collect();
        let params = Params {
            sample_cut_length: 64,
            ..Params::default()
        };

        let res = refine_conic_family(&ellipse, &mut cuts, &image, &params, ellipse.center);
        assert!(res.is_some());
        for cut in &cuts {
            assert_eq!(cut.signal.len(), 64);
        }
    }

    #[test]
    fn refine_conic_family_handles_tiny_neighbour_size_without_rejecting() {
        let mut image = GrayImage::from_pixel(128, 128, image::Luma([220]));
        for y in 0..128u32 {
            for x in 0..128u32 {
                let dx = x as f32 - 64.0;
                let dy = y as f32 - 64.0;
                let r = (dx * dx + dy * dy).sqrt();
                if r < 18.0 || (r > 28.0 && r < 38.0) {
                    image.put_pixel(x, y, image::Luma([20]));
                }
            }
        }
        let ellipse = Ellipse::circle(Point2::new(64.0, 64.0), 40.0).unwrap();
        let mut cuts: Vec<ImageCut> = (0..8)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                ImageCut {
                    start: ellipse.center,
                    stop: Point2::new(64.0 + 40.0 * a.cos(), 64.0 + 40.0 * a.sin()),
                    begin_sig: 0.25,
                    end_sig: 1.0,
                    signal: vec![0.0; 100],
                    out_of_bounds: false,
                    gradient: None,
                }
            })
            .collect();
        let params = Params {
            imaged_center_neighbour_size: 1e-4,
            ..Params::default()
        };
        assert!(params.validate().is_ok());

        let res = refine_conic_family(&ellipse, &mut cuts, &image, &params, ellipse.center);
        let (_, _, residual) = res.expect("tiny neighbour_size must not be rejected");
        assert!(
            residual.is_finite() && residual <= 2.7,
            "residual={residual}"
        );
    }

    #[test]
    fn optimize_one_step_batched_25_is_bit_identical_to_scalar() {
        let mut image = GrayImage::from_pixel(128, 128, image::Luma([220]));
        for y in 0..128u32 {
            for x in 0..128u32 {
                let dx = x as f32 - 58.5;
                let dy = y as f32 - 63.25;
                let r = (dx * dx + dy * dy).sqrt();
                if r < 18.0 || (r > 28.0 && r < 38.0) {
                    image.put_pixel(x, y, image::Luma([25]));
                }
            }
        }
        // Inclut aussi des coupes près du bord pour exercer out_of_bounds.
        let ellipse = Ellipse::new(Point2::new(60.0, 62.0), 42.0, 36.0, 0.35).unwrap();
        let mut cuts_scalar: Vec<ImageCut> = (0..10)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 10.0;
                let stop = if i == 9 {
                    Point2::new(132.0, 62.0) // hors image
                } else {
                    Point2::new(60.0 + 42.0 * a.cos(), 62.0 + 36.0 * a.sin())
                };
                ImageCut {
                    start: ellipse.center,
                    stop,
                    begin_sig: 0.25,
                    end_sig: 1.0,
                    signal: vec![0.0; 100],
                    out_of_bounds: i == 9,
                    gradient: None,
                }
            })
            .collect();
        let cuts_batched = cuts_scalar.clone();

        let params = Params::default();
        assert_eq!(params.imaged_center_n_grid_sample, 5);
        let init_center = Point2::new(59.0, 62.5);
        let init_h = homography_from_ellipse_and_center(&ellipse, init_center).unwrap();
        let points = nearby_points(&ellipse, init_center, 0.15, 5);
        assert_eq!(points.len(), 25);

        let mut h_scalar = init_h;
        let mut c_scalar = init_center;
        let cost_scalar = optimize_one_step_scalar(
            &mut h_scalar,
            &mut cuts_scalar,
            &mut c_scalar,
            &points,
            &image,
            &ellipse,
            &params,
        )
        .expect("scalar must find a best candidate");

        let mut h_batched = init_h;
        let mut c_batched = init_center;
        let cost_batched = optimize_one_step_batched_25(
            &mut h_batched,
            &cuts_batched,
            &mut c_batched,
            &points,
            &image,
            &ellipse,
            &params,
        )
        .expect("batched must find a best candidate");

        assert_eq!(c_batched.x.to_bits(), c_scalar.x.to_bits());
        assert_eq!(c_batched.y.to_bits(), c_scalar.y.to_bits());
        assert_eq!(cost_batched.to_bits(), cost_scalar.to_bits());
        for i in 0..9 {
            assert_eq!(
                h_batched.as_slice()[i].to_bits(),
                h_scalar.as_slice()[i].to_bits()
            );
        }
    }
}
