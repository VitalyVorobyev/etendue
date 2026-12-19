//! Images of the native render path (feature `images`): ingest of the
//! Blender backend's multilayer EXR, resampling onto the calibrated camera
//! through the remap LUT, and PNG output (ADR 0004, ADR 0005).
//!
//! Sampling follows the LUT's [`PixelCentre`]: canonical pixel `x` (column
//! index) sits at canonical coordinate `x + offset`. The canonical image is
//! the renderer's raster, top row first.

use std::io::BufWriter;
use std::path::Path;

use crate::remap::{PixelCentre, RemapLut};
use crate::{Error, Result};

/// A linear-radiance RGB image, row-major, top row first.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `3 · width · height` values, `[r, g, b]` per pixel.
    pub rgb: Vec<f32>,
}

impl LinearImage {
    /// A black image.
    #[must_use]
    pub fn black(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            rgb: vec![0.0; 3 * width as usize * height as usize],
        }
    }

    fn px(&self, x: i64, y: i64) -> [f32; 3] {
        let x = x.clamp(0, i64::from(self.width) - 1) as usize;
        let y = y.clamp(0, i64::from(self.height) - 1) as usize;
        let k = 3 * (y * self.width as usize + x);
        [self.rgb[k], self.rgb[k + 1], self.rgb[k + 2]]
    }

    /// Bilinear sample at pixel-index coordinates (`(0, 0)` = centre of the
    /// top-left pixel), clamped to the edge.
    #[must_use]
    pub fn bilinear(&self, x: f64, y: f64) -> [f32; 3] {
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = ((x - x0) as f32, (y - y0) as f32);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let [a, b, c, d] = [
            self.px(x0, y0),
            self.px(x0 + 1, y0),
            self.px(x0, y0 + 1),
            self.px(x0 + 1, y0 + 1),
        ];
        std::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * fx;
            let bottom = c[i] + (d[i] - c[i]) * fx;
            top + (bottom - top) * fy
        })
    }
}

/// Read the `Combined` RGB pass of a Blender multilayer EXR (linear radiance).
///
/// # Errors
///
/// [`Error::InvalidInput`] if the file does not read or has no
/// `Combined.{R,G,B}` channels.
pub fn read_exr_combined(path: &Path) -> Result<LinearImage> {
    use exr::prelude::{AnyChannel, FlatSamples, ReadChannels, ReadLayers, read};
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
        let find = |c: &str| {
            layer.channel_data.list.iter().find(|ch| {
                let name = ch.name.to_string();
                name == format!("Combined.{c}") || name.ends_with(&format!(".Combined.{c}"))
            })
        };
        let (Some(r), Some(g), Some(b)) = (find("R"), find("G"), find("B")) else {
            continue;
        };
        let (w, h) = (layer.size.width(), layer.size.height());
        let values =
            |ch: &AnyChannel<FlatSamples>| -> Vec<f32> { ch.sample_data.values_as_f32().collect() };
        let (r, g, b) = (values(r), values(g), values(b));
        let mut rgb = Vec::with_capacity(3 * w * h);
        for i in 0..w * h {
            rgb.extend_from_slice(&[r[i], g[i], b[i]]);
        }
        return Ok(LinearImage {
            width: w as u32,
            height: h as u32,
            rgb,
        });
    }
    Err(bad("no Combined.R/G/B channels".into()))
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
/// [`Error::InvalidInput`] if the file does not read, has no `Depth.Z`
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
/// [`Error::InvalidInput`] if the file does not read or has no object-index channel.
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

/// Resample a canonical render onto the calibrated camera: output pixel
/// `(i, j)` samples `canonical` bilinearly at the LUT entry. Pixels without
/// an entry (`NaN`) are black.
#[must_use]
pub fn remap_image(canonical: &LinearImage, lut: &RemapLut) -> LinearImage {
    let off = match lut.pixel_centre {
        PixelCentre::Integer => 0.0,
        PixelCentre::Half => 0.5,
    };
    let mut out = LinearImage::black(lut.width, lut.height);
    for (k, uv) in lut.data.chunks_exact(2).enumerate() {
        let (u, v) = (f64::from(uv[0]), f64::from(uv[1]));
        if u.is_finite() && v.is_finite() {
            out.rgb[3 * k..3 * k + 3].copy_from_slice(&canonical.bilinear(u - off, v - off));
        }
    }
    out
}

