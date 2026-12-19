//! A photometric render from the studio: the cell's photometric document
//! (`etendue station import` writes it) with the studio's exposure and gain.
//! The overrides replace the document's values; everything else (the sensor,
//! the readout, the blur) is the document's.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use etendue_cli::render::photometric;
use etendue_scene::OpticsSpec;
use etendue_synth::photometry::{CameraBlur, Exposure, LaserFrame, Photometric};
use serde::Deserialize;

/// The document and what the studio sets over it.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhotometricRequest {
    /// The photometric document.
    pub document: PathBuf,
    /// The target frame's exposure, seconds (a fixed exposure).
    #[serde(default)]
    pub exposure_s: Option<f64>,
    /// The target frame's conversion gain, DN per electron.
    #[serde(default)]
    pub gain_dn_per_electron: Option<f64>,
    /// The laser frame's exposure, seconds.
    #[serde(default)]
    pub laser_exposure_s: Option<f64>,
    /// The laser frame's analogue gain, relative to the target frame's.
    #[serde(default)]
    pub laser_gain: Option<f64>,
    /// The document's `blur` map as the studio holds it (its blur fold), replacing the
    /// document's whole: a camera left out is rendered sharp.
    #[serde(default)]
    pub blur: Option<BTreeMap<String, CameraBlur>>,
    /// The document's `optics` map as the blur fold holds it, replacing the document's whole.
    #[serde(default)]
    pub optics: Option<BTreeMap<String, OpticsSpec>>,
}

impl PhotometricRequest {
    /// The document as read, with the overrides applied.
    ///
    /// # Errors
    ///
    /// If the document does not read, or an override is not positive and finite.
    pub fn resolve(&self) -> Result<Photometric> {
        let mut settings = photometric::read(&self.document)?;
        apply(&mut settings, self)?;
        Ok(settings)
    }

    /// Where the document is (for the shell's access check).
    pub fn document(&self) -> &Path {
        &self.document
    }
}

fn positive(name: &str, value: Option<f64>) -> Result<Option<f64>> {
    match value {
        Some(v) if !(v.is_finite() && v > 0.0) => bail!("{name} must be positive, not {v}"),
        v => Ok(v),
    }
}

