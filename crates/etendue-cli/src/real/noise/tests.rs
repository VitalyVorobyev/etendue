//! The estimator's bias, measured on etendue's sensor model (etendue-synth `sensor`) with a known
//! gain and read noise: flat staircases (no content) and a blurred ring grid lit unevenly, as a
//! real target frame is. The printed tables are the record's (`p29_real_noise.md`).

use etendue_synth::sensor::SensorModel;

use super::estimator::{Bins, EstimatorSettings, Frame, LevelBin};
use super::fit::{equivalent, fit};
use super::model::{SensorTemplate, measure};

/// A sensor of the real six-camera frames' order (module record): K = 0.033 DN/e⁻ at 8 bits,
/// 6 e⁻ read noise, black level 1 DN.
fn real_like() -> SensorTemplate {
    SensorTemplate {
        frame: "target".into(),
        exposure_s: None,
        gain_dn_per_electron: 0.033,
        read_noise_electrons: 6.0,
        dark_electrons: 0.0,
        black_level_dn: 1.0,
        full_well_electrons: 254.0 / 0.033,
        prnu: 0.0,
        bits: 8,
    }
}

/// The station's template at its target frames: K = 0.124/16 DN/e⁻, 3.1 e⁻, black level 2 DN.
fn station() -> SensorTemplate {
    SensorTemplate {
        gain_dn_per_electron: 0.124 / 16.0,
        read_noise_electrons: 3.1,
        dark_electrons: 0.04,
        black_level_dn: 2.0,
        full_well_electrons: 33_000.0,
        ..real_like()
    }
}

/// The largest error of a bin's σ against the law, less three of its standard errors, among the
/// bins whose law σ is at least `min_sigma`: a bias, beyond the bins' own scatter.
fn worst_relative(bins: &[LevelBin], t: &SensorTemplate, min_sigma: f64) -> f64 {
    bins.iter()
        .filter(|b| t.sigma_at(b.level_dn) >= min_sigma)
        .map(|b| {
            let se = 0.5 * b.variance_se_dn2 / b.variance_dn2;
            ((b.sigma_dn / t.sigma_at(b.level_dn) - 1.0).abs() - 3.0 * se).max(0.0)
        })
        .fold(0.0, f64::max)
}

fn print(name: &str, bins: &[LevelBin], t: &SensorTemplate) {
    println!("{name}: level, pixels, measured σ, law σ, ratio, whiteness");
    for b in bins {
        let law = t.sigma_at(b.level_dn);
        println!(
            "  {:6.1} {:8} {:6.3} {:6.3} {:6.3} {:6.3}",
            b.level_dn,
            b.pixels,
            b.sigma_dn,
            law,
            b.sigma_dn / law,
            b.whiteness
        );
    }
}

#[test]
fn a_flat_staircase_recovers_the_law() {
    let settings = EstimatorSettings::default();
    let t = real_like();
    let bins = measure(&t, &settings);
    print("flat, K = 0.033", &bins, &t);
    let f = fit(&bins, t.black_level_dn).unwrap();
    let e = equivalent(&f, 255.0).unwrap();
    println!(
        "  fit: a = {:.4} DN², b = {:.5} (K {:.5}), read {:.2} e⁻ (true {:.2})",
        f.a_dn2, f.b, t.gain_dn_per_electron, e.read_noise_electrons, t.read_noise_electrons
    );
    assert!(worst_relative(&bins, &t, 0.0) < 0.01);
    assert!((f.b / t.gain_dn_per_electron - 1.0).abs() < 0.03, "{f:?}");
    assert!((e.read_noise_electrons / t.read_noise_electrons - 1.0).abs() < 0.25);
}

#[test]
fn the_station_template_is_measured_low_where_rounding_hides() {
    // σ under about 0.5 DN: neighbours round alike and the operator cancels part of the rounding
    // (estimator docs), so the estimator reads below the law; above it, within a few per cent.
    let settings = EstimatorSettings::default();
    let t = station();
    let bins = measure(&t, &settings);
    print("flat, station template", &bins, &t);
    assert!(worst_relative(&bins, &t, 0.6) < 0.01);
    let quiet: Vec<_> = bins
        .iter()
        .filter(|b| t.sigma_at(b.level_dn) < 0.4)
        .collect();
    assert!(!quiet.is_empty());
    assert!(quiet.iter().all(|b| b.sigma_dn < t.sigma_at(b.level_dn)));
}

/// A ring grid (pitch 32 px, black annuli of radii 6 to 10 px at 15 % of the paper's level) lit
/// from 12 to 150 DN down the frame (about 0.3 DN per px), 4×4 supersampled, blurred by a
/// Gaussian of `blur` px.
fn ring_grid(w: usize, h: usize, blur: f64) -> Vec<f64> {
    let mut sharp = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut ink = 0.0;
            for s in 0..16 {
                let px = x as f64 + (f64::from(s % 4) + 0.5) / 4.0;
                let py = y as f64 + (f64::from(s / 4) + 0.5) / 4.0;
                let (dx, dy) = (px.rem_euclid(32.0) - 16.0, py.rem_euclid(32.0) - 16.0);
                let r = dx.hypot(dy);
                if (6.0..10.0).contains(&r) {
                    ink += 1.0 / 16.0;
                }
            }
            let paper = 12.0 + 138.0 * y as f64 / (h - 1) as f64;
            sharp[y * w + x] = paper * (1.0 - 0.85 * ink);
        }
    }
    gaussian(&sharp, w, h, blur)
}

