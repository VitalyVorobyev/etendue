//! The per-pixel defocus PSF of an image: what the operator takes.

use crate::{Error, Result};

/// The defocus PSF of every pixel of an image: the geometric footprint of the scene point the
/// pixel sees, as its covariance (px²) and its centroid's offset from that pixel (px), in the
/// image's own pixel axes (`u` right, `v` down).
///
/// The PSF belongs to the **source**: the light a pixel sees spreads over the footprint of its
/// scene point ([`crate::blur::BlurOperator`] scatters it). A pixel with a zero covariance and a
/// zero offset keeps its light (no blur): the background a caller has no depth for, for example.
///
/// `etendue-optics`'s `CameraOptics::defocus_footprint` gives both numbers for a point; a
/// consumer with its own depth map and camera fills the field from it ([`PsfField::set`]), or
/// lets [`crate::blur::BlurCamera`] do it for a calibrated camera and its scene.
///
/// The centroid moves for two reasons the kernel draws differently: perspective (a tilted
/// sensor's footprint is a projected disc, its edge pushed and its density thinned on one side)
/// and the pupil's uneven fill (a Lambertian target or a point source: the same disc, brighter on
/// one side). [`PsfField::set`] takes the whole offset as perspective, right for a tilted sensor
/// and a uniformly filled pupil; [`PsfField::set_with_fill`] names the part that is the fill's.
/// On an untilted sensor the offset is all fill, and drawing it as perspective moves the
/// footprint's edges by about three times the offset.
#[derive(Clone, Debug, PartialEq)]
pub struct PsfField {
    width: u32,
    height: u32,
    covariance: Vec<[f64; 3]>,
    centroid: Vec<[f64; 2]>,
    /// The part of `centroid` the pupil's uneven fill gives.
    fill: Vec<[f64; 2]>,
}

impl PsfField {
    /// A field with no blur anywhere.
    #[must_use]
    pub fn sharp(width: u32, height: u32) -> Self {
        let n = width as usize * height as usize;
        Self {
            width,
            height,
            covariance: vec![[0.0; 3]; n],
            centroid: vec![[0.0; 2]; n],
            fill: vec![[0.0; 2]; n],
        }
    }

