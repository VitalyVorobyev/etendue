//! `etendue render --backend blender` (ADR 0005): bake, choose each camera's
//! canonical pinhole (ADR 0004), write `job.json`, run Blender with the
//! embedded script, then resample every EXR through the camera's remap LUT
//! into `images/<camera>/<capture>.png`. A camera that images a laser also
//! gets `<capture>_laser.png`: the stripe composited in Rust from the
//! render's passes (etendue-synth `laser_render`, P7-7).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use etendue_scene::{BakedScenario, LaserSpec, SceneSpec};
use etendue_synth::images::{
    LinearImage, read_exr_passes, remap_image_box, write_png_raw, write_png_srgb,
};
use etendue_synth::job::{
    Device, JobMesh, LaserView, OutputKind, ROBOT_PASS_INDEX, RenderSettings, add_laser_views,
    build_job,
};
use etendue_synth::laser_render::{
    Beam, ShadowView, laser_image, laser_radiance_over_cover, laser_views,
};
use etendue_synth::photometry::Photometric;
use etendue_synth::sensor::SensorModel;
use etendue_synth::{CanonicalCamera, CanonicalSpec, PixelCentre, RemapLut, remap_lut};
use serde::Serialize;

use crate::load::Loaded;
use crate::progress::{Control, Stage};

mod blender;
mod blur;
mod films;
mod kept;
mod laser_cover;
pub mod photometric;

use blender::write_job;
pub use blender::{Blender, blender_path, run_blender};
pub use etendue_synth::job::EnclosureLight;

/// Pixel-centre convention of the Blender backend's LUTs. **Provisional**:
/// probe P4-2 measures it (ADR 0004).
pub const PIXEL_CENTRE: PixelCentre = PixelCentre::Integer;

/// Options of a render.
#[derive(Clone, Debug)]
pub struct RenderOptions {
    /// Output directory (`job.json`, `exr/`, `images/`). The defaults of the
    /// other fields are [`DEFAULT_SAMPLES`], [`DEFAULT_SEED`],
    /// [`DEFAULT_SUPERSAMPLE`], [`DEFAULT_EXPOSURE`] and [`DEFAULT_AMBIENT`]
    /// (the CLI's and the studio's).
    pub output: PathBuf,
    /// Cycles samples per canonical pixel.
    pub samples: u32,
    /// Cycles seed.
    pub seed: u32,
    /// Render on the CPU (bit-exact, P4-5) instead of the GPU.
    pub cpu: bool,
    /// Canonical pixels per camera pixel at the image centre.
    pub supersample: f64,
    /// Linear scale before sRGB encoding (without a sensor model).
    pub exposure: f32,
    /// Radiance of a uniform white environment (0 = scene lights only), overriding the scene's
    /// ambient light. `None`: a photometric render takes the scene's (none = 0), a picture
    /// render [`DEFAULT_AMBIENT`] (`RenderSettings::lit_by`).
    pub ambient: Option<f64>,
    /// Render only these cameras (all if empty).
    pub cameras: Vec<String>,
    /// Sensor model: images become raw mono PNGs at its bit depth. Without
    /// one, `exposure` and sRGB PNGs.
    pub sensor: Option<SensorModel>,
    /// A photometric sensor instead (P24c): the camera equation, the falloff
    /// and an exposure; it writes `photometric_report.json`.
    pub photometric: Option<Photometric>,
    /// Laser images: the fraction of the scene's light left on while the
    /// laser is ([`DEFAULT_LASER_AMBIENT`]). Not applied when the photometric
    /// document gives laser images their own exposure (`laser_frame`): the
    /// light is then left as it is.
    pub laser_ambient: f32,
    /// How a scene's enclosure is lit: by final gather (the default) or by brute-force path
    /// tracing, the reference (P29, G29.2).
    pub enclosure_light: EnclosureLight,
    /// Keep the render to make others from, and make this one from a kept one where it can be: the
    /// output directories of earlier renders of this kind. One that differs from this render only
    /// in its lights' power and colour, or in what follows Blender, is taken in its place. `None`:
    /// render, and write no light's part apart.
    pub reuse: Option<Reuse>,
}

/// How a render uses kept ones.
#[derive(Clone, Debug, Default)]
pub struct Reuse {
    /// Where to look, first match first.
    pub from: Vec<PathBuf>,
    /// Fail with [`NeedsBlender`] rather than start Blender.
    pub only: bool,
}

/// No kept render can be made into the one asked for ([`Reuse::only`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeedsBlender;