/// Resample like [`remap_image`], but average `taps × taps` bilinear samples
/// over each output pixel's footprint in the canonical image — a box filter,
/// so a supersampled canonical render is integrated over the pixel instead of
/// point-sampled (which aliases). The footprint is the parallelogram spanned
/// by the LUT's own finite differences (central inside, one-sided at the
/// borders); no camera model is evaluated. `taps = 1` is [`remap_image`].
#[must_use]
pub fn remap_image_box(canonical: &LinearImage, lut: &RemapLut, taps: u32) -> LinearImage {
    if taps <= 1 {
        return remap_image(canonical, lut);
    }
    let off = match lut.pixel_centre {
        PixelCentre::Integer => 0.0,
        PixelCentre::Half => 0.5,
    };
    let (w, h) = (lut.width as usize, lut.height as usize);
    let n = taps as usize;
    let weights: Vec<f64> = (0..n).map(|t| (t as f64 + 0.5) / n as f64 - 0.5).collect();
    let mut out = LinearImage::black(lut.width, lut.height);
    for j in 0..h {
        for i in 0..w {
            let Some((c, du, dv)) = footprint(lut, i, j) else {
                continue;
            };
            let mut acc = [0.0_f32; 3];
            for &b in &weights {
                for &a in &weights {
                    let x = c[0] + a * du[0] + b * dv[0] - off;
                    let y = c[1] + a * du[1] + b * dv[1] - off;
                    let p = canonical.bilinear(x, y);
                    for (a, v) in acc.iter_mut().zip(p) {
                        *a += v;
                    }
                }
            }
            let norm = (n * n) as f32;
            let k = 3 * (j * w + i);
            for (o, a) in out.rgb[k..k + 3].iter_mut().zip(acc) {
                *o = a / norm;
            }
        }
    }
    out
}

/// Output pixel `(i, j)`'s centre in the canonical image and its footprint's edges there: the
/// LUT entry and its finite differences along the rows and the columns (central inside,
/// one-sided at the borders; a non-finite difference is zero). `None` without an entry.
pub(crate) fn footprint(
    lut: &RemapLut,
    i: usize,
    j: usize,
) -> Option<([f64; 2], [f64; 2], [f64; 2])> {
    let (w, h) = (lut.width as usize, lut.height as usize);
    let at = |i: usize, j: usize| -> [f64; 2] {
        let k = 2 * (j * w + i);
        [f64::from(lut.data[k]), f64::from(lut.data[k + 1])]
    };
    let diff = |a: [f64; 2], b: [f64; 2], d: f64| [(b[0] - a[0]) / d, (b[1] - a[1]) / d];
    let c = at(i, j);
    if !(c[0].is_finite() && c[1].is_finite()) {
        return None;
    }
    let (i0, i1) = (i.saturating_sub(1), (i + 1).min(w - 1));
    let (j0, j1) = (j.saturating_sub(1), (j + 1).min(h - 1));
    let du = diff(at(i0, j), at(i1, j), (i1 - i0).max(1) as f64);
    let dv = diff(at(i, j0), at(i, j1), (j1 - j0).max(1) as f64);
    let finite = |d: [f64; 2]| {
        if d.iter().all(|x| x.is_finite()) {
            d
        } else {
            [0.0; 2]
        }
    };
    Some((c, finite(du), finite(dv)))
}

