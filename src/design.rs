//! Per-layer styling and local tonal contrast. All dimensions are logical pixels.
use crate::{
    model::{FONTS, Theme},
    paint::mix,
    palette::{self, Palette},
};
use serde::{Deserialize, Serialize};

pub const LOOKS: [&str; 3] = ["Editorial", "Glass", "Instrument"];

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Layer {
    pub look: Option<usize>,
    pub font: Option<usize>,
    pub support_font: Option<usize>,
    pub family: Option<String>,
    pub weight: Option<u16>,
    pub tracking: Option<i32>,
    pub accent: Option<u32>,
    pub ink: Option<u32>,
    pub surface: Option<u32>,
    pub opacity: Option<u8>,
    pub glow: Option<bool>,
    pub radius: Option<u8>,
}
impl Layer {
    pub fn preset(look: usize) -> Self {
        let k = look.min(2);
        Self {
            look: Some(k),
            font: Some([10, 12, 13][k]),
            ..Default::default()
        }
    }
    fn clean(&mut self) {
        self.look = self.look.filter(|i| *i < LOOKS.len());
        self.font = self.font.filter(|i| *i < FONTS.len());
        self.support_font = self.support_font.filter(|i| *i < FONTS.len());
        self.family = self
            .family
            .take()
            .filter(|s| !s.trim().is_empty() && s.encode_utf16().count() < 32 && !s.contains('\0'));
        self.weight = self.weight.map(|w| w.clamp(100, 900));
        self.tracking = self.tracking.map(|v| v.clamp(-3, 8));
        self.opacity = self.opacity.map(|v| v.min(100));
        self.radius = self.radius.map(|r| r.min(42));
        for c in [&mut self.ink, &mut self.surface, &mut self.accent]
            .into_iter()
            .flatten()
        {
            *c &= 0xffffff
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Style<'a> {
    pub look: usize,
    pub font: usize,
    support_font: Option<usize>,
    family: Option<&'a str>,
    pub weight: u16,
    pub tracking: i32,
    pub accent: u32,
    pub ink: u32,
    pub surface: u32,
    pub opacity: u8,
    pub glow: bool,
    pub radius: f32,
}
impl<'a> Style<'a> {
    pub fn support(self) -> &'static str {
        self.support_font
            .and_then(|i| FONTS.get(i).copied())
            .unwrap_or_else(|| crate::paint::fonts::paired(self.typeface()))
    }
    pub fn typeface(self) -> &'a str {
        self.family.unwrap_or(FONTS[self.font])
    }
}