impl std::fmt::Display for NeedsBlender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("this change needs a new render")
    }
}

impl std::error::Error for NeedsBlender {}

/// Default Cycles samples per canonical pixel.
pub const DEFAULT_SAMPLES: u32 = 64;
/// Default Cycles seed.
pub const DEFAULT_SEED: u32 = 0;
/// Default canonical supersampling (P29 step 1d): at 2, the remap's box taps read nearly
/// independent canonical pixels, so the render's noise in an image is close to white (whiteness
/// 0.74–1.03, against 0.39–0.61 at 1) and its σ falls to 0.55–0.65×, for 2.5–3.6× the time
/// (`docs/measurements/g29_2_final_gather.md`).
pub const DEFAULT_SUPERSAMPLE: f64 = 2.0;
/// Default linear scale before sRGB encoding.
pub const DEFAULT_EXPOSURE: f32 = 1.0;
/// Default radiance of the uniform white environment of a picture (non-photometric) render.
pub const DEFAULT_AMBIENT: f64 = 1.0;
/// Default fraction of the scene's light in laser images.
pub const DEFAULT_LASER_AMBIENT: f32 = 0.1;

/// The job meshes of `loaded`'s robots and parts.
///
/// # Errors
///
/// If a mesh file is missing (robot meshes are built by
/// `tools/robot-assets/build.py`).
pub fn meshes(loaded: &Loaded) -> Result<Vec<JobMesh>> {
    let mut out = Vec::new();
    for (robot, (manifest, dir)) in loaded.scene.robots.iter().zip(&loaded.manifests) {
        for v in &manifest.visuals {
            let path = dir.join(&v.mesh);
            if !path.is_file() {
                bail!(
                    "robot `{}`: mesh {} is missing; build the robot assets \
                     (tools/robot-assets/build.py)",
                    robot.id,
                    path.display()
                );
            }
            out.push(JobMesh {
                id: format!("{}/{}", robot.id, v.link),
                frame: format!("{}/{}", robot.id, v.link),
                path: path.canonicalize()?.display().to_string(),
                pass_index: ROBOT_PASS_INDEX,
                reflectance: robot.reflectance,
            });
        }
    }
    for (i, part) in loaded.scene.parts.iter().enumerate() {
        let path = loaded.dir.join(&part.mesh);
        if !path.is_file() {
            bail!(
                "parts[{i}] `{}`: mesh {} is missing",
                part.id,
                path.display()
            );
        }
        out.push(JobMesh {
            id: part.id.clone(),
            frame: part.id.clone(),
            path: path.canonicalize()?.display().to_string(),
            pass_index: ROBOT_PASS_INDEX + 1 + i as u32,
            reflectance: part.reflectance,
        });
    }
    Ok(out)
}

/// What [`run`] rendered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RenderSummary {
    /// Images written under `images/<camera>/<capture>.png`.
    pub images: usize,
    /// Laser images written under `images/<camera>/<capture>_laser.png`.
    pub laser_images: usize,
    /// Cameras rendered.
    pub cameras: Vec<String>,
    /// Made from a kept render, without Blender ([`Reuse`]).
    pub reused: bool,
}

/// The lasers camera `camera` images: those linked to it, and those linked
/// to no camera (every camera images them).
fn imaged_by<'a>(scene: &'a SceneSpec, camera: &str) -> Vec<&'a LaserSpec> {
    scene
        .lasers
        .iter()
        .filter(|l| l.camera.as_deref().is_none_or(|c| c == camera))
        .collect()
}