fn apply(settings: &mut Photometric, over: &PhotometricRequest) -> Result<()> {
    if let Some(exposure_s) = positive("the exposure", over.exposure_s)? {
        settings.exposure = Exposure::Fixed { exposure_s };
    }
    if let Some(gain) = positive("the gain", over.gain_dn_per_electron)? {
        settings.gain_dn_per_electron = Some(gain);
    }
    if let Some(blur) = &over.blur {
        settings.blur = blur.clone();
    }
    if let Some(optics) = &over.optics {
        settings.optics = optics.clone();
    }
    let laser_exposure = positive("the laser frame's exposure", over.laser_exposure_s)?;
    let laser_gain = positive("the laser frame's gain", over.laser_gain)?;
    match (&mut settings.laser_frame, laser_exposure, laser_gain) {
        (_, None, None) => {}
        (Some(frame), exposure, gain) => {
            frame.exposure_s = exposure.unwrap_or(frame.exposure_s);
            frame.gain = gain.unwrap_or(frame.gain);
        }
        (None, Some(exposure_s), gain) => {
            settings.laser_frame = Some(LaserFrame {
                exposure_s,
                gain: gain.unwrap_or(1.0),
            });
        }
        (None, None, Some(_)) => {
            bail!(
                "a laser frame's gain needs its exposure: the document gives the laser frame none"
            )
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(dir: &Path, laser_frame: bool) -> PathBuf {
        let mut doc = serde_json::json!({
            "sensor": {
                "pixel_pitch_m": 6.9e-6, "resolution": [720, 540], "well_depth_e": 33000.0,
                "read_noise_e": 3.1, "qe_curve": [[400.0, 0.5], [850.0, 0.14]],
                "dark_current_e_per_s": 2.0
            },
            "wavelength_nm": 405.0,
            "exposure": {"type": "fixed", "exposure_s": 0.02},
            "bits": 8,
            "gain_dn_per_electron": 0.0077
        });
        if laser_frame {
            doc["laser_frame"] = serde_json::json!({"exposure_s": 9e-5, "gain": 4.0});
        }
        let path = dir.join(format!("photometric_{laser_frame}.json"));
        std::fs::write(&path, doc.to_string()).unwrap();
        path
    }

    fn request(document: PathBuf) -> PhotometricRequest {
        PhotometricRequest {
            document,
            exposure_s: None,
            gain_dn_per_electron: None,
            laser_exposure_s: None,
            laser_gain: None,
            blur: None,
            optics: None,
        }
    }

    #[test]
    fn without_overrides_the_document_is_as_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = document(dir.path(), true);
        assert_eq!(
            request(path.clone()).resolve().unwrap(),
            photometric::read(&path).unwrap()
        );
    }

    #[test]
    fn the_overrides_replace_the_documents_values() {
        let dir = tempfile::tempdir().unwrap();
        let mut over = request(document(dir.path(), true));
        over.exposure_s = Some(0.01);
        over.gain_dn_per_electron = Some(0.02);
        over.laser_gain = Some(2.0);
        let settings = over.resolve().unwrap();
        assert_eq!(settings.exposure, Exposure::Fixed { exposure_s: 0.01 });
        assert_eq!(settings.gain_dn_per_electron, Some(0.02));
        assert_eq!(
            settings.laser_frame,
            Some(LaserFrame {
                exposure_s: 9e-5,
                gain: 2.0
            })
        );
    }

    #[test]
    fn a_laser_frame_is_added_only_with_its_exposure() {
        let dir = tempfile::tempdir().unwrap();
        let mut over = request(document(dir.path(), false));
        over.laser_gain = Some(4.0);
        assert!(
            over.resolve()
                .unwrap_err()
                .to_string()
                .contains("needs its exposure")
        );
        over.laser_exposure_s = Some(1e-4);
        assert_eq!(
            over.resolve().unwrap().laser_frame,
            Some(LaserFrame {
                exposure_s: 1e-4,
                gain: 4.0
            })
        );
        over.exposure_s = Some(-1.0);
        assert!(
            over.resolve()
                .unwrap_err()
                .to_string()
                .contains("must be positive")
        );
    }

    #[test]
    fn the_studios_blur_replaces_the_documents_and_off_removes_a_camera() {
        let dir = tempfile::tempdir().unwrap();
        let path = document(dir.path(), false);
        let mut doc: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        doc["blur"] = serde_json::json!({"a": {}, "b": {"floor_sigma_px": 0.5}});
        std::fs::write(&path, doc.to_string()).unwrap();
        assert_eq!(request(path.clone()).resolve().unwrap().blur.len(), 2);

        // As the studio sends it: "a" off, "b" with a new floor, "c" on with stated optics.
        let optics = serde_json::json!({
            "focus_distance_m": 0.3,
            "lens": {"f_number": 2.8, "focal_length_m": 0.0135},
            "sensor": {"pixel_pitch_m": 5.86e-6},
            "tilt_rad": [0.05, -0.01]
        });
        let mut over = request(path);
        over.blur = Some(
            serde_json::from_value(serde_json::json!({
                "b": {"floor_sigma_px": 1.5}, "c": {}
            }))
            .unwrap(),
        );
        over.optics = Some(serde_json::from_value(serde_json::json!({"c": optics})).unwrap());
        let settings = over.resolve().unwrap();
        assert_eq!(
            settings.blur.keys().collect::<Vec<_>>(),
            vec![&"b".to_string(), &"c".to_string()]
        );
        assert_eq!(settings.blur["b"].floor_sigma_px, 1.5);
        assert_eq!(settings.optics["c"].lens.f_number, 2.8);
        // The request as the shell receives it (camelCase, document shapes inside).
        let wire =
            serde_json::json!({"document": "/x.json", "blur": {"c": {}}, "optics": {"c": optics}});
        let parsed: PhotometricRequest = serde_json::from_value(wire).unwrap();
        assert!(parsed.blur.unwrap().contains_key("c"));
    }
}
