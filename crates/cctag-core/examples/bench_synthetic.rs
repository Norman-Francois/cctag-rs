//! Diagnostic signé sur `01.png` / `02.png` (vs oracle C++) et benchmark synthétique
//! à vérité terrain exacte (3 et 4 couronnes, 10 régimes de difficulté).

use std::time::Instant;

use cctag_core::{detect, DetectionStatus, MarkerBank, Params};
use image::{GrayImage, Luma};

struct Regime {
    name: &'static str,
    size: u32,
    outer_radius: f32,
    tilt_y: f32,
    theta: f32,
    low: f32,
    high: f32,
    sigma_blur: f32,
    sigma_noise: f32,
    occlusion_deg: f32,
}

impl Regime {
    const fn base(name: &'static str) -> Self {
        Self {
            name,
            size: 256,
            outer_radius: 70.0,
            tilt_y: 1.0,
            theta: 0.0,
            low: 0.0,
            high: 255.0,
            sigma_blur: 0.0,
            sigma_noise: 0.0,
            occlusion_deg: 0.0,
        }
    }
}

struct XorShift64(u64);

impl XorShift64 {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn next_f64_unit(&mut self) -> f64 {
        // Uniforme dans (0, 1] pour éviter ln(0) dans Box-Muller.
        ((self.next_u64() >> 11) as f64 + 1.0) / ((1u64 << 53) as f64 + 1.0)
    }

    fn next_normal(&mut self) -> f64 {
        let u1 = self.next_f64_unit();
        let u2 = self.next_f64_unit();
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    }
}

fn gaussian_blur(src: &GrayImage, sigma: f32) -> GrayImage {
    if sigma <= 0.0 {
        return src.clone();
    }
    let w = src.width() as usize;
    let h = src.height() as usize;
    let radius = (3.0 * sigma).ceil() as isize;
    let mut kernel = Vec::with_capacity((2 * radius + 1) as usize);
    let denom = 2.0 * sigma * sigma;
    let mut sum = 0.0f32;
    for k in -radius..=radius {
        let kf = k as f32;
        let v = (-(kf * kf) / denom).exp();
        kernel.push(v);
        sum += v;
    }
    for v in &mut kernel {
        *v /= sum;
    }

    let raw = src.as_raw();
    let mut tmp = vec![0.0f32; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut acc = 0.0f32;
            for (ki, &kv) in kernel.iter().enumerate() {
                let offset = ki as isize - radius;
                let sx = (x as isize + offset).clamp(0, w as isize - 1) as usize;
                acc += raw[row + sx] as f32 * kv;
            }
            tmp[row + x] = acc;
        }
    }

    let mut out = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut acc = 0.0f32;
            for (ki, &kv) in kernel.iter().enumerate() {
                let offset = ki as isize - radius;
                let sy = (y as isize + offset).clamp(0, h as isize - 1) as usize;
                acc += tmp[sy * w + x] * kv;
            }
            out[y * w + x] = acc.round().clamp(0.0, 255.0) as u8;
        }
    }
    GrayImage::from_raw(src.width(), src.height(), out).expect("dimensions valides")
}

fn add_gaussian_noise(img: &mut GrayImage, sigma: f32, seed: u64) {
    if sigma <= 0.0 {
        return;
    }
    let mut rng = XorShift64::new(seed);
    let sigma64 = sigma as f64;
    for px in img.as_mut() {
        let noisy = *px as f64 + rng.next_normal() * sigma64;
        *px = noisy.round().clamp(0.0, 255.0) as u8;
    }
}

fn draw_supersampled_marker(
    bank: &MarkerBank,
    id: usize,
    cx: f32,
    cy: f32,
    regime: &Regime,
) -> GrayImage {
    let ratios = bank.signature(id).expect("ID valide dans la banque");
    let mut radii = Vec::with_capacity(ratios.len() + 1);
    radii.push(regime.outer_radius);
    for &ratio in ratios.iter().rev() {
        radii.push(regime.outer_radius / ratio);
    }

    let size = regime.size;
    let ss = 8usize;
    let (ct, st) = (regime.theta.cos(), regime.theta.sin());
    let occ_half = (regime.occlusion_deg * 0.5).to_radians();
    let occ_center = 30.0f32.to_radians();
    let occ_r_min = 0.4 * regime.outer_radius;
    let occ_r_max = 1.1 * regime.outer_radius;

    let mut image = GrayImage::from_pixel(size, size, Luma([regime.high.round() as u8]));
    for y in 0..size {
        for x in 0..size {
            let mut acc = 0.0f32;
            for sy in 0..ss {
                let oy = (sy as f32 + 0.5) / ss as f32 - 0.5;
                for sx in 0..ss {
                    let ox = (sx as f32 + 0.5) / ss as f32 - 0.5;
                    let dx = (x as f32 + ox) - cx;
                    let dy = (y as f32 + oy) - cy;
                    let u = dx * ct + dy * st;
                    let v = (-dx * st + dy * ct) / regime.tilt_y;
                    let d = u.hypot(v);
                    let mut color = regime.high;
                    for (idx, &r) in radii.iter().enumerate() {
                        if d <= r {
                            color = if idx % 2 == 0 {
                                regime.low
                            } else {
                                regime.high
                            };
                        }
                    }
                    if regime.occlusion_deg > 0.0 && d >= occ_r_min && d <= occ_r_max {
                        let ang = v.atan2(u);
                        let mut diff = ang - occ_center;
                        while diff > std::f32::consts::PI {
                            diff -= std::f32::consts::TAU;
                        }
                        while diff < -std::f32::consts::PI {
                            diff += std::f32::consts::TAU;
                        }
                        if diff.abs() <= occ_half {
                            color = 128.0;
                        }
                    }
                    acc += color;
                }
            }
            let val = (acc / (ss * ss) as f32).round().clamp(0.0, 255.0) as u8;
            image.put_pixel(x, y, Luma([val]));
        }
    }
    image
}