/// Render every capture of `baked` with `blender` (ADR 0005): choose each
/// camera's canonical pinhole, write `job.json`, run Blender, then resample
/// every EXR through the camera's remap LUT into
/// `images/<camera>/<capture>.png`, and composite the laser images.
///
/// # Errors
///
/// If no camera is selected, a mesh is missing, Blender fails, a file cannot
/// be read or written, or the run is cancelled ([`Cancelled`](crate::progress::Cancelled)).
pub fn run(
    loaded: &Loaded,
    baked: &BakedScenario,
    blender: &Blender,
    args: &RenderOptions,
    ctl: &Control,
) -> Result<RenderSummary> {
    let scene: &SceneSpec = &loaded.scene;
    let selected: Vec<_> = scene
        .cameras
        .iter()
        .filter(|c| args.cameras.is_empty() || args.cameras.contains(&c.id))
        .collect();
    if selected.is_empty() {
        bail!("no camera to render");
    }
    etendue_synth::films::check(scene)?;
    if args.sensor.is_some() && args.photometric.is_some() {
        bail!("a sensor model and a photometric sensor exclude each other");
    }
    let spec = CanonicalSpec {
        supersample: args.supersample,
        ..CanonicalSpec::default()
    };
    // The blurred cameras first: their canonical renders cover a margin around the frame.
    let mut blurs = match &args.photometric {
        Some(settings) if !settings.blur.is_empty() => Some(blur::Blurs::new(
            scene,
            &loaded.optics,
            &loaded.prints,
            &selected,
            settings,
            Some(baked),
        )?),
        _ => None,
    };
    let mut canonical: Vec<(String, CanonicalCamera, RemapLut)> = Vec::new();
    for c in &selected {
        let (params, resolution) = blurs
            .as_ref()
            .and_then(|b| b.coverage(&c.id))
            .unwrap_or((&c.params, c.resolution));
        let cam = CanonicalCamera::cover(params, resolution, &spec, PIXEL_CENTRE)
            .with_context(|| format!("camera `{}`", c.id))?;
        let lut = remap_lut(&c.params, c.resolution, &cam)?;
        if let Some(b) = blurs.as_mut() {
            b.set_canonical(&c.id, &cam)?;
        }
        canonical.push((c.id.clone(), cam, lut));
    }

    let mut job = build_job(
        scene,
        baked,
        meshes(loaded)?,
        &loaded.prints,
        &canonical
            .iter()
            .map(|(id, cam, _)| (id.as_str(), cam))
            .collect::<Vec<_>>(),
        RenderSettings {
            samples: args.samples,
            seed: args.seed,
            device: if args.cpu { Device::Cpu } else { Device::Gpu },
            photometric: args.photometric.is_some(),
            enclosure_light: args.enclosure_light,
            // An enclosure's walls are baked with every light in them, so its light cannot be told
            // apart afterwards.
            light_groups: args.reuse.is_some() && scene.enclosures.is_empty(),
            ..RenderSettings::default()
        }
        .lit_by(scene, args.ambient),
    )?;

    // Laser images: every laser a rendered camera images, seen from its apex
    // for its shadows.
    let lasers: Vec<&LaserSpec> = scene
        .lasers
        .iter()
        .filter(|l| {
            canonical
                .iter()
                .any(|(c, _, _)| imaged_by(scene, c).iter().any(|x| x.id == l.id))
        })
        .collect();
    let views: Vec<LaserView> = lasers
        .iter()
        .flat_map(|l| laser_views(l, PIXEL_CENTRE))
        .collect();
    if !lasers.is_empty() {
        add_laser_views(&mut job, baked, &views)?;
    }

    let out = &args.output;
    let images = |o: &&etendue_synth::job::JobOutput| o.kind == OutputKind::Image;
    let n: usize = job
        .shots
        .iter()
        .map(|s| s.outputs.iter().filter(images).count())
        .sum();
    // The photometric sensors before the render: a bad document should not cost one.
    let mut photo = match &args.photometric {
        Some(settings) => {
            let per_camera: Vec<usize> = selected
                .iter()
                .map(|c| {
                    let mine = |o: &&etendue_synth::job::JobOutput| images(o) && o.camera == c.id;
                    job.shots
                        .iter()
                        .map(|s| s.outputs.iter().filter(mine).count())
                        .sum()
                })
                .collect();
            Some(photometric::Cameras::new(
                loaded,
                &selected,
                &per_camera,
                settings,
            )?)
        }
        None => None,
    };
    let frame_of = |name: &str| {
        baked
            .frames
            .iter()
            .position(|f| f == name)
            .ok_or_else(|| anyhow!("frame `{name}` is not in the baked scenario"))
    };
    // A blur that could reach past the margin (the targets, and anything behind them at its
    // farthest) should not cost a render either.
    if let Some(blurs) = &blurs {
        for shot in &job.shots {
            let sample = &baked.samples[shot.sample];
            for o in shot.outputs.iter().filter(images) {
                if let Some(camera) = blurs.get(&o.camera) {
                    let world_se3_camera = sample.world_se3_frame[frame_of(&o.camera)?];
                    camera
                        .check_reach(&blurs.surfaces(sample, &world_se3_camera, frame_of)?)
                        .with_context(|| format!("camera `{}`, {}", o.camera, shot.capture))?;
                }
            }
        }
    }
    let version = &blender.version;
    let taken = match &args.reuse {
        Some(reuse) => kept::take(&job, version, &reuse.from, out)?,
        None => None,
    };
    let reused = taken.is_some();
    let mix = if let Some(mix) = taken {
        write_job(&job, out)?;
        ctl.log(format!("{n} image(s) from a kept render, without Blender"));
        mix
    } else {
        if args.reuse.as_ref().is_some_and(|r| r.only) {
            return Err(NeedsBlender.into());
        }
        ctl.log(format!(
            "rendering {n} image(s) with Blender {}: {} shot(s) × {} camera(s), {} samples{}",
            blender.version,
            job.shots.len(),
            canonical.len(),
            args.samples,
            if views.is_empty() {
                String::new()
            } else {
                format!(", and {} laser view(s) per shot", views.len())
            }
        ));
        run_blender(&blender.exe, &job, out, ctl)?;
        if args.reuse.is_some() {
            kept::record(&job, version, out)?;
        }
        kept::Mix::default()
    };
    let renders = films::Images {
        scene,
        baked,
        job: &job,
        mix,
    };
    let taps = args.supersample.ceil() as u32;
    let lut_of = |camera: &str| {
        canonical
            .iter()
            .find(|(id, _, _)| id == camera)
            .map(|(_, cam, lut)| (cam, lut))
            .expect("outputs name job cameras")
    };
    // An automatic exposure reads every image of its camera first.
    if let Some(photo) = photo.as_mut().filter(|p| p.needs_survey()) {
        ctl.log("surveying the images for the automatic exposures".to_owned());
        for shot in &job.shots {
            let sample = &baked.samples[shot.sample];
            for o in shot.outputs.iter().filter(images) {
                ctl.check()?;
                let (cam, lut) = lut_of(&o.camera);
                let render = renders.read(&out.join(&o.path), &o.camera, cam, sample)?;
                photo.survey(&o.camera, remap_image_box(&render, lut, taps))?;
            }
        }
        photo.resolve();
    }

    // A laser frame of its own exposure sees the scene's light as it is.
    let laser_ambient = match &photo {
        Some(p) if p.has_laser_frame() => 1.0,
        _ => args.laser_ambient,
    };
    let sensor = args.sensor.as_ref();
    let mut write = |image: LinearImage, camera: &str, laser: bool, png: &Path, frame: u64| {
        // Temporal noise per image: the frame counter is unique within the job.
        match (&mut photo, sensor) {
            (Some(photo), _) => write_png_raw(&photo.expose(camera, image, laser, frame)?, png)?,
            (None, Some(model)) => {
                let raw = model.expose(&image.rgb, image.width, image.height, frame)?;
                write_png_raw(&raw, png)?;
            }
            (None, None) => write_png_srgb(&image, args.exposure, png)?,
        }
        anyhow::Ok(())
    };
    let covers = if lasers.is_empty() {
        None
    } else {
        laser_cover::SceneCovers::new(scene, &job)?
    };
    let (mut frame, mut done, mut laser_images) = (0u64, 0usize, 0usize);
    for shot in &job.shots {
        let sample = &baked.samples[shot.sample];
        // The lasers at this shot, each stopped by what its views see.
        let mut beams = Vec::with_capacity(lasers.len());
        for laser in &lasers {
            let world_se3_laser = sample.world_se3_frame[frame_of(&laser.id)?];
            let shadows = views
                .iter()
                .filter(|v| v.laser == laser.id)
                .map(|v| {
                    let passes = read_exr_passes(&out.join(v.path(&shot.capture)))?;
                    Ok(ShadowView::new(v, &world_se3_laser, &passes)?)
                })
                .collect::<Result<Vec<_>>>()?;
            beams.push((
                laser.id.as_str(),
                Beam::new(laser, &world_se3_laser, shadows)?,
            ));
        }
        for o in shot.outputs.iter().filter(images) {
            ctl.check()?;
            let (cam, lut) = lut_of(&o.camera);
            let exr = out.join(&o.path);
            let render = renders.read(&exr, &o.camera, cam, sample)?;
            // A blurred camera: its depth, and the flat targets in its frame.
            let blurred = match blurs.as_ref().and_then(|b| Some((b, b.get(&o.camera)?))) {
                Some((blurs, camera)) => {
                    let world_se3_camera = sample.world_se3_frame[frame_of(&o.camera)?];
                    let surfaces = blurs.surfaces(sample, &world_se3_camera, frame_of)?;
                    Some((camera, read_exr_passes(&exr)?, surfaces))
                }
                None => None,
            };
            let resample = |image: &LinearImage| match &blurred {
                Some((camera, passes, surfaces)) => camera.apply(image, passes, taps, surfaces),
                // Box-filter the supersampled render over each pixel (validated by G4.1).
                None => Ok(remap_image_box(image, lut, taps)),
            };
            let image = resample(&render)?;
            write(
                image,
                &o.camera,
                false,
                &out.join(format!("images/{}/{}.png", o.camera, shot.capture)),
                frame,
            )?;
            frame += 1;
            let mine: Vec<&str> = imaged_by(scene, &o.camera)
                .iter()
                .map(|l| l.id.as_str())
                .collect();
            if !mine.is_empty() {
                let passes = read_exr_passes(&exr)?;
                let world_se3_camera = sample.world_se3_frame[frame_of(&o.camera)?];
                let lit: Vec<&Beam> = beams
                    .iter()
                    .filter(|(id, _)| mine.contains(id))
                    .map(|(_, b)| b)
                    .collect();
                let covers = covers
                    .as_ref()
                    .map(|c| c.at(|frame| Ok(sample.world_se3_frame[frame_of(frame)?])))
                    .transpose()?;
                let mut radiance = laser_radiance_over_cover(
                    cam,
                    &world_se3_camera,
                    &passes,
                    &lit,
                    covers.as_ref(),
                )?;
                // The scattered line is unpolarised: the camera's film passes its mean.
                let passed = selected
                    .iter()
                    .find(|c| c.id == o.camera)
                    .map_or(1.0, |c| etendue_synth::films::camera_transmittance(c));
                radiance.rgb.iter_mut().for_each(|v| *v *= passed as f32);
                let image = resample(&laser_image(&render, &radiance, laser_ambient))?;
                write(
                    image,
                    &o.camera,
                    true,
                    &out.join(format!("images/{}/{}_laser.png", o.camera, shot.capture)),
                    frame,
                )?;
                frame += 1;
                laser_images += 1;
            }
            done += 1;
            ctl.step(Stage::Resample, done, n);
        }
    }
    if let Some(photo) = &photo {
        photo.write_report(out)?;
        ctl.log(format!("wrote {}", out.join(photometric::REPORT).display()));
    }
    ctl.log(format!(
        "wrote {n} image(s){} under {}",
        if laser_images > 0 {
            format!(" and {laser_images} laser image(s)")
        } else {
            String::new()
        },
        out.join("images").display()
    ));
    Ok(RenderSummary {
        images: n,
        laser_images,
        cameras: canonical.into_iter().map(|(id, _, _)| id).collect(),
        reused,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Laser images are per-camera sequential exposures: a camera's laser image holds the laser
    /// paired with it (`LaserSpec::camera`) and no other; a laser paired with no camera (a
    /// single-camera head's, or one laser every camera images) is in every camera's.
    #[test]
    fn a_camera_images_its_own_laser_only() {
        let laser = |id: &str, camera: Option<&str>| -> LaserSpec {
            serde_json::from_value(serde_json::json!({
                "id": id, "parent": "world",
                "parent_se3_self": {"rotation": [0.0, 0.0, 0.0, 1.0], "translation": [0.0, 0.0, 0.0]},
                "camera": camera,
                "fan_half_angle": 0.4, "fan_length": 0.3, "wavelength_nm": 405.0,
                "beam_waist_m": 1e-4
            }))
            .unwrap()
        };
        let mut scene = SceneSpec::new();
        scene.lasers = (0..6)
            .map(|i| laser(&format!("laser{i}"), Some(&format!("cam{i}"))))
            .collect();
        for i in 0..6 {
            let mine = imaged_by(&scene, &format!("cam{i}"));
            assert_eq!(mine.len(), 1);
            assert_eq!(mine[0].id, format!("laser{i}"));
        }
        // A camera no laser is paired with has no laser image.
        assert!(imaged_by(&scene, "cam6").is_empty());
        // An unpaired laser (a head's) is in every camera's.
        scene.lasers = vec![laser("head", None)];
        assert_eq!(imaged_by(&scene, "cam0").len(), 1);
        assert_eq!(imaged_by(&scene, "cam3").len(), 1);
    }

    #[test]
    fn the_ground_truth_uses_the_renders_pixel_centres() {
        assert_eq!(
            etendue_synth::dataset::EmitOptions::STANDARD.pixel_centre,
            PIXEL_CENTRE
        );
    }
}
