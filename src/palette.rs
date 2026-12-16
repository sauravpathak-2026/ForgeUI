//! Local wallpaper palettes. The six paint chips run from shadow to highlight.
use image::{DynamicImage, GenericImageView};

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Palette {
    pub swatches: [u32; 6],
    pub accent: u32,
    pub surface: u32,
    pub ink: u32,
    pub muted: u32,
}

// Relative luminance of packed sRGB, linearizing each component before weighting.
fn luminance(c: u32) -> f32 {
    fn linear(v: u32) -> f32 {
        let s = (v & 255) as f32 / 255.;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * linear(c >> 16) + 0.7152 * linear(c >> 8) + 0.0722 * linear(c)
}

/// Prefer soft whites and blacks, falling back to pure black/white around
/// mid-tones to maintain a contrast ratio of at least 4.5 against a solid fill.
pub fn readable(bg: u32) -> u32 {
    let base = luminance(bg) + 0.05;
    let (soft, hard) = if base * base < 0.05 * 1.05 {
        (0xfffbf7, 0xffffff)
    } else {
        (0x0d1015, 0)
    };
    let text = luminance(soft) + 0.05;
    if base.max(text) >= 4.5 * base.min(text) {
        soft
    } else {
        hard
    }
}

type Rgb = [f32; 3];
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn pack(rgb: Rgb) -> u32 {
    let [r, g, b] = rgb.map(|v| (v.clamp(0., 1.) * 255.).round() as u32);
    (r << 16) | (g << 8) | b
}

// Move through black, the chosen hue, then white, preserving hue while
// guaranteeing separation even for nearly uniform photos and pure primaries.
fn tone(hue: Rgb, saturation: f32, target: f32) -> u32 {
    let color = mix([0.5; 3], hue, saturation);
    let (mut lo, mut hi) = if luminance(pack(color)) > target {
        ([0.; 3], color)
    } else {
        (color, [1.; 3])
    };
    for _ in 0..9 {
        let mid = mix(lo, hi, 0.5);
        if luminance(pack(mid)) < target {
            lo = mid
        } else {
            hi = mid
        }
    }
    pack(hi)
}

struct Sample {
    hue: Rgb,
    chroma: f32,
    light: f32,
    weight: f32,
}

fn samples(im: &DynamicImage) -> Vec<Sample> {
    // Stratify a bounded number of pixels. Deterministic jitter avoids sampling
    // the same column of a repeated pattern, regardless of the image dimensions.
    let (w, h) = im.dimensions();
    let (nx, ny) = (w.min(112), h.min(96));
    let mut bins = [[0u32; 4]; 512];
    let mut state = 7829u32;
    let mut coord = |i: u32, n: u32, size: u32| {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (((i as u64 * 65536 + (state >> 16) as u64) * size as u64) / (n as u64 * 65536)) as u32
    };
    for y in 0..ny {
        for x in 0..nx {
            let [r, g, b, a] = im
                .get_pixel(coord(x, nx, w), coord(y, ny, h))
                .0
                .map(u32::from);
            let key = ((r >> 5) << 6) | ((g >> 5) << 3) | (b >> 5);
            let sum = &mut bins[key as usize];
            sum[0] += r * a;
            sum[1] += g * a;
            sum[2] += b * a;
            sum[3] += a;
        }
    }
    let total = bins.iter().map(|s| s[3]).sum::<u32>();
    bins.into_iter()
        .filter(|s| s[3] > 0 && s[3] >= total.div_ceil(1000))
        .map(|[r, g, b, count]| {
            let rgb = [r, g, b].map(|v| v as f32 / (count as f32 * 255.));
            let low = rgb.into_iter().fold(1f32, f32::min);
            let chroma = rgb.into_iter().fold(0f32, f32::max) - low;
            let hue = rgb.map(|v| (v - low) / chroma.max(0.001));
            let light = luminance(pack(rgb)).sqrt();
            let weight = (count as f32 / total as f32).sqrt().sqrt();
            Sample {
                hue,
                chroma,
                light,
                weight,
            }
        })
        .collect()
}

pub fn extract(image: &DynamicImage) -> Palette {
    let colors = samples(image);
    let select =
        |score: &dyn Fn(&Sample) -> f32| colors.iter().max_by(|a, b| score(a).total_cmp(&score(b)));
    // Favour recurring colour over a single vivid pixel. Neutral pictures
    // yield a restrained slate scale with a cool blue accent.
    let key = select(&|s| s.weight * s.chroma * (1.0 - (s.light - 0.60).abs() * 0.8));
    let hue = key.map_or([0.18, 0.56, 1.], |s| {
        mix(
            [0.18, 0.56, 1.],
            s.hue,
            ((s.chroma - 0.04) * 10.).clamp(0., 1.),
        )
    });
    let accent = tone(hue, 0.87, 0.36);
    let tint = |target: f32| {
        let sample = select(&|s| {
            let d = (s.light - target.sqrt()) * 6.;
            s.weight * (0.25 + s.chroma) / (1. + d * d)
        });
        sample.map_or(hue, |s| mix(hue, s.hue, (s.chroma * 8.).min(1.)))
    };
    let shadow = tint(0.014);
    let highlight = tint(0.83);
    let swatches = [
        tone(shadow, 0.31, 0.014),
        tone(tint(0.056), 0.43, 0.056),
        tone(tint(0.156), 0.49, 0.156),
        accent,
        tone(tint(0.58), 0.55, 0.58),
        tone(highlight, 0.39, 0.83),
    ];
    let surface = tone(shadow, 0.23, 0.007);
    Palette {
        swatches,
        accent,
        surface,
        ink: readable(surface),
        muted: tone(shadow, 0.11, 0.45),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn contrast(a: u32, b: u32) -> f32 {
        let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
        a.max(b) / a.min(b)
    }

    #[test]
    fn readable_for_dark_light_and_middle_tones() {
        for grey in 0..=255 {
            let bg = grey * 0x010101;
            assert!(contrast(readable(bg), bg) >= 4.5);
        }
    }

    #[test]
    fn uniform_and_transparent_images_have_a_complete_scale() {
        for c in [
            [0, 0, 0, 255],
            [128, 128, 128, 255],
            [255, 255, 255, 255],
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [255, 0, 0, 0],
        ] {
            let im = DynamicImage::ImageRgba8(RgbaImage::from_pixel(1, 1, Rgba(c)));
            let p = extract(&im);
            assert_eq!(p.swatches[3], p.accent);
            assert!(
                p.swatches
                    .windows(2)
                    .all(|s| luminance(s[0]) + 0.03 < luminance(s[1]))
            );
            for text in [p.accent, p.muted, p.ink] {
                assert!(contrast(text, p.surface) >= 4.5);
            }
        }
    }

    #[test]
    fn ignores_invisible_pixels_and_isolated_bright_noise() {
        let wall = RgbaImage::from_fn(96, 96, |x, y| match (x, y) {
            (0, 0) => Rgba([255, 0, 0, 255]),
            (0..=63, _) => Rgba([255, 0, 0, 0]),
            _ => Rgba([70, 128, 200, 255]),
        });
        let image = DynamicImage::ImageRgba8(wall);
        let p = extract(&image);
        assert_eq!(p, extract(&image));
        assert!((p.accent & 255) > (p.accent >> 16));
    }
}