fn gaussian(v: &[f64], w: usize, h: usize, sigma: f64) -> Vec<f64> {
    let r = (4.0 * sigma).ceil() as isize;
    let k: Vec<f64> = (-r..=r)
        .map(|i| (-(i * i) as f64 / (2.0 * sigma * sigma)).exp())
        .collect();
    let norm: f64 = k.iter().sum();
    let pass = |src: &[f64], step: usize, n: usize, other: usize| {
        let mut out = vec![0.0; w * h];
        for o in 0..other {
            for i in 0..n {
                let mut s = 0.0;
                for (j, kv) in k.iter().enumerate() {
                    let at = (i as isize + j as isize - r).clamp(0, n as isize - 1) as usize;
                    let idx = if step == 1 { o * w + at } else { at * w + o };
                    s += kv * src[idx];
                }
                let idx = if step == 1 { o * w + i } else { i * w + o };
                out[idx] = s / norm;
            }
        }
        out
    };
    let x = pass(v, 1, w, h);
    pass(&x, w, h, w)
}

fn ring_bins(t: &SensorTemplate, blur: f64, frames: u64) -> Vec<LevelBin> {
    let (w, h) = (320, 480);
    let content = ring_grid(w, h, blur);
    let rgb: Vec<f32> = content
        .iter()
        .flat_map(|&v| [(v - t.black_level_dn).max(0.0) as f32, 0.0, 0.0])
        .collect();
    let model = SensorModel {
        electrons_per_unit: 1.0 / t.gain_dn_per_electron,
        rgb_weights: [1.0, 0.0, 0.0],
        prnu: t.prnu,
        dark_electrons: t.dark_electrons,
        read_noise_electrons: t.read_noise_electrons,
        full_well_electrons: t.full_well_electrons,
        gain_dn_per_electron: t.gain_dn_per_electron,
        black_level_dn: t.black_level_dn,
        bits: 8,
        seed: 29,
        noiseless: false,
    };
    let settings = EstimatorSettings {
        min_pixels: 300,
        ..EstimatorSettings::default()
    };
    let mut bins = Bins::default();
    for f in 0..frames {
        let image = model.expose(&rgb, w as u32, h as u32, f).unwrap();
        let frame = Frame {
            dn: &image.dn,
            width: w,
            roi: [0, 0, w, h],
            floor: t.black_level_dn.floor() as u16,
            ceiling: 255,
        };
        bins.add(&frame, &settings);
    }
    bins.finish(&settings)
}

#[test]
fn a_blurred_ring_grid_biases_the_estimate_little() {
    let t = real_like();
    for blur in [1.0, 2.5] {
        let bins = ring_bins(&t, blur, 4);
        print(
            &format!("ring grid, blur σ {blur} px, K = 0.033"),
            &bins,
            &t,
        );
        let f = fit(&bins, t.black_level_dn).unwrap();
        println!(
            "  fit: b = {:.5} ({:+.1} %), a = {:.4} DN² (true {:.4}), {} bins",
            f.b,
            100.0 * (f.b / t.gain_dn_per_electron - 1.0),
            f.a_dn2,
            t.sigma_at(t.black_level_dn).powi(2),
            f.bins
        );
        assert!(bins.len() >= 5, "{} bins", bins.len());
        assert!(worst_relative(&bins, &t, 0.0) < 0.03);
        assert!((f.b / t.gain_dn_per_electron - 1.0).abs() < 0.06, "{f:?}");
    }
}

#[test]
fn noise_smoothed_across_pixels_is_not_white() {
    // White noise reads 1; the same noise smoothed by [1 2 1]/4 in x reads far below it (and the
    // operator, which assumes white noise, reads it low).
    let t = real_like();
    let settings = EstimatorSettings::default();
    let white = measure(&t, &settings);
    let mean = white.iter().map(|b| b.whiteness).sum::<f64>() / white.len() as f64;
    assert!((mean - 1.0).abs() < 0.02, "{mean}");
    let (w, h) = (256_usize, 256_usize);
    let rgb = vec![[60.0_f32, 0.0, 0.0]; w * h].concat();
    let model = SensorModel {
        electrons_per_unit: 1.0 / t.gain_dn_per_electron,
        rgb_weights: [1.0, 0.0, 0.0],
        prnu: 0.0,
        dark_electrons: 0.0,
        read_noise_electrons: t.read_noise_electrons,
        full_well_electrons: t.full_well_electrons,
        gain_dn_per_electron: t.gain_dn_per_electron,
        black_level_dn: t.black_level_dn,
        bits: 8,
        seed: 3,
        noiseless: false,
    };
    let image = model.expose(&rgb, w as u32, h as u32, 0).unwrap();
    let smoothed: Vec<u16> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let at = |x: usize| f64::from(image.dn[y * w + x.clamp(0, w - 1)]);
            ((at(x.saturating_sub(1)) + 2.0 * at(x) + at(x + 1)) / 4.0).round() as u16
        })
        .collect();
    let mut bins = Bins::default();
    let frame = Frame {
        dn: &smoothed,
        width: w,
        roi: [0, 0, w, h],
        floor: 0,
        ceiling: 255,
    };
    bins.add(&frame, &settings);
    let bins = bins.finish(&settings);
    println!("smoothed: {bins:?}");
    assert!(bins.iter().all(|b| b.whiteness < 0.4));
}