/// The sRGB transfer function (IEC 61966-2-1) of a linear value in `[0, 1]`.
#[must_use]
pub fn srgb_encode(linear: f32) -> f32 {
    let x = linear.clamp(0.0, 1.0);
    if x <= 0.003_130_8 {
        12.92 * x
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

/// Write `image × exposure` as an 8-bit sRGB PNG. A placeholder for the P4-6
/// sensor model (gain, noise, quantisation), which replaces it.
///
/// # Errors
///
/// [`Error::InvalidInput`] if the file cannot be written.
pub fn write_png_srgb(image: &LinearImage, exposure: f32, path: &Path) -> Result<()> {
    let bad = |m: String| Error::InvalidInput(format!("{}: {m}", path.display()));
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| bad(e.to_string()))?;
    }
    let file = std::fs::File::create(path).map_err(|e| bad(e.to_string()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), image.width, image.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let bytes: Vec<u8> = image
        .rgb
        .iter()
        .map(|&v| (srgb_encode(v * exposure) * 255.0 + 0.5) as u8)
        .collect();
    let mut writer = encoder.write_header().map_err(|e| bad(e.to_string()))?;
    writer
        .write_image_data(&bytes)
        .map_err(|e| bad(e.to_string()))
}

/// Write a sensor image as a grayscale PNG: 8-bit for ≤ 8-bit sensors, otherwise 16-bit,
/// with the values left-aligned in either (`dn << (8 − bits)` or `dn << (16 − bits)`, the
/// PNG convention for data below the file's depth, so a 6-bit image uses the full 8-bit
/// range and a 12-bit one the full 16-bit range). The true bit depth is the sensor model's
/// `bits` (the `png` crate writes no `sBIT` chunk).
///
/// # Errors
///
/// [`Error::InvalidInput`] if the file cannot be written.
pub fn write_png_raw(image: &crate::sensor::RawImage, path: &Path) -> Result<()> {
    let bad = |m: String| Error::InvalidInput(format!("{}: {m}", path.display()));
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| bad(e.to_string()))?;
    }
    let file = std::fs::File::create(path).map_err(|e| bad(e.to_string()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), image.width, image.height);
    encoder.set_color(png::ColorType::Grayscale);
    let bytes: Vec<u8> = if image.bits <= 8 {
        encoder.set_depth(png::BitDepth::Eight);
        let shift = 8 - image.bits;
        image.dn.iter().map(|&v| (v << shift) as u8).collect()
    } else {
        encoder.set_depth(png::BitDepth::Sixteen);
        let shift = 16 - image.bits;
        image
            .dn
            .iter()
            .flat_map(|&v| (v << shift).to_be_bytes())
            .collect()
    };
    let mut writer = encoder.write_header().map_err(|e| bad(e.to_string()))?;
    writer
        .write_image_data(&bytes)
        .map_err(|e| bad(e.to_string()))
}

/// Read a grayscale PNG as [`write_png_raw`] writes it: an 8-bit file gives
/// `bits = 8`, a 16-bit file `bits = 16`, with the values as stored (still
/// left-aligned, since PNG does not record the sensor's bit depth).
///
/// # Errors
///
/// [`Error::InvalidInput`] if the file does not read or is not an 8- or
/// 16-bit grayscale PNG.
pub fn read_png_raw(path: &Path) -> Result<crate::sensor::RawImage> {
    let bad = |m: String| Error::InvalidInput(format!("{}: {m}", path.display()));
    let file = std::fs::File::open(path).map_err(|e| bad(e.to_string()))?;
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .map_err(|e| bad(e.to_string()))?;
    let (color, depth) = reader.output_color_type();
    if color != png::ColorType::Grayscale {
        return Err(bad(format!("{color:?} PNG, expected grayscale")));
    }
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| bad("image too large".into()))?;
    let mut buf = vec![0; size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| bad(e.to_string()))?;
    let bytes = &buf[..info.buffer_size()];
    let (bits, dn) = match depth {
        png::BitDepth::Eight => (8, bytes.iter().map(|&v| u16::from(v)).collect()),
        png::BitDepth::Sixteen => (
            16,
            bytes
                .chunks_exact(2)
                .map(|b| u16::from_be_bytes([b[0], b[1]]))
                .collect(),
        ),
        other => return Err(bad(format!("{other:?}-bit PNG, expected 8 or 16"))),
    };
    Ok(crate::sensor::RawImage {
        width: info.width,
        height: info.height,
        bits,
        dn,
    })
}

