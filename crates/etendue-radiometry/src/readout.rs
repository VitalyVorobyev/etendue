//! The sensor's readout as arithmetic (ADR 0013, C9): EMVA 1288's linear model of a pixel's mean
//! and variance, in electrons and in digital numbers, and the digitisation of one exposure's
//! electrons. No random draws: a caller that simulates noise draws the electrons (Poisson, read
//! noise, PRNU) itself and passes them to [`Readout::digitise`].
//!
//! # The linear model (EMVA 1288, release 4.0, §2)
//!
//! A pixel collecting `μ_s` signal electrons in an exposure `t` adds `μ_d = i_d t` dark electrons.
//! Both are Poisson, so with the read noise `σ_r`
//!
//! ```text
//! μ_e = μ_s + μ_d,                σ_e² = μ_s + μ_d + σ_r²,
//! μ_y = b + K μ_e,                σ_y² = K² σ_e² + σ_q²,   σ_q² = 1/12 DN²,
//! SNR = μ_s / √(σ_e² + σ_q²/K²),
//! ```
//!
//! `K` the conversion gain (DN/e⁻), `b` the black level, `σ_q²` the quantisation noise of
//! rounding to integers. The mean saturates at the full well and at the ADC's top,
//! `2^bits − 1`; [`ReadoutLevel::saturated`] says when, and the variances are then the linear
//! model's, not the clipped distribution's. The SNR counts the dark current's shot noise
//! (calib-light's omits it, ADR 0013).
//!
//! **Gain and full well.** The gain that maps the full well onto the ADC's top is
//! `K = (2^bits − 1 − b)/FW` ([`Readout::full_well_gain`]); `K = (2^bits − 1)/FW` ignores the
//! black level and clips the ADC at `1 − b/(2^bits − 1)` of the well (99.2 % for `b = 32` on
//! 12 bits, calib-light's preset).

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// A sensor's readout chain (module docs).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(deny_unknown_fields)
)]
#[non_exhaustive]
pub struct Readout {
    /// Conversion gain `K`, digital numbers per electron.
    pub gain_dn_per_e: f64,
    /// Black level `b`, digital numbers.
    pub black_level_dn: f64,
    /// ADC bit depth, 1 … 16.
    pub bits: u32,
    /// Full-well capacity, electrons.
    pub full_well_e: f64,
    /// Read noise `σ_r`, RMS electrons.
    pub read_noise_e: f64,
    /// Dark current `i_d`, electrons per pixel per second.
    pub dark_current_e_per_s: f64,
}

/// A pixel's level by the linear model (module docs).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[non_exhaustive]
pub struct ReadoutLevel {
    /// Dark electrons `μ_d = i_d t`.
    pub dark_e: f64,
    /// Mean electrons `μ_s + μ_d`, held at the full well.
    pub mean_e: f64,
    /// Variance in electrons², `μ_s + μ_d + σ_r²`.
    pub variance_e2: f64,
    /// Mean digital number `b + K μ_e`, held to `[0, 2^bits − 1]`.
    pub mean_dn: f64,
    /// Variance in DN², `K² σ_e² + 1/12`.
    pub variance_dn2: f64,
    /// `μ_s / √(σ_e² + 1/(12 K²))`.
    pub snr: f64,
    /// The mean reached the full well or the ADC's top.
    pub saturated: bool,
}

impl Readout {
    /// A readout chain: gain (DN/e⁻), black level (DN), bit depth, full well (e⁻), read noise
    /// (e⁻ RMS) and dark current (e⁻/s).
    #[must_use]
    pub fn new(
        gain_dn_per_e: f64,
        black_level_dn: f64,
        bits: u32,
        full_well_e: f64,
        read_noise_e: f64,
        dark_current_e_per_s: f64,
    ) -> Self {
        Self {
            gain_dn_per_e,
            black_level_dn,
            bits,
            full_well_e,
            read_noise_e,
            dark_current_e_per_s,
        }
    }

    /// The ADC's top, `2^bits − 1` DN.
    #[must_use]
    pub fn max_dn(&self) -> f64 {
        f64::from((1u32 << self.bits.min(31)) - 1)
    }

    /// The gain (DN/e⁻) that maps a full well of `full_well_e` onto the top of a `bits`-bit ADC
    /// above the black level `black_level_dn`: `(2^bits − 1 − b)/FW` (module docs).
    #[must_use]
    pub fn full_well_gain(bits: u32, black_level_dn: f64, full_well_e: f64) -> f64 {
        (f64::from((1u32 << bits.min(31)) - 1) - black_level_dn) / full_well_e
    }

    /// One exposure's `electrons` (already drawn, noise included) as the ADC gives them: held to
    /// `[0, FW]`, times the gain, plus the black level, rounded and held to `[0, 2^bits − 1]`.
    #[must_use]
    pub fn digitise(&self, electrons: f64) -> u16 {
        let electrons = electrons.clamp(0.0, self.full_well_e);
        let value = self.black_level_dn + self.gain_dn_per_e * electrons;
        value.round().clamp(0.0, self.max_dn()) as u16
    }
}