    /// Width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    fn index(&self, x: u32, y: u32) -> usize {
        y as usize * self.width as usize + x as usize
    }

    /// Set pixel `(x, y)`'s PSF: `covariance_px2` as `[xx, xy, yy]` and the centroid's offset
    /// `[du, dv]` from the pixel.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for a pixel outside the image, a non-finite value or a covariance
    /// that is not positive semi-definite (beyond `1e-12` px² of rounding).
    pub fn set(
        &mut self,
        x: u32,
        y: u32,
        covariance_px2: [f64; 3],
        centroid_px: [f64; 2],
    ) -> Result<()> {
        self.set_with_fill(x, y, covariance_px2, centroid_px, [0.0; 2])
    }

    /// [`PsfField::set`], with `fill_px` the part of the centroid's offset that the pupil's
    /// uneven fill gives (type docs): the kernel draws it as a density ramp across the
    /// footprint, the rest as perspective.
    ///
    /// # Errors
    ///
    /// As [`PsfField::set`], and for a fill offset that is not finite.
    pub fn set_with_fill(
        &mut self,
        x: u32,
        y: u32,
        covariance_px2: [f64; 3],
        centroid_px: [f64; 2],
        fill_px: [f64; 2],
    ) -> Result<()> {
        if x >= self.width || y >= self.height {
            return Err(Error::InvalidInput(format!(
                "pixel ({x}, {y}) is outside a {}×{} PSF field",
                self.width, self.height
            )));
        }
        let [a, b, d] = covariance_px2;
        let finite = covariance_px2
            .iter()
            .chain(&centroid_px)
            .chain(&fill_px)
            .all(|v| v.is_finite());
        let psd = a >= -1e-12 && d >= -1e-12 && a * d - b * b >= -1e-12 * (1.0 + a * d);
        if !(finite && psd) {
            return Err(Error::InvalidInput(format!(
                "pixel ({x}, {y}): a PSF covariance must be finite and positive semi-definite, \
                 and its centroid finite, got {covariance_px2:?}, {centroid_px:?}"
            )));
        }
        let i = self.index(x, y);
        self.covariance[i] = [a.max(0.0), b, d.max(0.0)];
        self.centroid[i] = centroid_px;
        self.fill[i] = fill_px;
        Ok(())
    }

    /// Pixel `(x, y)`'s covariance `[xx, xy, yy]` (px²) and centroid offset (px).
    ///
    /// # Panics
    ///
    /// For a pixel outside the image.
    #[must_use]
    pub fn get(&self, x: u32, y: u32) -> ([f64; 3], [f64; 2]) {
        assert!(x < self.width && y < self.height, "pixel outside the field");
        let i = self.index(x, y);
        (self.covariance[i], self.centroid[i])
    }

    /// Pixel `(x, y)`'s fill offset (px; [`PsfField::set_with_fill`]).
    ///
    /// # Panics
    ///
    /// For a pixel outside the image.
    #[must_use]
    pub fn fill(&self, x: u32, y: u32) -> [f64; 2] {
        assert!(x < self.width && y < self.height, "pixel outside the field");
        self.fill[self.index(x, y)]
    }

    /// The PSF of the pixel nearest `(x, y)` (coordinates clamped to the image): covariance,
    /// centroid offset, fill offset.
    pub(crate) fn clamped(&self, x: i64, y: i64) -> ([f64; 3], [f64; 2], [f64; 2]) {
        let x = x.clamp(0, i64::from(self.width) - 1) as usize;
        let y = y.clamp(0, i64::from(self.height) - 1) as usize;
        let i = y * self.width as usize + x;
        (self.covariance[i], self.centroid[i], self.fill[i])
    }

    /// The largest reach of any pixel's kernel: twice the largest σ of an eigen-direction (the
    /// ellipse's semi-axis) plus its centroid offset, px.
    #[cfg(test)]
    pub(crate) fn max_reach(&self) -> f64 {
        self.max_reach_where(|_| true)
    }

    /// [`PsfField::max_reach`] over the pixels (row-major index) `keep` keeps.
    pub(crate) fn max_reach_where(&self, keep: impl Fn(usize) -> bool) -> f64 {
        self.covariance
            .iter()
            .zip(&self.centroid)
            .enumerate()
            .filter(|(i, _)| keep(*i))
            .map(|(_, (c, m))| {
                let mean = 0.5 * (c[0] + c[2]);
                let r = (0.25 * (c[0] - c[2]).powi(2) + c[1] * c[1]).sqrt();
                2.0 * (mean + r).max(0.0).sqrt() + m[0].abs().max(m[1].abs())
            })
            .fold(0.0, f64::max)
    }

    /// The σ `√(tr Σ / 2)` of every pixel's PSF, row-major (px), as calibration-rs's
    /// `PointBlur::sigma_px` reads a covariance.
    #[must_use]
    pub fn sigma_px(&self) -> Vec<f64> {
        self.covariance
            .iter()
            .map(|c| (0.5 * (c[0] + c[2])).max(0.0).sqrt())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_takes_valid_psfs_only() {
        let mut f = PsfField::sharp(4, 3);
        f.set(1, 2, [2.0, 0.5, 1.0], [0.1, -0.2]).unwrap();
        assert_eq!(f.get(1, 2), ([2.0, 0.5, 1.0], [0.1, -0.2]));
        assert_eq!(f.get(0, 0), ([0.0; 3], [0.0; 2]));
        assert!(f.set(4, 0, [1.0, 0.0, 1.0], [0.0; 2]).is_err());
        assert!(f.set(0, 0, [1.0, 2.0, 1.0], [0.0; 2]).is_err());
        assert!(f.set(0, 0, [f64::NAN, 0.0, 1.0], [0.0; 2]).is_err());
        assert!(
            (f.max_reach() - (2.0 * (1.5 + (0.25 + 0.25f64).sqrt()).sqrt() + 0.2)).abs() < 1e-12
        );
        let (cov, c) = f.get(0, 2);
        assert_eq!(f.clamped(-3, 9), (cov, c, [0.0; 2]));
        f.set_with_fill(2, 1, [1.0, 0.0, 1.0], [0.1, 0.0], [0.04, 0.0])
            .unwrap();
        assert_eq!(f.fill(2, 1), [0.04, 0.0]);
        assert!(
            f.set_with_fill(2, 1, [1.0, 0.0, 1.0], [0.1, 0.0], [f64::NAN, 0.0])
                .is_err()
        );
    }
}