const NX: usize = 40;
const NY: usize = 24;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Scene {
    pub palette: Palette,
    pub(crate) aspect: f32,
    // Small brightness grid for text contrast. No source image is opened by the widget host.
    light: Vec<u8>,
}
impl Scene {
    pub fn from_image(image: &image::DynamicImage) -> Self {
        let small = image.thumbnail(256, 256);
        let grid = small.resize_exact(NX as u32, NY as u32, image::imageops::FilterType::Triangle);
        Self {
            palette: palette::extract(&small),
            aspect: image.width() as f32 / image.height().max(1) as f32,
            light: grid.to_luma8().into_raw(),
        }
    }
    fn background(&self, t: &Theme, i: usize) -> u32 {
        let pos = t.widgets[i];
        let (sw, sh) = t.design.screen;
        let (w, h) = crate::widget::size(i, t);
        let dw = (w * pos.scale / sw).clamp(0., 1.);
        let dh = (h * pos.scale / sh).clamp(0., 1.);
        let ratio = self.aspect * sh / sw;
        let (rw, rh) = match t.mode() {
            0 => (ratio.max(1.), (1. / ratio).max(1.)),
            1 => (ratio.min(1.), (1. / ratio).min(1.)),
            _ => (1., 1.),
        };
        let mut total = 0u32;
        // Project a grid over the actual widget rectangle through Fill/Fit/Stretch.
        for row in 0..5 {
            for col in 0..9 {
                let u = pos.x * (1. - dw) + dw * (col as f32 + 0.5) / 9.;
                let v = pos.y * (1. - dh) + dh * (row as f32 + 0.5) / 5.;
                let anchor = t.anchor();
                let x = (u - anchor) / rw + anchor;
                let y = (v - anchor) / rh + anchor;
                if (0.0..1.).contains(&x) && (0.0..1.).contains(&y) {
                    let idx = (y * NY as f32) as usize * NX + (x * NX as f32) as usize;
                    total += self.light.get(idx).copied().unwrap_or_default() as u32;
                }
            }
        }
        (total * (100 - t.dim.min(80)) as u32 / 4500) * 0x010101
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Design {
    pub scene: Option<Scene>,
    pub layers: [Layer; 5],
    pub linked: bool,
    #[serde(skip, default = "display")]
    pub screen: (f32, f32),
}
fn display() -> (f32, f32) {
    (1920., 1080.)
}
impl Default for Design {
    fn default() -> Self {
        Self {
            scene: None,
            layers: Default::default(),
            linked: true,
            screen: display(),
        }
    }
}
impl Design {
    pub fn clean(&mut self) {
        for l in &mut self.layers {
            l.clean();
        }
        if self
            .scene
            .as_ref()
            .is_some_and(|s| s.light.len() != NX * NY || !(s.aspect > 0.))
        {
            self.scene = None;
        }
    }
}
impl Theme {
    pub fn palette(&self) -> Option<Palette> {
        self.design.scene.as_ref().map(|s| s.palette)
    }
    pub fn attach(&mut self, scene: Scene) {
        if self.design.linked {
            self.accent = scene.palette.accent;
        }
        self.design.scene = Some(scene);
    }
    pub fn style(&self, i: usize) -> Style<'_> {
        let l = &self.design.layers[i];
        let look = l.look.unwrap_or([0, 1, 1, 2, 1][i]).min(2);
        let pal = self.palette();
        let surface = l
            .surface
            .unwrap_or_else(|| pal.map_or(0x121521, |p| p.surface));
        let accent = l.accent.unwrap_or(self.accent);
        let opacity = if i == 3 {
            self.hud.opacity
        } else {
            l.opacity.unwrap_or(if i == 0 {
                [0, 64, 86][look]
            } else {
                [78, 74, 92][look]
            })
        };
        let ink = l.ink.unwrap_or_else(|| {
            // The game behind a HUD is unknown, so use the panel's own contrast.
            let bg = if i == 3 {
                surface
            } else {
                let under = self
                    .design
                    .scene
                    .as_ref()
                    .map_or(0x262834, |s| s.background(self, i));
                mix(under, surface, opacity as f32 / 100.)
            };
            let text = palette::readable(bg);
            if text > 0x888888 {
                pal.map_or(text, |p| mix(text, p.ink, 0.35))
            } else {
                text
            }
        });
        Style {
            look,
            font: l.font.unwrap_or(self.font).min(FONTS.len() - 1),
            support_font: l.support_font,
            family: l.family.as_deref(),
            weight: l.weight.unwrap_or([400, 600, 500][look]),
            tracking: l.tracking.unwrap_or([1, -1, 1][look]),
            glow: l.glow.unwrap_or(self.glow),
            radius: l
                .radius
                .unwrap_or(if i == 3 { 10 } else { [12, 30, 16][look] }) as f32,
            surface,
            ink,
            accent,
            opacity,
        }
    }
    pub fn choose_look(&mut self, i: usize, look: usize) {
        let layer = &mut self.design.layers[i];
        let preset = Layer::preset(look);
        // Keep intentional color and lighting overrides across layout changes.
        *layer = Layer {
            ink: layer.ink,
            surface: layer.surface,
            accent: layer.accent,
            glow: layer.glow,
            ..preset
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, Rgb, RgbImage};

    #[test]
    fn contrast_tracks_position_crop_dim_and_surface() {
        let image = DynamicImage::ImageRgb8(RgbImage::from_fn(320, 180, |x, _| {
            Rgb([if x < 160 { 15 } else { 240 }; 3])
        }));
        let mut t = Theme::default();
        t.attach(Scene::from_image(&image));
        t.widgets[0].x = 0.;
        assert!(t.style(0).ink > 0xb0b0b0);
        t.widgets[0].x = 1.;
        assert!(t.style(0).ink < 0x333333);
        t.dim = 75;
        assert!(t.style(0).ink > 0xb0b0b0);
        t.dim = 0;
        t.design.screen = (5120., 1080.);
        t.fit = crate::desktop::Fit::Fit;
        assert!(t.style(0).ink > 0xb0b0b0);
        t.design.layers[0].ink = Some(0x112233);
        assert_eq!(t.style(0).ink, 0x112233);
        t.design.layers[0] = Layer {
            surface: Some(0xffffff),
            opacity: Some(100),
            ..Layer::default()
        };
        assert!(t.style(0).ink < 0x333333);
    }

    #[test]
    fn date_can_override_the_default_pair_without_changing_the_clock() {
        let mut t = Theme::default();
        assert_eq!(t.style(0).typeface(), "Space Grotesk");
        assert_eq!(t.style(0).support(), "DM Sans");
        t.design.layers[0].support_font = Some(19);
        assert_eq!(t.style(0).support(), "IBM Plex Sans");
        assert_eq!(t.style(0).typeface(), "Space Grotesk");
        assert_eq!(t.style(1).support(), "DM Sans");
        let legacy: Layer = serde_json::from_str(r#"{"font":1}"#).unwrap();
        t.design.layers[0] = legacy;
        assert_eq!(t.style(0).typeface(), "Georgia");
        assert_eq!(t.style(0).support(), "Segoe UI");
    }

    #[test]
    fn sanitize_imported_layer_settings() {
        let mut t = Theme::default();
        t.design.layers[4] = Layer {
            look: Some(8),
            font: Some(888),
            family: Some("bad\0font".to_string()),
            weight: Some(1888),
            tracking: Some(-27),
            opacity: Some(202),
            radius: Some(199),
            ..Default::default()
        };
        t.clean();
        let style = t.style(4);
        assert_eq!(
            (
                style.look,
                style.typeface(),
                style.weight,
                style.tracking,
                style.opacity,
                style.radius
            ),
            (1, FONTS[t.font], 900, -3, 100, 42.)
        );
    }
}
