//! Blender's multilayer EXR as the backend writes it (ADR 0005): the Combined radiance, the
//! passes laser images are composited from, the object index.

use std::path::Path;

use crate::Result;

use super::LinearImage;

/// Read the `Combined` RGB pass of a Blender multilayer EXR (linear radiance): the sum over the
/// render's view layers. A render whose camera rays are split at a clear cover (P29 step 1d) has
/// two, the cover's refracted branch and its mirror branch (the veil), each with its own
/// `Combined`; any other render has one.
///
/// # Errors
///
/// [`Error::InvalidInput`](crate::Error::InvalidInput) if the file does not read, has no `Combined.{R,G,B}` channels, or
/// its view layers' `Combined` passes differ in size.
pub fn read_exr_combined(path: &Path) -> Result<LinearImage> {
    read_passes(path, &[("Combined".to_owned(), [1.0; 3])], |_| true)
}

/// Read a Blender multilayer EXR as the weighted sum of its light groups (`Combined_<group>`), each
/// weighted per channel, over the render's view layers as [`read_exr_combined`].
///
/// # Errors
///
/// [`Error::InvalidInput`](crate::Error::InvalidInput) if the file does not read, a group is
/// missing, or the passes differ in size.
pub fn read_exr_weighted(path: &Path, groups: &[(String, [f32; 3])]) -> Result<LinearImage> {
    let passes: Vec<_> = groups
        .iter()
        .map(|(group, weight)| (format!("Combined_{group}"), *weight))
        .collect();
    read_passes(path, &passes, |_| true)
}

/// A render's image in its two branches: what the cameras see directly and through a clear cover,
/// and the mirror image in the cover (black in a render without one). Their sum is
/// [`read_exr_combined`]'s image, or [`read_exr_weighted`]'s with `groups`.
///
/// # Errors
///
/// As those.
pub fn read_exr_branches(
    path: &Path,
    groups: Option<&[(String, [f32; 3])]>,
) -> Result<[LinearImage; 2]> {
    let passes: Vec<_> = match groups {
        None => vec![("Combined".to_owned(), [1.0; 3])],
        Some(groups) => groups
            .iter()
            .map(|(group, weight)| (format!("Combined_{group}"), *weight))
            .collect(),
    };
    let mirror = |prefix: &str| prefix.trim_end_matches('.').ends_with(MIRROR_LAYER);
    let seen = read_passes(path, &passes, |p| !mirror(p))?;
    let mut both = read_passes(path, &passes, |_| true)?;
    for (b, s) in both.rgb.iter_mut().zip(&seen.rgb) {
        *b = (*b - s).max(0.0);
    }
    Ok([seen, both])
}

/// The view layer of the covers' mirror branch (the Blender script's `materials.VEIL_LAYER`).
const MIRROR_LAYER: &str = "EtendueVeil";

/// The weighted sum of the RGB passes named in `passes`, over the view layers whose channel prefix
/// `layers` takes.
fn read_passes(
    path: &Path,
    passes: &[(String, [f32; 3])],
    layers: impl Fn(&str) -> bool,
) -> Result<LinearImage> {
    use exr::prelude::{ReadChannels, ReadLayers, read};
    let bad = |m: String| crate::Error::InvalidInput(format!("{}: {m}", path.display()));
    let image = read()
        .no_deep_data()
        .largest_resolution_level()
        .all_channels()
        .all_layers()
        .all_attributes()
        .from_file(path)
        .map_err(|e| bad(e.to_string()))?;
    let mut sum: Option<LinearImage> = None;
    for (pass, weight) in passes {
        let mut found = false;
        // A part per pass (Blender 5), or every pass of a view layer in one part.
        for layer in &image.layer_data {
            let (w, h) = (layer.size.width(), layer.size.height());
            for (c, name) in ["R", "G", "B"].into_iter().enumerate() {
                let suffix = format!("{pass}.{name}");
                for ch in &layer.channel_data.list {
                    let channel = ch.name.to_string();
                    if !channel.strip_suffix(&suffix).is_some_and(|prefix| {
                        (prefix.is_empty() || prefix.ends_with('.')) && layers(prefix)
                    }) {
                        continue;
                    }
                    found = true;
                    let total = sum.get_or_insert_with(|| LinearImage {
                        width: w as u32,
                        height: h as u32,
                        rgb: vec![0.0; 3 * w * h],
                    });
                    if (total.width, total.height) != (w as u32, h as u32) {
                        return Err(bad(format!(
                            "{pass} passes of {}×{} and {w}×{h}",
                            total.width, total.height
                        )));
                    }
                    let values = ch.sample_data.values_as_f32();
                    for (px, v) in total.rgb.as_chunks_mut::<3>().0.iter_mut().zip(values) {
                        px[c] += weight[c] * v;
                    }
                }
            }
        }
        if !found {
            return Err(bad(format!("no {pass}.R/G/B channels")));
        }
    }
    sum.ok_or_else(|| bad("no pass to read".into()))
}