fn percentile_sorted(sorted: &[f32], p: f32) -> f32 {
    if sorted.is_empty() {
        return f32::NAN;
    }
    let idx = ((sorted.len() - 1) as f32 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn median_sorted(sorted: &[f32]) -> f32 {
    let n = sorted.len();
    if n == 0 {
        return f32::NAN;
    }
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        0.5 * (sorted[n / 2 - 1] + sorted[n / 2])
    }
}

fn run_golden_diagnostic() {
    println!("## Partie A — Diagnostic signé `(dx, dy)` sur `01.png` / `02.png` vs oracle C++\n");
    println!("| Image | ID | Level | dx (px) | dy (px) | dist (px) |");
    println!("|---|---:|---:|---:|---:|---:|");

    type GoldenCase = (&'static str, &'static [u8], &'static [(usize, f32, f32)]);
    let golden_cases: [GoldenCase; 2] = [
        (
            "01.png",
            include_bytes!("../../../fixtures/golden/01.png"),
            &[
                (0, 884.78, 812.05),
                (15, 932.14, 963.59),
                (16, 14.88, 416.73),
                (19, 485.82, 480.82),
                (20, 1148.96, 885.66),
            ],
        ),
        (
            "02.png",
            include_bytes!("../../../fixtures/golden/02.png"),
            &[
                (6, 1450.03, 666.80),
                (11, 408.46, 782.57),
                (16, 1703.18, 513.92),
                (17, 1476.08, 827.36),
                (22, 785.15, 875.72),
                (25, 947.19, 769.55),
            ],
        ),
    ];

    let mut l0_stats: Vec<(f32, f32, f32)> = Vec::new();
    let mut lgt0_stats: Vec<(f32, f32, f32)> = Vec::new();
    let mut all_stats: Vec<(f32, f32, f32)> = Vec::new();
    let params = Params::default();

    for (name, bytes, expected) in golden_cases {
        let img = image::load_from_memory(bytes)
            .expect("image golden valide")
            .to_luma8();
        let markers = detect(&img, &params).expect("détection golden réussie");
        let reliable: Vec<_> = markers
            .into_iter()
            .filter(|m| m.status == DetectionStatus::Reliable)
            .collect();
        for &(exp_id, ox, oy) in expected {
            if let Some(m) = reliable.iter().find(|m| m.id == Some(exp_id)) {
                let dx = m.center.x - ox;
                let dy = m.center.y - oy;
                let dist = dx.hypot(dy);
                println!(
                    "| {name} | {exp_id} | {} | {dx:+.4} | {dy:+.4} | {dist:.4} |",
                    m.pyramid_level
                );
                let tup = (dx, dy, dist);
                all_stats.push(tup);
                if m.pyramid_level == 0 {
                    l0_stats.push(tup);
                } else {
                    lgt0_stats.push(tup);
                }
            } else {
                println!("| {name} | {exp_id} | MISSING | - | - | - |");
            }
        }
    }

    let summarize = |label: &str, items: &[(f32, f32, f32)]| {
        if items.is_empty() {
            println!("| {label} | 0 | - | - | - |");
            return;
        }
        let n = items.len() as f32;
        let mean_dx = items.iter().map(|t| t.0).sum::<f32>() / n;
        let mean_dy = items.iter().map(|t| t.1).sum::<f32>() / n;
        let mean_dist = items.iter().map(|t| t.2).sum::<f32>() / n;
        println!(
            "| {label} | {} | {mean_dx:+.4} | {mean_dy:+.4} | {mean_dist:.4} |",
            items.len()
        );
    };

    println!("\n| Groupe | n | mean_dx (px) | mean_dy (px) | mean_dist (px) |");
    println!("|---|---:|---:|---:|---:|");
    summarize("level == 0", &l0_stats);
    summarize("level > 0", &lgt0_stats);
    summarize("global", &all_stats);
    println!();
}

fn run_synthetic_benchmark() {
    let regimes = [
        Regime::base("ideal"),
        Regime {
            outer_radius: 75.0,
            tilt_y: 0.65,
            theta: 0.4,
            ..Regime::base("tilt_0.65")
        },
        Regime {
            outer_radius: 80.0,
            tilt_y: 0.40,
            theta: 0.7,
            ..Regime::base("tilt_0.40")
        },
        Regime {
            sigma_blur: 1.2,
            ..Regime::base("blur_1.2")
        },
        Regime {
            sigma_blur: 2.2,
            ..Regime::base("blur_2.2")
        },
        Regime {
            sigma_noise: 18.0,
            ..Regime::base("noise_18")
        },
        Regime {
            low: 85.0,
            high: 170.0,
            ..Regime::base("low_contrast")
        },
        Regime {
            size: 160,
            outer_radius: 28.0,
            ..Regime::base("small_r28")
        },
        Regime {
            outer_radius: 75.0,
            tilt_y: 0.60,
            theta: 0.5,
            low: 45.0,
            high: 210.0,
            sigma_blur: 1.0,
            sigma_noise: 12.0,
            ..Regime::base("combined_hard")
        },
        Regime {
            occlusion_deg: 25.0,
            ..Regime::base("occlusion_25deg")
        },
    ];

    let phases: [(f32, f32); 4] = [(0.0, 0.0), (0.3, -0.3), (-0.25, 0.4), (0.45, 0.15)];
    let crown_configs: [(usize, [usize; 5]); 2] =
        [(3, [0, 5, 12, 20, 31]), (4, [0, 25, 63, 95, 127])];

    for (n_crowns, ids) in crown_configs {
        let bank = MarkerBank::new(n_crowns).expect("banque intégrée valide");
        let params = Params::new(n_crowns).with_layers(3);
        let total = ids.len() * phases.len();

        println!("## Partie B — Benchmark synthétique ({n_crowns} couronnes, {total} images/régime, layers=3)\n");
        println!(
            "| Régime | Rappel exact | FP / mauvais ID | mean (px) | median (px) | p95 (px) | max (px) | mean_dx | mean_dy | ms/img |"
        );
        println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|");

        for (r_idx, regime) in regimes.iter().enumerate() {
            let mut ok = 0usize;
            let mut wrong_or_fp = 0usize;
            let mut errs = Vec::with_capacity(total);
            let mut dxs = Vec::with_capacity(total);
            let mut dys = Vec::with_capacity(total);
            let mut total_ms = 0.0f64;

            for &id in &ids {
                for (p_idx, &(px, py)) in phases.iter().enumerate() {
                    let cx = regime.size as f32 * 0.5 + px;
                    let cy = regime.size as f32 * 0.5 + py;
                    let mut img = draw_supersampled_marker(&bank, id, cx, cy, regime);
                    if regime.sigma_blur > 0.0 {
                        img = gaussian_blur(&img, regime.sigma_blur);
                    }
                    if regime.sigma_noise > 0.0 {
                        let seed = ((n_crowns as u64) << 40)
                            ^ ((r_idx as u64) << 24)
                            ^ ((id as u64) << 8)
                            ^ (p_idx as u64)
                            ^ 0x9E37_79B9_7F4A_7C15;
                        add_gaussian_noise(&mut img, regime.sigma_noise, seed);
                    }

                    let t0 = Instant::now();
                    let markers = detect(&img, &params).unwrap_or_default();
                    total_ms += t0.elapsed().as_secs_f64() * 1000.0;

                    let reliable: Vec<_> = markers
                        .into_iter()
                        .filter(|m| m.status == DetectionStatus::Reliable)
                        .collect();

                    let mut matched = false;
                    for m in reliable {
                        if !matched && m.id == Some(id) {
                            let dx = m.center.x - cx;
                            let dy = m.center.y - cy;
                            errs.push(dx.hypot(dy));
                            dxs.push(dx);
                            dys.push(dy);
                            ok += 1;
                            matched = true;
                        } else {
                            wrong_or_fp += 1;
                        }
                    }
                }
            }

            let avg_ms = total_ms / total as f64;
            if errs.is_empty() {
                println!(
                    "| {} | {ok}/{total} | {wrong_or_fp} | - | - | - | - | - | - | {avg_ms:.2} |",
                    regime.name
                );
            } else {
                errs.sort_by(|a, b| a.total_cmp(b));
                let n = errs.len() as f32;
                let mean = errs.iter().sum::<f32>() / n;
                let med = median_sorted(&errs);
                let p95 = percentile_sorted(&errs, 0.95);
                let max = *errs.last().unwrap();
                let mean_dx = dxs.iter().sum::<f32>() / n;
                let mean_dy = dys.iter().sum::<f32>() / n;
                println!(
                    "| {} | {ok}/{total} | {wrong_or_fp} | {mean:.4} | {med:.4} | {p95:.4} | {max:.4} | {mean_dx:+.4} | {mean_dy:+.4} | {avg_ms:.2} |",
                    regime.name
                );
            }
        }
        println!();
    }
}

fn main() {
    let t0 = Instant::now();
    run_golden_diagnostic();
    run_synthetic_benchmark();
    eprintln!(
        "Benchmark terminé en {:.2} s",
        t0.elapsed().as_secs_f64()
    );
}
