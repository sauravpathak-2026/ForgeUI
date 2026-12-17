//! Editable drafts and published widget layouts are deliberately independent.
use crate::desktop::Fit;
use image::{DynamicImage, GenericImageView};
#[path = "library.rs"]
mod library;
pub use library::ImportJob;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
pub const BUILTINS: usize = WALLS.len();
pub const TITLES: [&str; 8] = [
    "Ember Ridge",
    "Stillwater",
    "Afterglow",
    "Sirocco",
    "Aurora",
    "Silk",
    "Bloom",
    "Orbital",
];
pub const WALLS: [&[u8]; 8] = [
    include_bytes!("../assets/walls/ember.jpg"),
    include_bytes!("../assets/walls/tide.jpg"),
    include_bytes!("../assets/walls/dusk.jpg"),
    include_bytes!("../assets/walls/dune.jpg"),
    include_bytes!("../assets/walls/aurora.jpg"),
    include_bytes!("../assets/walls/silk.jpg"),
    include_bytes!("../assets/walls/bloom.jpg"),
    include_bytes!("../assets/walls/orbital.jpg"),
];
pub const COLORS: [u32; 6] = [0xff874c, 0xf2bf67, 0x63d3b6, 0x7cafff, 0xad96ff, 0xff96b7];
// The first ten indices belong to the 0.5.0/0.5.5 theme format. Append only.
pub const FONTS: [&str; 22] = [
    "Segoe UI",
    "Georgia",
    "Bahnschrift",
    "Consolas",
    "Cambria",
    "Trebuchet MS",
    "Impact",
    "Verdana",
    "Times New Roman",
    "Arial",
    "Bodoni Moda",
    "Space Grotesk",
    "Outfit",
    "Space Mono",
    "Fraunces",
    "Jost",
    "Manrope",
    "DM Sans",
    "Nunito Sans",
    "IBM Plex Sans",
    "Source Sans 3",
    "Inter",
];
pub const WIDGETS: [&str; 5] = [
    "Clock",
    "Focus timer",
    "Daily tasks",
    "Gaming HUD",
    "System",
];
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub struct Placement {
    pub enabled: bool,
    pub x: f32,
    pub y: f32,
    pub pin: bool,
    pub scale: f32,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Theme {
    #[serde(default)]
    pub design: crate::design::Design,
    #[serde(default)]
    pub hud: Hud,
    #[serde(default)]
    pub rotation: Vec<usize>,
    #[serde(default = "interval")]
    pub interval: u32,
    pub wall: usize,
    pub accent: u32,
    pub fit: Fit,
    // Position along the cropped axis for Fill. 500 preserves legacy centring.
    #[serde(default = "centred")]
    pub focus: u16,
    pub dim: u8,
    pub glow: bool,
    pub font: usize,
    #[serde(deserialize_with = "read_widgets")]
    pub widgets: [Placement; 5],
    pub use24: bool,
}
fn read_widgets<'de, D: serde::Deserializer<'de>>(reader: D) -> Result<[Placement; 5], D::Error> {
    let mut list = Vec::<Placement>::deserialize(reader)?;
    // v0.3 stored System at index 3. Insert the new, initially disabled HUD.
    if list.len() == 4 {
        list.insert(3, Theme::default().widgets[3]);
    }
    list.try_into()
        .map_err(|_| serde::de::Error::custom("Unknown widget layout"))
}
fn centred() -> u16 {
    500
}
fn interval() -> u32 {
    15
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Hud {
    pub style: usize,
    pub opacity: u8,
    pub pass_through: bool,
}
impl Default for Hud {
    fn default() -> Self {
        Self {
            style: 1,
            opacity: 80,
            pass_through: true,
        }
    }
}
impl Default for Theme {
    fn default() -> Self {
        let widgets = std::array::from_fn(|i| Placement {
            enabled: i == 0,
            x: [0.5, 0.05, 0.95, 0.985, 0.05][i],
            y: [0.16, 0.88, 0.16, 0.022, 0.12][i],
            scale: 1.,
            pin: i == 2 || i == 3,
        });
        Self {
            design: Default::default(),
            hud: Hud::default(),
            rotation: vec![],
            interval: 15,
            wall: 0,
            accent: COLORS[0],
            fit: Fit::Fill,
            focus: centred(),
            dim: 0,
            glow: true,
            font: 11,
            widgets,
            use24: true,
        }
    }
}
pub fn write<T: Serialize>(file: &Path, v: &T) -> Result<(), String> {
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    let bytes = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
    fs::write(&tmp, bytes)
        .and_then(|_| fs::rename(&tmp, file))
        .map_err(|e| e.to_string())
}
impl Theme {
    pub fn load_live(dir: &Path) -> Result<Self, String> {
        let mut t: Self =
            serde_json::from_slice(&fs::read(dir.join("live.json")).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        t.clean();
        Ok(t)
    }
    pub fn save_live(&self, dir: &Path) -> Result<(), String> {
        write(&dir.join("live.json"), self)
    }
    pub fn clean(&mut self) {
        self.hud.style = self.hud.style.min(2);
        self.hud.opacity = self.hud.opacity.clamp(10, 100);
        self.interval = if self.interval == 10 { 10 } else { 15 };
        self.focus = self.focus.min(1000);
        self.dim = self.dim.min(80);
        self.font %= FONTS.len();
        self.design.clean();
        self.accent &= 0xffffff;
        for w in &mut self.widgets {
            w.x = w.x.clamp(0., 1.);
            w.y = w.y.clamp(0., 1.);
            w.scale = w.scale.clamp(0.7, 1.6);
        }
    }
    pub fn mode(&self) -> usize {
        match self.fit {
            Fit::Fit => 1,
            Fit::Stretch => 2,
            _ => 0,
        }
    }
    pub fn anchor(&self) -> f32 {
        if self.fit == Fit::Fill {
            self.focus.min(1000) as f32 / 1000.
        } else {
            0.5
        }
    }
    pub fn preset(i: usize) -> Self {
        let mut t = Self::default();
        t.pick([0, 1, 3, 7][i]);
        t.font = [10, 12, 15, 13][i];
        if i == 2 {
            t.choose_look(0, 2);
        }
        for (id, w) in t.widgets.iter_mut().enumerate() {
            w.enabled = match i {
                0 => id == 0,
                1 => id == 1 || id == 2,
                2 => id == 0 || id == 2,
                _ => id == 3,
            };
        }
        if i == 1 {
            t.widgets[1].x = 0.05;
            t.widgets[1].y = 0.16;
        }
        t
    }
    pub fn pick(&mut self, wall: usize) {
        if self.wall != wall {
            self.focus = centred();
        }
        self.wall = wall;
        self.design.scene = None;
        if self.design.linked {
            self.accent = COLORS[[0, 2, 4, 1, 2, 5, 4, 3][wall.min(7)]];
        }
    }
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Custom {
    pub name: String,
    pub id: String,
    pub accent: u32,
    #[serde(default)]
    digest: String,
    #[serde(default)]
    pub link: Option<PathBuf>,
}
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Studio {
    pub theme: Theme,
    pub saved: Vec<(String, Theme)>,
    pub images: Vec<Custom>,
    pub intro: bool,
}
impl Default for Studio {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            saved: vec![],
            images: vec![],
            intro: true,
        }
    }
}
impl Studio {
    /// Preserve the previous version's working data while copying its drafts once.
    pub fn migrate(dir: &Path) -> Result<(), String> {
        let Some(parent) = dir.parent() else {
            return Ok(());
        };
        let recent = parent.join("v0.4");
        let has_recent = recent != dir && recent.join("studio.json").is_file();
        let parent = if has_recent { recent.as_path() } else { parent };
        if dir.join("studio.json").exists() || !parent.join("studio.json").is_file() {
            return Ok(());
        }
        let mut old = Self::open(parent)?;
        for t in std::iter::once(&mut old.theme).chain(old.saved.iter_mut().map(|e| &mut e.1)) {
            if !has_recent {
                if t.wall >= 4 + old.images.len() {
                    t.pick(0);
                } else if t.wall >= 4 {
                    t.wall += BUILTINS - 4;
                }
            }
            // Preserve a hand-picked accent. Activate sampling for old automatic colours.
            let original = if t.wall < BUILTINS {
                COLORS[[0, 2, 4, 1, 2, 5, 4, 3][t.wall]]
            } else {
                old.images[t.wall - BUILTINS].accent
            };
            t.design.linked = t.accent == original;
        }
        for item in &old.images {
            let filename = format!("{}.png", item.id);
            if parent.join(&filename).is_file() && !dir.join(&filename).exists() {
                fs::copy(parent.join(&filename), dir.join(&filename)).map_err(|e| e.to_string())?;
            }
        }
        if parent.join("session.json").is_file() && !dir.join("session.json").exists() {
            fs::copy(parent.join("session.json"), dir.join("session.json"))
                .map_err(|e| e.to_string())?;
        }
        old.save(dir)
    }
    pub fn open(dir: &Path) -> Result<Self, String> {
        let path = dir.join("studio.json");
        if !path.exists() {
            return Ok(Self::default());
        }
        let mut a: Self = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| format!("Your saved draft is unreadable. No file was overwritten. {e}"))?;
        for t in std::iter::once(&mut a.theme).chain(a.saved.iter_mut().map(|e| &mut e.1)) {
            t.clean();
            t.rotation.retain(|i| *i < a.images.len() + BUILTINS);
            if t.wall >= BUILTINS + a.images.len() {
                t.pick(0)
            }
        }
        if a.images
            .iter()
            .any(|im| im.id.is_empty() || !im.id.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err("Invalid wallpaper ID".into());
        }
        Ok(a)
    }
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        write(&dir.join("studio.json"), self)
    }
    pub fn title(&self, i: usize) -> &str {
        if i < BUILTINS {
            TITLES[i]
        } else {
            self.images
                .get(i - BUILTINS)
                .map_or("Missing image", |im| &im.name)
        }
    }
    pub fn select(&mut self, i: usize) {
        self.theme.pick(i);
        if self.theme.design.linked && i >= BUILTINS {
            self.theme.accent = self.images[i - BUILTINS].accent;
        }
    }
    fn source(&self, i: usize) -> String {
        if i < BUILTINS {
            format!("forge05-{i}")
        } else {
            self.images[i - BUILTINS].id.clone()
        }
    }
    pub fn resolve_design(&mut self, dir: &Path, screen: (f32, f32)) {
        self.theme.design.screen = screen;
        if self.theme.design.scene.is_none()
            && let Ok(img) = self.image(dir, self.theme.wall)
        {
            self.theme.attach(crate::design::Scene::from_image(&img));
        }
    }
    fn image(&self, dir: &Path, i: usize) -> Result<DynamicImage, String> {
        if i < BUILTINS {
            image::load_from_memory(WALLS[i])
        } else {
            return self
                .images
                .get(i - BUILTINS)
                .ok_or("Image not found")?
                .image(dir);
        }
        .map_err(|e| e.to_string())
    }
    pub fn preview(
        &self,
        p: &mut crate::paint::Paint,
        dir: &Path,
        i: usize,
        large: bool,
    ) -> Option<String> {
        let k = format!("{}-{large}", self.source(i));
        if !p.has(&k) {
            let mut img = if !large && i >= BUILTINS {
                image::open(self.images[i - BUILTINS].thumbnail(dir))
                    .ok()
                    .or_else(|| self.image(dir, i).ok())?
            } else {
                self.image(dir, i).ok()?
            };
            let max = if large { 1440 } else { 400 };
            let (w, h) = img.dimensions();
            if w > max || h > max {
                img = img.thumbnail(max, max)
            }
            p.put(&k, &img.to_rgba8()).ok()?;
        }
        Some(k)
    }
    pub fn output(&self, dir: &Path) -> Result<PathBuf, String> {
        let t = &self.theme;
        self.render(dir, t.wall)
    }
    pub fn render(&self, dir: &Path, index: usize) -> Result<PathBuf, String> {
        let t = &self.theme;
        let custom = if index >= BUILTINS {
            Some(self.images.get(index - BUILTINS).ok_or("Image not found")?)
        } else {
            None
        };
        let key = self.source(index);
        // Windows centres Fill, so an off-centre draft needs its own immutable
        // render at the primary display's aspect. Other playlist entries keep
        // their own full sources. Include geometry in the render cache key.
        let pan = index == t.wall && t.anchor() != 0.5;
        let (sw, sh) = t.design.screen;
        let key = if pan {
            format!("{key}-{}x{}-p{}", sw as u32, sh as u32, t.focus)
        } else {
            key
        };
        // Use an immutable render for linked pictures, even at zero dim.
        // A disconnected or replaced original must never silently change the desktop.
        if t.dim == 0
            && !pan
            && let Some(item) = custom
            && item.digest.is_empty()
        {
            let path = dir.join(format!("{key}.png"));
            return path
                .is_file()
                .then_some(path)
                .ok_or_else(|| "The imported picture is missing.".into());
        }
        if t.dim == 0 && !pan && custom.is_none() {
            let path = dir.join(format!("wall-{key}.jpg"));
            if !path.is_file() {
                let tmp = dir.join(format!("{}.tmp", std::process::id()));
                fs::write(&tmp, WALLS[index])
                    .and_then(|_| fs::rename(tmp, &path))
                    .map_err(|e| e.to_string())?;
            }
            return Ok(path);
        }
        let path = dir.join(format!("wall-{key}-{}.png", t.dim));
        if path.is_file() {
            if let Some(item) = custom {
                item.open_original(dir)?;
            }
            return Ok(path);
        }
        let mut original = self.image(dir, index)?;
        if pan {
            let (w, h) = original.dimensions();
            let cw = ((h as f32 * sw / sh).round() as u32).clamp(1, w);
            let ch = ((w as f32 * sh / sw).round() as u32).clamp(1, h);
            let offset = |overflow: u32| (overflow as f32 * t.anchor()).round() as u32;
            original = original.crop_imm(offset(w - cw), offset(h - ch), cw, ch);
        }
        let mut img = original.into_rgb8();
        if t.dim != 0 {
            for v in img.as_mut() {
                *v = (*v as u16 * (100 - t.dim as u16) / 100) as u8
            }
        }
        let tmp = dir.join("render.tmp");
        img.save_with_format(&tmp, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        fs::rename(tmp, &path).map_err(|e| e.to_string())?;
        Ok(path)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn v055_draft_saved_theme_and_live_layout_roundtrip() {
        let dir = std::env::temp_dir().join(format!("forge-v055-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let picture = dir.join("1337.png");
        image::RgbImage::from_pixel(16, 12, image::Rgb([80, 90, 110]))
            .save(&picture)
            .unwrap();
        let pixels = fs::read(&picture).unwrap();

        // Existing v0.5 data has no image digest, link, crop or paired typeface.
        let active = serde_json::json!({
            "wall": 8, "fit": "Fill", "dim": 0, "glow": true, "use24": false,
            "font": 9, "accent": 12345, "rotation": [8, 2], "interval": 10,
            "design": {
                "linked": false,
                "layers": [{"font": 1, "look": 2}, {"family": "Candara"}, {}, {}, {}]
            },
            "widgets": [
                {"enabled": true, "x": 0.2, "y": 0.6, "pin": true, "scale": 1.2},
                {"enabled": true, "x": 0.5, "y": 0.1, "pin": false, "scale": 1.0},
                {"enabled": false, "x": 0.8, "y": 0.4, "pin": true, "scale": 1.0},
                {"enabled": false, "x": 0.9, "y": 0.1, "pin": true, "scale": 1.0},
                {"enabled": false, "x": 0.1, "y": 0.1, "pin": false, "scale": 0.8}
            ]
        });
        let mut saved = active.clone();
        saved["font"] = 8.into();
        let mut published = active.clone();
        published["widgets"][0]["x"] = 0.75.into();
        let draft = serde_json::json!({
            "theme": active, "saved": [["Reading", saved]], "intro": false,
            "images": [{"name": "Mountains", "id": "1337", "accent": 54321}]
        });
        write(&dir.join("studio.json"), &draft).unwrap();
        write(&dir.join("live.json"), &published).unwrap();
        Studio::migrate(&dir).unwrap();
        let mut studio = Studio::open(&dir).unwrap();
        let live = Theme::load_live(&dir).unwrap();
        studio.resolve_design(&dir, (1920., 1080.));
        assert!(studio.theme.design.scene.is_some());
        assert_eq!(studio.theme.accent, 12345);
        assert_eq!(studio.output(&dir).unwrap(), picture);
        assert_eq!(studio.theme.rotation, [8, 2]);
        assert_eq!(studio.theme.widgets[0].x, 0.2);
        assert_eq!(live.widgets[0].x, 0.75);
        assert_eq!(studio.theme.style(2).typeface(), "Arial");
        let (name, saved) = &studio.saved[0];
        assert_eq!(name, "Reading");
        assert_eq!(saved.style(2).typeface(), "Times New Roman");
        for layout in [&studio.theme, saved, &live] {
            assert_eq!(layout.anchor(), 0.5);
            assert_eq!(layout.style(0).typeface(), "Georgia");
            assert_eq!(layout.style(1).typeface(), "Candara");
            assert_eq!(studio.title(layout.wall), "Mountains");
        }

        studio.save(&dir).unwrap();
        assert_eq!(Theme::load_live(&dir).unwrap(), live);
        live.save_live(&dir).unwrap();
        let reopened = Studio::open(&dir).unwrap();
        assert_eq!(reopened.theme, studio.theme);
        assert_eq!(reopened.saved, studio.saved);
        assert!(!reopened.intro);
        assert_eq!(Theme::load_live(&dir).unwrap(), live);
        assert_eq!(fs::read(reopened.output(&dir).unwrap()).unwrap(), pixels);
        for name in ["studio.json", "live.json", "1337.png"] {
            fs::remove_file(dir.join(name)).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn legacy_import_is_non_destructive_and_idempotent() {
        let root = std::env::temp_dir().join(format!("forge-import-{}", std::process::id()));
        let dir = root.join("v0.4");
        fs::create_dir_all(&dir).unwrap();
        let mut legacy = serde_json::to_value(Theme::default()).unwrap();
        legacy["wall"] = 4.into();
        let obj = legacy.as_object_mut().unwrap();
        for key in ["hud", "interval", "rotation"] {
            obj.remove(key);
        }
        let items = legacy["widgets"].as_array_mut().unwrap();
        items.remove(3);
        items[3]["enabled"] = true.into();
        let draft = serde_json::json!({
            "theme":legacy,"saved":[["Old",legacy]],
            "images":[{"name":"Lamp","id":"1337","accent":12345}]
        });
        write(&root.join("studio.json"), &draft).unwrap();
        let before = fs::read(root.join("studio.json")).unwrap();
        fs::write(root.join("1337.png"), b"original image").unwrap();
        Studio::migrate(&dir).unwrap();
        let mut s = Studio::open(&dir).unwrap();
        assert_eq!(s.theme.wall, BUILTINS);
        assert_eq!(s.title(s.saved[0].1.wall), "Lamp");
        assert_eq!(
            fs::read(s.output(&dir).unwrap()).unwrap(),
            b"original image"
        );
        assert!(s.theme.widgets[4].enabled);
        let hud = s.theme.widgets[3];
        assert!(!hud.enabled && hud.pin && hud.x > 0.95 && hud.y < 0.05);
        assert!(s.theme.hud.pass_through);
        s.select(1);
        s.save(&dir).unwrap();
        Studio::migrate(&dir).unwrap();
        assert_eq!(Studio::open(&dir).unwrap().theme.wall, 1);
        assert_eq!(fs::read(root.join("studio.json")).unwrap(), before);
        for at in [&dir, &root] {
            for e in fs::read_dir(at).unwrap() {
                fs::remove_file(e.unwrap().path()).unwrap();
            }
            fs::remove_dir(at).unwrap();
        }
    }
    #[test]
    fn clamp_layout() {
        let mut t = Theme::default();
        t.widgets[0].x = 7.;
        t.widgets[1].scale = 0.;
        t.clean();
        assert_eq!(t.widgets[0].x, 1.);
        assert_eq!(t.widgets[1].scale, 0.7);
    }
    #[test]
    fn presets() {
        for i in 0..4 {
            let t = Theme::preset(i);
            assert!(t.widgets.iter().any(|p| p.enabled));
            assert!(t.wall < BUILTINS);
        }
    }
    #[test]
    fn art() {
        for b in WALLS {
            assert_eq!(
                image::load_from_memory(b).unwrap().dimensions(),
                (2560, 1440)
            );
        }
    }
}

#[cfg(test)]
#[test]
fn migrate_v04_keeps_custom_image_indices_and_manual_colours() {
    let user = std::env::temp_dir().join(format!("forge05-{}", std::process::id()));
    let old = user.join("v0.4");
    let new = user.join("v0.5");
    fs::create_dir_all(&old).unwrap();
    fs::create_dir(&new).unwrap();
    let mut t = serde_json::to_value(Theme::preset(1)).unwrap();
    t.as_object_mut().unwrap().remove("design");
    t["wall"] = BUILTINS.into();
    t["rotation"] = serde_json::json!([7, 8]);
    t["accent"] = 0x010203.into();
    let legacy = serde_json::json!({"theme":t,"images":[{"name":"Test","id":"42","accent":445566}],"saved":[["Custom",t]]});
    write(&old.join("studio.json"), &legacy).unwrap();
    fs::write(old.join("42.png"), b"test").unwrap();
    crate::session::Session::default().save(&old).unwrap();
    Studio::migrate(&new).unwrap();
    let mut s = Studio::open(&new).unwrap();
    assert_eq!(s.saved[0].1.wall, BUILTINS);
    assert_eq!(s.theme.rotation, [7, 8]);
    assert!(!s.theme.design.linked);
    assert_eq!(s.theme.accent, 0x010203);
    s.select(7);
    assert_eq!(s.theme.accent, 0x010203);
    assert_eq!(fs::read(new.join("42.png")).unwrap(), b"test");
    assert_eq!(
        fs::read(old.join("session.json")).unwrap(),
        fs::read(new.join("session.json")).unwrap()
    );
    assert!(!new.join("live.json").is_file());
    for dir in [old, new] {
        for name in ["42.png", "studio.json", "session.json"] {
            fs::remove_file(dir.join(name)).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }
    fs::remove_dir(user).unwrap();
}