/// The passes of a Blender multilayer EXR that laser images are composited
/// from (job v4), row-major, top row first. Blender 5 writes each pass as its
/// own part; channels are found by name in any part.
#[derive(Clone, Debug, PartialEq)]
pub struct RenderPasses {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `Depth.Z`: distance along the camera's +Z axis (planar depth, not
    /// along the ray; measured, ADR 0005), metres. Background is very large.
    pub depth: Vec<f32>,
    /// `Normal.{X,Y,Z}`: world-space surface normal, 3 per pixel, if written.
    pub normal: Option<Vec<f32>>,
    /// `Diffuse Color.{R,G,B}`: diffuse albedo, 3 per pixel, if written.
    pub albedo: Option<Vec<f32>>,
}

/// Read the Depth, Normal and Diffuse Color passes of a Blender multilayer
/// EXR (Normal and Diffuse Color only if present). The albedo adds the `EtendueAlbedo` AOV
/// when the render has one: the albedo of an enclosure's walls under final gather (P29).
///
/// # Errors
///
/// [`Error::InvalidInput`](crate::Error::InvalidInput) if the file does not read, has no `Depth.Z`
/// channel, or its passes differ in size.
pub fn read_exr_passes(path: &Path) -> Result<RenderPasses> {
    use exr::prelude::{ReadChannels, ReadLayers, read};
    let bad = |m: String| crate::Error::InvalidInput(format!("{}: {m}", path.display()));
    let image = read()
        .no_deep_data()
        .largest_resolution_level()
        .all_channels()
        .all_layers()
        .all_attributes()
        .from_file(path)
        .map_err(|e| bad(e.to_string()))?;
    let mut size = None;
    let mut channel = |pass: &str| -> Result<Option<Vec<f32>>> {
        for layer in &image.layer_data {
            let Some(ch) = layer.channel_data.list.iter().find(|ch| {
                let name = ch.name.to_string();
                name == pass || name.ends_with(&format!(".{pass}"))
            }) else {
                continue;
            };
            let dims = (layer.size.width() as u32, layer.size.height() as u32);
            if *size.get_or_insert(dims) != dims {
                return Err(bad(format!("pass {pass} is {dims:?}, not {size:?}")));
            }
            return Ok(Some(ch.sample_data.values_as_f32().collect()));
        }
        Ok(None)
    };
    let depth = channel("Depth.Z")?.ok_or_else(|| bad("no Depth.Z channel".into()))?;
    let mut triple = |names: [&str; 3]| -> Result<Option<Vec<f32>>> {
        let [a, b, c] = names.map(&mut channel);
        Ok(match (a?, b?, c?) {
            (Some(a), Some(b), Some(c)) => Some(
                a.iter()
                    .zip(&b)
                    .zip(&c)
                    .flat_map(|((a, b), c)| [*a, *b, *c])
                    .collect(),
            ),
            _ => None,
        })
    };
    let normal = triple(["Normal.X", "Normal.Y", "Normal.Z"])?;
    let mut albedo = triple(["Diffuse Color.R", "Diffuse Color.G", "Diffuse Color.B"])?;
    // An enclosure's walls under final gather emit and have no diffuse closure; the script
    // writes their albedo to this AOV, which is 0 wherever the Diffuse Color pass is not.
    if let (Some(albedo), Some(walls)) = (
        albedo.as_mut(),
        triple(["EtendueAlbedo.R", "EtendueAlbedo.G", "EtendueAlbedo.B"])?,
    ) {
        for (a, w) in albedo.iter_mut().zip(walls) {
            *a += w;
        }
    }
    let (width, height) = size.expect("the depth pass set the size");
    Ok(RenderPasses {
        width,
        height,
        depth,
        normal,
        albedo,
    })
}

