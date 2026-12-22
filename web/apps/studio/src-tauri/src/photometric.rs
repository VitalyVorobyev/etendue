//! A photometric render from the studio: the cell's photometric document
//! (`etendue station import` writes it) with the studio's exposure and gain.
//! The overrides replace the document's values; everything else (the sensor,
//! the readout, the blur) is the document's.

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{Result, bail};
use etendue_cli::load::Loaded;
use etendue_cli::render::photometric;
use etendue_scene::OpticsSpec;
use etendue_synth::photometry::{CameraBlur, Exposure, LaserFrame, Photometric};
use serde::Deserialize;

/// The document and what the studio sets over it.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhotometricRequest {
    /// The photometric document; none: a typical camera ([`typical`]).
    #[serde(default)]
    pub document: Option<PathBuf>,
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
    /// The document as read, with the overrides applied; none without a document.
    ///
    /// # Errors
    ///
    /// If the document does not read, or an override is not positive and finite.
    pub fn resolve(&self) -> Result<Option<Photometric>> {
        let Some(document) = &self.document else {
            return Ok(None);
        };
        self.over(photometric::read(document)?).map(Some)
    }

    /// [`typical`] for the `cameras` of `loaded` (all if empty), with the overrides applied.
    ///
    /// # Errors
    ///
    /// If an override is not positive and finite.
    pub fn resolve_typical(
        &self,
        loaded: &Loaded,
        cameras: &[String],
    ) -> Result<Option<Photometric>> {
        typical(loaded, cameras)?.map(|t| self.over(t)).transpose()
    }

    fn over(&self, mut settings: Photometric) -> Result<Photometric> {
        apply(&mut settings, self)?;
        Ok(settings)
    }
}

/// The photometry of a cell that states none, so that a pose renders without any set-up: a
/// typical machine-vision sensor of the cameras' pixel pitch (900 e⁻/µm² full well, 5 e⁻ read
/// noise, quantum efficiency 0.6), 520 nm, 8 bit, each camera exposed automatically between
/// 10 µs and 1 s. None when the cell does not say enough for an exposure to mean something: a
/// rendered camera without optics, cameras of different pixel pitches, or no light.
pub fn typical(loaded: &Loaded, cameras: &[String]) -> Result<Option<Photometric>> {
    // Lights that are all off give nothing to expose for.
    if loaded.scene.lights.iter().all(|l| l.power_w == 0.0) && loaded.scene.ambient.is_none() {
        return Ok(None);
    }
    let mut pitch: Option<f64> = None;
    let rendered = |id: &String| cameras.is_empty() || cameras.contains(id);
    let mut resolution = [0, 0];
    for c in loaded.scene.cameras.iter().filter(|c| rendered(&c.id)) {
        let Some(optics) = loaded.optics.get(&c.id) else {
            return Ok(None);
        };
        let p = optics.sensor.pixel_pitch_m;
        if pitch.is_some_and(|first| (first - p).abs() > 1e-12 * first) {
            return Ok(None);
        }
        pitch = Some(p);
        resolution = c.resolution;
    }
    let Some(pitch) = pitch else {
        return Ok(None);
    };
    Ok(Some(serde_json::from_value(serde_json::json!({
        "sensor": {
            "pixel_pitch_m": pitch,
            "resolution": resolution,
            "well_depth_e": (900.0 * (pitch * 1e6).powi(2)).round(),
            "read_noise_e": 5.0,
            "qe_curve": [[400.0, 0.6], [1000.0, 0.6]],
        },
        "wavelength_nm": 520.0,
        "exposure": {"type": "auto", "min_s": 1e-5, "max_s": 1.0},
        "bits": 8,
    }))?))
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
    use std::path::Path;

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
            document: Some(document),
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
            Some(photometric::read(&path).unwrap())
        );
    }

    #[test]
    fn the_overrides_replace_the_documents_values() {
        let dir = tempfile::tempdir().unwrap();
        let mut over = request(document(dir.path(), true));
        over.exposure_s = Some(0.01);
        over.gain_dn_per_electron = Some(0.02);
        over.laser_gain = Some(2.0);
        let settings = over.resolve().unwrap().unwrap();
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
            over.resolve().unwrap().unwrap().laser_frame,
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
        assert_eq!(
            request(path.clone()).resolve().unwrap().unwrap().blur.len(),
            2
        );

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
        let settings = over.resolve().unwrap().unwrap();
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

    /// A cell that says nothing of its photometry renders as a typical camera when its cameras
    /// have optics and it has light, and else as a picture.
    #[test]
    fn a_cell_without_a_document_takes_a_typical_camera_where_it_can() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../examples");
        let mut loaded =
            etendue_cli::load::load(&root.join("ringgrid_cover_ur5e/scene.json")).unwrap();
        let mut over = request(PathBuf::new());
        over.document = None;
        assert!(over.resolve().unwrap().is_none());
        loaded.optics.clear();
        assert!(over.resolve_typical(&loaded, &[]).unwrap().is_none());

        let optics: OpticsSpec = serde_json::from_value(serde_json::json!({
            "focus_distance_m": 0.3,
            "lens": {"f_number": 2.8, "focal_length_m": 0.0135},
            "sensor": {"pixel_pitch_m": 5.86e-6}
        }))
        .unwrap();
        let id = loaded.scene.cameras[0].id.clone();
        loaded.optics.insert(id.clone(), optics);
        let settings = over
            .resolve_typical(&loaded, std::slice::from_ref(&id))
            .unwrap()
            .unwrap();
        assert!(matches!(settings.exposure, Exposure::Auto { .. }));
        assert_eq!(settings.sensor.pixel_pitch_m, 5.86e-6);
        photometric::check(&loaded, &settings).unwrap();
        over.exposure_s = Some(0.01);
        let settings = over.resolve_typical(&loaded, &[id]).unwrap().unwrap();
        assert_eq!(settings.exposure, Exposure::Fixed { exposure_s: 0.01 });

        loaded.scene.lights.clear();
        loaded.scene.ambient = None;
        assert!(over.resolve_typical(&loaded, &[]).unwrap().is_none());
    }
}