/// The mean and variance of a pixel that collects `signal_e` signal electrons in `exposure_s`
/// through `readout` (module docs).
#[must_use]
pub fn readout(signal_e: f64, exposure_s: f64, readout: &Readout) -> ReadoutLevel {
    let k = readout.gain_dn_per_e;
    let dark_e = readout.dark_current_e_per_s * exposure_s;
    let total = signal_e + dark_e;
    let variance_e2 = total + readout.read_noise_e * readout.read_noise_e;
    let quantisation = 1.0 / 12.0;
    let linear_dn = readout.black_level_dn + k * total.min(readout.full_well_e);
    let max_dn = readout.max_dn();
    ReadoutLevel {
        dark_e,
        mean_e: total.min(readout.full_well_e),
        variance_e2,
        mean_dn: linear_dn.clamp(0.0, max_dn),
        variance_dn2: k * k * variance_e2 + quantisation,
        snr: signal_e / (variance_e2 + quantisation / (k * k)).sqrt(),
        saturated: total >= readout.full_well_e || linear_dn >= max_dn,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sensor() -> Readout {
        Readout::new(0.25, 16.0, 12, 12_000.0, 3.0, 50.0)
    }

    #[test]
    fn the_linear_model_by_hand() {
        // 4 000 signal e⁻ in 10 ms with 50 e⁻/s dark: μ_e = 4 000.5, σ_e² = 4 000.5 + 9.
        let r = readout(4000.0, 0.01, &sensor());
        assert!((r.dark_e - 0.5).abs() < 1e-15);
        assert_eq!(r.mean_e, 4000.5);
        assert_eq!(r.variance_e2, 4009.5);
        assert!((r.mean_dn - (16.0 + 0.25 * 4000.5)).abs() < 1e-12);
        assert!((r.variance_dn2 - (0.0625 * 4009.5 + 1.0 / 12.0)).abs() < 1e-12);
        let snr = 4000.0 / (4009.5_f64 + 1.0 / (12.0 * 0.0625)).sqrt();
        assert!((r.snr - snr).abs() < 1e-12);
        assert!(!r.saturated);
    }

    #[test]
    fn the_photon_transfer_curve_has_the_gain_for_its_slope() {
        // EMVA 1288's method: σ_y² − σ_y,dark² = K (μ_y − μ_y,dark).
        let s = sensor();
        let dark = readout(0.0, 0.01, &s);
        for signal in [500.0, 3000.0, 9000.0] {
            let r = readout(signal, 0.01, &s);
            let slope = (r.variance_dn2 - dark.variance_dn2) / (r.mean_dn - dark.mean_dn);
            assert!((slope - s.gain_dn_per_e).abs() < 1e-12, "{slope}");
        }
    }

    /// calib-light's SNR omits the dark current's shot noise (ADR 0013): at 100 signal electrons
    /// in 0.5 s with 200 e⁻/s dark (100 dark electrons) and 3 e⁻ read noise, the SNR is
    /// `100/√(100 + 100 + 9 + 1/(12K²))`, not `100/√(109 + …)`.
    #[test]
    fn the_snr_counts_the_dark_current() {
        let s = Readout::new(0.25, 16.0, 12, 12_000.0, 3.0, 200.0);
        let r = readout(100.0, 0.5, &s);
        let q = 1.0 / (12.0 * 0.0625);
        assert!((r.snr - 100.0 / (209.0_f64 + q).sqrt()).abs() < 1e-12);
        assert!(r.snr < 100.0 / (109.0_f64 + q).sqrt() * 0.73);
    }

    /// The full well and the ADC's top: the gain `(2^bits − 1 − b)/FW` puts the full well at the
    /// ADC's top; calib-light's preset `(2^bits − 1)/FW` clips the ADC at 99.22 % of the well for
    /// a black level of 32 on 12 bits.
    #[test]
    fn the_gain_that_fits_the_well() {
        let (bits, black, fw) = (12, 32.0, 10_000.0);
        let k = Readout::full_well_gain(bits, black, fw);
        let fit = Readout::new(k, black, bits, fw, 0.0, 0.0);
        assert!((readout(fw, 0.0, &fit).mean_dn - 4095.0).abs() < 1e-9);
        let preset = Readout::new(4095.0 / fw, black, bits, fw, 0.0, 0.0);
        // Electrons at which the preset reaches the ADC's top.
        let clip = (4095.0 - black) / preset.gain_dn_per_e;
        assert!((clip / fw - (1.0 - 32.0 / 4095.0)).abs() < 1e-12);
        assert!((clip / fw - 0.9922).abs() < 1e-4);
        assert!(readout(clip + 1.0, 0.0, &preset).saturated);
        assert!(!readout(clip - 1.0, 0.0, &fit).saturated);
    }

    #[test]
    fn digitising_one_exposure() {
        let s = sensor();
        assert_eq!(s.digitise(0.0), 16);
        assert_eq!(s.digitise(-50.0), 16);
        assert_eq!(s.digitise(4000.0), 1016);
        assert_eq!(s.digitise(1e9), 3016);
        let small = Readout::new(1.0, 16.0, 8, 12_000.0, 0.0, 0.0);
        assert_eq!(small.digitise(1e4), 255);
        assert_eq!(small.max_dn(), 255.0);
    }
}