/// The object-index pass (`Object Index`, formerly `IndexOB`) of a Blender multilayer EXR, row-major, top row first, with
/// its width and height: each pixel's object's pass index ([`crate::job::TARGET_PASS_INDEX`],
/// [`crate::job::ROBOT_PASS_INDEX`]; 0 where nothing is hit). The gate of P22a reads it.
///
/// # Errors
///
/// [`Error::InvalidInput`](crate::Error::InvalidInput) if the file does not read or has no object-index channel.
pub fn read_exr_index(path: &Path) -> Result<(u32, u32, Vec<f32>)> {
    use exr::prelude::{ReadChannels, ReadLayers, read};
    let bad = |m: String| crate::Error::InvalidInput(format!("{}: {m}", path.display()));
    let image = read()
        .no_deep_data()
        .largest_resolution_level()
        .all_channels()
        .all_layers()
        .all_attributes()
        .from_file(path)
        .map_err(|e| bad(e.to_string()))?;
    for layer in &image.layer_data {
        if let Some(ch) = layer.channel_data.list.iter().find(|ch| {
            let name = ch.name.to_string();
            // Blender 5 names it `Object Index.X`; older releases `IndexOB.X`.
            ["Object Index.X", "IndexOB.X"]
                .iter()
                .any(|pass| name == *pass || name.ends_with(&format!(".{pass}")))
        }) {
            let (w, h) = (layer.size.width() as u32, layer.size.height() as u32);
            return Ok((w, h, ch.sample_data.values_as_f32().collect()));
        }
    }
    Err(bad("no object-index channel".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_walls_albedo_aov_adds_to_the_diffuse_colour() {
        use exr::prelude::{
            AnyChannel, AnyChannels, Encoding, FlatSamples, Image, Layer, LayerAttributes,
            WritableImage,
        };
        // Two pixels: an object with a diffuse closure, and a wall under final gather (P29),
        // whose albedo only the AOV holds.
        let channel =
            |name: &str, values: [f32; 2]| AnyChannel::new(name, FlatSamples::F32(values.to_vec()));
        let mut channels = vec![channel("ViewLayer.Depth.Z", [1.0, 2.0])];
        for (c, values) in [("R", [0.5, 0.0]), ("G", [0.4, 0.0]), ("B", [0.3, 0.0])] {
            channels.push(channel(&format!("ViewLayer.Diffuse Color.{c}"), values));
            channels.push(channel(&format!("ViewLayer.EtendueAlbedo.{c}"), [0.0, 0.9]));
        }
        let layer = Layer::new(
            (2, 1),
            LayerAttributes::named(""),
            Encoding::FAST_LOSSLESS,
            AnyChannels::sort(channels.into()),
        );
        let path = std::env::temp_dir().join(format!("etendue-aov-{}.exr", std::process::id()));
        Image::from_layer(layer).write().to_file(&path).unwrap();
        let passes = read_exr_passes(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(passes.depth, vec![1.0, 2.0]);
        assert_eq!(passes.albedo.unwrap(), vec![0.5, 0.4, 0.3, 0.9, 0.9, 0.9]);
    }

    #[test]
    fn the_view_layers_combined_passes_are_summed() {
        use exr::prelude::{
            AnyChannel, AnyChannels, Encoding, FlatSamples, Image, Layer, LayerAttributes,
            WritableImage,
        };
        // The cover's refracted branch and its mirror branch (P29 step 1d), as two view layers.
        let channel =
            |name: &str, values: [f32; 2]| AnyChannel::new(name, FlatSamples::F32(values.to_vec()));
        let mut channels = vec![channel("ViewLayer.Depth.Z", [1.0, 2.0])];
        for (c, main, veil) in [
            ("R", [0.5, 0.25], [0.125, 0.0]),
            ("G", [0.5, 0.25], [0.25, 0.0]),
            ("B", [0.5, 0.25], [0.5, 0.0]),
        ] {
            channels.push(channel(&format!("ViewLayer.Combined.{c}"), main));
            channels.push(channel(&format!("EtendueVeil.Combined.{c}"), veil));
        }
        let layer = Layer::new(
            (2, 1),
            LayerAttributes::named(""),
            Encoding::FAST_LOSSLESS,
            AnyChannels::sort(channels.into()),
        );
        let path = std::env::temp_dir().join(format!("etendue-veil-{}.exr", std::process::id()));
        Image::from_layer(layer).write().to_file(&path).unwrap();
        let image = read_exr_combined(&path).unwrap();
        let [seen, mirrored] = read_exr_branches(&path, None).unwrap();
        assert_eq!(seen.rgb, vec![0.5, 0.5, 0.5, 0.25, 0.25, 0.25]);
        assert_eq!(mirrored.rgb, vec![0.125, 0.25, 0.5, 0.0, 0.0, 0.0]);
        std::fs::remove_file(&path).unwrap();
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(image.rgb, vec![0.625, 0.75, 1.0, 0.25, 0.25, 0.25]);
    }
}