/// The inverse of [`srgb_encode`]: an sRGB-encoded value in `[0, 1]` to linear.
#[must_use]
pub fn srgb_decode(encoded: f32) -> f32 {
    let x = encoded.clamp(0.0, 1.0);
    if x <= 0.040_45 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

/// An 8-bit single-channel image, row-major.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gray8 {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width × height` values.
    pub data: Vec<u8>,
}

/// Read a PNG as 8-bit luminance for a corner detector. A grayscale file
/// ([`write_png_raw`]) gives its values, 16-bit rounded to 8; an RGB or RGBA
/// file ([`write_png_srgb`]) gives its **linear** luminance (sRGB decoded,
/// Rec. 709 weights), since detectors are closer to the truth on linear input
/// (G4.2).
///
/// # Errors
///
/// [`Error::InvalidInput`] if the file does not read or has another layout.
pub fn read_png_luma8(path: &Path) -> Result<Gray8> {
    let bad = |m: String| Error::InvalidInput(format!("{}: {m}", path.display()));
    let file = std::fs::File::open(path).map_err(|e| bad(e.to_string()))?;
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .map_err(|e| bad(e.to_string()))?;
    let (color, depth) = reader.output_color_type();
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| bad("image too large".into()))?;
    let mut buf = vec![0; size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| bad(e.to_string()))?;
    let bytes = &buf[..info.buffer_size()];
    let data: Vec<u8> = match (color, depth) {
        (png::ColorType::Grayscale, png::BitDepth::Eight) => bytes.to_vec(),
        (png::ColorType::Grayscale, png::BitDepth::Sixteen) => bytes
            .chunks_exact(2)
            .map(|b| ((u32::from(u16::from_be_bytes([b[0], b[1]])) + 128) >> 8).min(255) as u8)
            .collect(),
        (png::ColorType::Rgb | png::ColorType::Rgba, png::BitDepth::Eight) => {
            let channels = if color == png::ColorType::Rgb { 3 } else { 4 };
            bytes
                .chunks_exact(channels)
                .map(|p| {
                    let [r, g, b] = [p[0], p[1], p[2]].map(|v| srgb_decode(f32::from(v) / 255.0));
                    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                    (y * 255.0 + 0.5) as u8
                })
                .collect()
        }
        other => {
            return Err(bad(format!(
                "{other:?} PNG, expected grayscale or 8-bit RGB"
            )));
        }
    };
    Ok(Gray8 {
        width: info.width,
        height: info.height,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sensor::RawImage;

    #[test]
    fn raw_png_round_trips() {
        let dir = std::env::temp_dir().join(format!("etendue-png-{}", std::process::id()));
        for bits in [6, 8, 12, 16] {
            let image = RawImage {
                width: 5,
                height: 3,
                bits,
                dn: (0..15_u32)
                    .map(|i| ((i * 4999) % (1 << bits)) as u16)
                    .collect(),
            };
            let path = dir.join(format!("raw{bits}.png"));
            write_png_raw(&image, &path).unwrap();
            let back = read_png_raw(&path).unwrap();
            assert_eq!((back.width, back.height), (5, 3));
            // Left-aligned in the file's 8 or 16 bits.
            let depth = if bits <= 8 { 8 } else { 16 };
            assert_eq!(back.bits, depth);
            let shifted: Vec<u16> = image.dn.iter().map(|v| v << (depth - bits)).collect();
            assert_eq!(back.dn, shifted);
            // As luminance: 16-bit rounds to 8.
            let luma = read_png_luma8(&path).unwrap();
            let expect: Vec<u8> = shifted
                .iter()
                .map(|&v| match depth {
                    8 => v as u8,
                    _ => ((u32::from(v) + 128) >> 8).min(255) as u8,
                })
                .collect();
            assert_eq!(luma.data, expect);
        }
        let rgb = dir.join("rgb.png");
        let mut image = LinearImage::black(2, 1);
        image.rgb = vec![0.0, 0.0, 0.0, 0.5, 0.5, 0.5];
        write_png_srgb(&image, 1.0, &rgb).unwrap();
        assert!(read_png_raw(&rgb).is_err());
        // RGB reads back as linear luminance.
        let luma = read_png_luma8(&rgb).unwrap();
        assert_eq!(luma.data[0], 0);
        assert!(
            (i32::from(luma.data[1]) - 128).abs() <= 1,
            "{:?}",
            luma.data
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn srgb_decode_inverts_encode() {
        for i in 0..=100 {
            let x = i as f32 / 100.0;
            assert!((srgb_decode(srgb_encode(x)) - x).abs() < 1e-5, "{x}");
        }
    }

    fn gradient(w: u32, h: u32) -> LinearImage {
        let mut img = LinearImage::black(w, h);
        for y in 0..h {
            for x in 0..w {
                let k = 3 * (y * w + x) as usize;
                img.rgb[k] = x as f32;
                img.rgb[k + 1] = y as f32;
            }
        }
        img
    }

    #[test]
    fn bilinear_interpolates_and_clamps() {
        let img = gradient(4, 3);
        assert_eq!(img.bilinear(1.5, 0.25), [1.5, 0.25, 0.0]);
        assert_eq!(img.bilinear(-3.0, 9.0), [0.0, 2.0, 0.0]);
    }

    #[test]
    fn remap_follows_the_lut_and_its_convention() {
        let img = gradient(4, 3);
        // Two output pixels: one samples canonical (2, 1), the other has no entry.
        let lut = RemapLut {
            width: 2,
            height: 1,
            pixel_centre: PixelCentre::Half,
            data: vec![2.5, 1.5, f32::NAN, f32::NAN],
        };
        let out = remap_image(&img, &lut);
        assert_eq!(&out.rgb[0..3], &[2.0, 1.0, 0.0]);
        assert_eq!(&out.rgb[3..6], &[0.0, 0.0, 0.0]);
        let lut = RemapLut {
            pixel_centre: PixelCentre::Integer,
            data: vec![2.0, 1.0, 0.0, 0.0],
            ..lut
        };
        assert_eq!(&remap_image(&img, &lut).rgb[0..3], &[2.0, 1.0, 0.0]);
    }

    #[test]
    fn box_resampling_integrates_the_footprint() {
        // A 1-D step at canonical x = 2 (values 0 | 1), identity LUT scaled 4×:
        // output pixel i covers canonical [4i − 2, 4i + 2) around 4i.
        let mut canonical = LinearImage::black(16, 1);
        for x in 8..16 {
            canonical.rgb[3 * x] = 1.0;
        }
        let lut = RemapLut {
            width: 4,
            height: 1,
            pixel_centre: PixelCentre::Integer,
            data: (0..4).flat_map(|i| [4.0 * i as f32 + 0.0, 0.0]).collect(),
        };
        let point = remap_image(&canonical, &lut);
        let area = remap_image_box(&canonical, &lut, 4);
        // Pixel 2 is centred on canonical 8, the first bright column: a point
        // sample reads 1; its footprint [6, 10) straddles the step at 7.5, so the
        // box average is ≈ ½ (taps at 6.5, 7.5, 8.5, 9.5 → 0, ½, 1, 1).
        assert_eq!(point.rgb[6], 1.0);
        assert!((area.rgb[6] - 0.625).abs() < 1e-6, "{}", area.rgb[6]);
        assert_eq!(area.rgb[0], 0.0);
        assert_eq!(area.rgb[9], 1.0);
        assert_eq!(remap_image_box(&canonical, &lut, 1), point);
    }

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
    fn srgb_endpoints() {
        assert_eq!(srgb_encode(0.0), 0.0);
        assert!((srgb_encode(1.0) - 1.0).abs() < 1e-6);
        assert!((srgb_encode(0.5) - 0.735_356_7).abs() < 1e-5);
        assert_eq!(srgb_encode(-1.0), 0.0);
    }
}
