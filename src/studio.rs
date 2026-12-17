mod designer;
mod workspace;
use crate::{
    desktop, dialog,
    model::*,
    paint::Paint,
    session::Session,
    widget::{self, glyph, short},
};
use designer::{Designer, Edit};
use std::{path::PathBuf, time::Instant};
use windows_sys::Win32::Foundation::HWND;
#[cfg(test)]
pub(crate) use workspace::tests::verify_surfaces as test_surfaces;
use workspace::{Overlay, Workspace};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    None,
    Nav(usize),
    Edit(Edit),
    UndoEdit,
    RedoEdit,
    Linked,
    Swatch(u32),
    HudStyle(usize),
    Place(usize),
    HudAlpha(i32),
    PassThrough,
    PublishHud,
    AddSlide(usize),
    Interval(u32),
    AllSlides,
    ClearSlides,
    StartSlides,
    StopSlides,
    Wall(usize),
    Gallery(i32),
    Choose,
    Folder,
    Review,
    Compare,
    Dismiss,
    Types,
    Pair(usize),
    Support(i32),
    EditWidget(usize),
    SetDim,
    DimSlider,
    Reframe,
    Centre,
    Style(usize),
    Guides,
    Blank,
    AllWidgets,
    ActiveWidgets,
    BrowseWidgets,
    Accent(usize),
    CustomAccent,
    Dim(i32),
    Fit(usize),
    Font(i32),
    Glow,
    Format,
    Toggle(usize),
    Select(usize),
    Move(usize),
    Pin,
    Scale(i32),
    Reset,
    Save,
    Load(usize),
    Del(usize),
    Preset(usize),
    Apply,
    Wallpaper,
    Publish,
    Undo,
    ChooseCurrent,
    ShowWindows,
    Stop,
    Startup,
    Opening,
    Replay,
    Pull,
    Preview,
    Back,
    StartLive,
}
use Action::*;
const BG: u32 = 0x111215;
const SIDE: u32 = 0x17181c;
const BOX: u32 = 0x1b1c21;
const STROKE: u32 = 0x303138;
const HOVER: u32 = 0x28292f;
const WHITE: u32 = 0xf5f5f7;
const DIM: u32 = 0xa3a5af;
const FADE: u32 = 0x878a97;
const ORANGE: u32 = 0xff854e;
const LEFT: f32 = 229.;
const TOP: f32 = 148.;
const NAV: [&str; 9] = [
    "Personalize",
    "Widgets",
    "My themes",
    "Profiles",
    "Settings",
    "Gaming",
    "Slideshow",
    "Widget designer",
    "Theme designer",
];
const ICONS: [char; 9] = [
    '\u{e790}', '\u{eca5}', '\u{e8b7}', '\u{e77b}', '\u{e713}', '\u{e7fc}', '\u{e768}', '\u{e771}',
    '\u{e8a9}',
];
#[derive(Clone, Copy, Default)]
pub struct Area(pub f32, pub f32, pub f32, pub f32);
impl Area {
    fn contains(self, x: f32, y: f32) -> bool {
        x >= self.0 && x < self.0 + self.2 && y >= self.1 && y < self.1 + self.3
    }
}
pub struct StudioWindow {
    pub workspace: Workspace,
    pub rotating: bool,
    designer: Designer,
    pub history: std::collections::VecDeque<crate::telemetry::Sample>,
    pub dir: PathBuf,
    pub data: Studio,
    pub page: usize,
    pub selected: usize,
    pub(crate) gallery: usize,
    saved_page: usize,
    pub preview: bool,
    pub hot: Action,
    pub hits: Vec<(Area, Action)>,
    pub monitor: Area,
    pub message: String,
    pub message_time: Instant,
    pub live: bool,
    pub undo: bool,
    pub startup: bool,
    pub session: Session,
    screen: (f32, f32),
    pub dissolve: Option<(usize, f32, Instant)>,
}
impl StudioWindow {
    pub fn open(dir: PathBuf, demo: bool) -> Result<Self, String> {
        let mut data = if demo {
            Studio::default()
        } else {
            Studio::open(&dir)?
        };
        let screen = if demo {
            (1920., 1080.)
        } else {
            crate::system::screen()
        };
        data.resolve_design(&dir, screen);
        let gallery = data.theme.wall / 4;
        let undo = desktop::can_undo(&dir);
        let session = Session::load(&dir).unwrap_or_default();
        Ok(Self {
            workspace: Workspace::new(&data.theme),
            designer: Designer::default(),
            rotating: !demo && crate::rotation::running(&dir),
            history: std::collections::VecDeque::new(),
            dir,
            data,
            page: 0,
            selected: 0,
            gallery,
            saved_page: 0,
            preview: false,
            hot: None,
            hits: vec![],
            monitor: Area::default(),
            message: String::new(),
            message_time: Instant::now(),
            live: false,
            undo,
            startup: !demo && crate::system::startup(Option::None).unwrap_or(false),
            session,
            dissolve: Option::None,
            screen,
        })
    }
    pub fn toast(&mut self, s: &str) {
        self.message = short(s, 100);
        self.message_time = Instant::now()
    }
    pub fn hit(&self, x: f32, y: f32) -> Action {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.contains(x, y))
            .map_or(None, |v| v.1)
    }
    fn zone(&mut self, x: f32, y: f32, w: f32, h: f32, a: Action) -> bool {
        self.hits.push((Area(x, y, w, h), a));
        self.hot == a
    }
    fn button(
        &mut self,
        p: &mut Paint,
        x: f32,
        y: f32,
        w: f32,
        s: &str,
        a: Action,
        main: bool,
        icon: char,
    ) {
        let hover = self.zone(x, y, w, 40., a);
        let fg = if main { 0x23160f } else { WHITE };
        let bg = if main {
            if hover { 0xffa575 } else { ORANGE }
        } else if hover {
            0x34353c
        } else {
            0x23242a
        };
        p.round(x, y, w, 40., 8., bg);
        if !main {
            p.outline(x + 0.5, y + 0.5, w - 1., 39., 8., 1., 0x3b3c40)
        }
        let pad = if icon != ' ' {
            glyph(p, icon, x + 21., y + 20., 18., fg);
            22.
        } else {
            0.
        };
        p.text(s, x + pad, y, w - pad, 39., 14., 600, fg, 0);
    }
    fn icon(&mut self, p: &mut Paint, x: f32, y: f32, ic: char, a: Action) {
        if self.zone(x - 16., y - 16., 32., 32., a) {
            p.round(x - 16., y - 16., 32., 32., 7., HOVER)
        }
        glyph(p, ic, x, y, 17., if self.hot == a { WHITE } else { DIM });
    }
    fn switch(&mut self, p: &mut Paint, x: f32, y: f32, on: bool, a: Action) {
        self.zone(x - 3., y - 6., 44., 33., a);
        p.round(
            x,
            y,
            38.,
            21.,
            11.,
            if on {
                ORANGE
            } else if self.hot == a {
                0x545660
            } else {
                0x393a43
            },
        );
        p.round(
            x + if on { 20. } else { 3. },
            y + 3.,
            15.,
            15.,
            8.,
            if on { 0x241710 } else { WHITE },
        );
    }
    fn wall(&self, p: &mut Paint, i: usize, large: bool, area: Area, rad: f32, fit: usize) {
        let Area(x, y, w, h) = area;
        p.round(x, y, w, h, rad, 0x090a0e);
        if let Some(id) = self.data.preview(p, &self.dir, i, large) {
            p.photo(&id, x, y, w, h, rad, fit, 1.)
        } else {
            p.text("Image unavailable", x, y, w, h, 13., 400, DIM, 0);
        }
    }
    fn rail(&mut self, p: &mut Paint, h: f32) {
        p.rect(0., 0., 198., h, SIDE);
        p.rect(197., 0., 1., h, 0x28292e);
        crate::logo::draw_logo(p, 19., 20., 40.);
        p.text("Forge", 68., 17., 66., 42., 23., 700, WHITE, -1);
        p.text("UI", 134., 17., 40., 42., 23., 600, ORANGE, -1);
        p.text("WORKSPACE", 25., 94., 155., 19., 11., 700, FADE, -1);
        for (i, title) in NAV.iter().enumerate() {
            let y = if i == 4 {
                h - 176.
            } else {
                119. + [0., 1., 4., 5., 0., 6., 7., 2., 3.][i] * 43.
            };
            let active = i == self.page;
            if i == 6 && self.rotating {
                p.round(166., y + 19., 6., 6., 3., 0x7ae2b7);
            }
            let over = self.zone(13., y, 171., 43., Nav(i));
            let c = if active {
                ORANGE
            } else if over {
                WHITE
            } else {
                DIM
            };
            if active || over {
                p.round(
                    13.,
                    y,
                    171.,
                    43.,
                    10.,
                    if active { 0x37261f } else { HOVER },
                );
            }
            glyph(p, ICONS[i], 36., y + 21., 21., c);
            p.text(
                title,
                57.,
                y,
                123.,
                42.,
                15.,
                if active { 600 } else { 500 },
                c,
                -1,
            );
        }
        p.rect(22., 470., 151., 1., STROKE);
        p.text("QUICK ACTIONS", 25., 480., 150., 20., 11., 700, FADE, -1);
        for (j, (ic, title, a)) in [
            ('\u{e8b9}', "Add images", Choose),
            ('\u{e7f4}', "Windows picture", ChooseCurrent),
            ('\u{e713}', "Windows settings", ShowWindows),
            ('\u{e7a7}', "Undo wallpaper", Undo),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 502. + j as f32 * 33.;
            let valid = a != Undo || self.undo;
            let over = valid && self.zone(13., y, 171., 33., a);
            if over {
                p.round(13., y, 171., 33., 9., HOVER)
            }
            let c = if !valid {
                0x666871
            } else if over {
                WHITE
            } else {
                DIM
            };
            glyph(p, ic, 36., y + 16.5, 18., c);
            p.text(title, 56., y, 124., 33., 13.5, 500, c, -1);
        }
        p.rect(22., h - 120., 151., 1., STROKE);
        let hover = self.zone(
            14.,
            h - 104.,
            170.,
            70.,
            if self.live { Stop } else { StartLive },
        );
        p.round(
            14.,
            h - 104.,
            170.,
            70.,
            12.,
            if hover { HOVER } else { BOX },
        );
        let color = if self.live { 0x7ae2b7 } else { FADE };
        p.round(28., h - 85., 8., 8., 4., color);
        p.text("Live widgets", 45., h - 96., 138., 29., 13., 600, WHITE, -1);
        p.text(
            if self.live {
                "Running   ·   Stop"
            } else {
                "Off   ·   Start"
            },
            45.,
            h - 71.,
            130.,
            23.,
            12.,
            500,
            color,
            -1,
        );
    }
    pub fn draw(&mut self, p: &mut Paint, w: f32, h: f32, maximized: bool) {
        self.hits.clear();
        p.rect(0., 0., w, h, BG);
        if self.preview {
            let ratio = self.screen.0 / self.screen.1;
            let mw = (w - 50.).min((h - 115.) * ratio);
            let mh = mw / ratio;
            self.monitor = Area((w - mw) / 2., (h - mh) / 2. + 15., mw, mh);
            self.draw_monitor(p);
            self.button(p, 24., 13., 125., "Back", Back, false, '\u{e72b}');
            p.text(
                if self.page == 7 && !self.data.theme.widgets[self.selected].enabled {
                    "Preview only    /    Selected widget is off"
                } else {
                    "Preview    /    Drag widgets to position"
                },
                171.,
                13.,
                400.,
                40.,
                14.,
                500,
                DIM,
                -1,
            );
            return;
        }
        self.rail(p, h);
        glyph(p, '\u{e7f4}', LEFT + 9., 25., 18., DIM);
        p.text("Workspace", LEFT + 28., 6., 84., 38., 13., 500, DIM, -1);
        glyph(p, '\u{e76c}', LEFT + 114., 25., 12., FADE);
        p.text(
            NAV[self.page],
            LEFT + 132.,
            6.,
            164.,
            38.,
            13.,
            600,
            WHITE,
            -1,
        );
        let version = concat!("v", env!("CARGO_PKG_VERSION"));
        p.text(version, w - 230., 6., 70., 38., 12., 500, FADE, 1);
        for (i, icon) in [
            '\u{e921}',
            if maximized { '\u{e923}' } else { '\u{e922}' },
            '\u{e8bb}',
        ]
        .iter()
        .enumerate()
        {
            glyph(p, *icon, w - 115. + 46. * i as f32, 24., 14., DIM);
        }
        p.rect(198., 50., w - 198., 1., 0x26272d);
        let t = [
            "Desktop studio",
            if self.workspace.gallery_open {
                "Widget gallery"
            } else {
                "Widgets"
            },
            "My themes",
            "Profiles",
            "Settings",
            "Gaming HUD",
            "Wallpaper rotation",
            "Widget designer",
            "Theme designer",
        ][self.page];
        p.text(t, LEFT - 1., 73., 338., 50., 32., 650, WHITE, -1);
        if self.page == 7 {
            self.designer_page(p, w, h);
        } else if self.page == 1 && self.workspace.gallery_open {
            self.widget_gallery(p, w, h);
        } else if matches!(self.page, 0 | 1 | 8) {
            // Context actions stay inside each page. Navigation lives in the rail.
            match self.page {
                0 => self.button(
                    p,
                    w - 588.,
                    78.,
                    132.,
                    "Compare",
                    Compare,
                    false,
                    '\u{e7b3}',
                ),
                1 => self.button(
                    p,
                    w - 622.,
                    78.,
                    166.,
                    "Widget gallery",
                    BrowseWidgets,
                    false,
                    '\u{e8a9}',
                ),
                _ => self.button(
                    p,
                    w - 602.,
                    78.,
                    146.,
                    "New theme",
                    Blank,
                    false,
                    '\u{e710}',
                ),
            }
            self.edit_buttons(p, w - 423., 98.);
            self.button(
                p,
                w - 351.,
                78.,
                142.,
                if self.page == 8 {
                    "Save a copy"
                } else {
                    "Save theme"
                },
                Save,
                false,
                '\u{e74e}',
            );
            if self.page != 1 {
                self.button(
                    p,
                    w - 197.,
                    78.,
                    167.,
                    "Apply desktop",
                    Review,
                    true,
                    '\u{e73e}',
                )
            } else {
                self.button(
                    p,
                    w - 197.,
                    78.,
                    167.,
                    "Show widgets",
                    Publish,
                    true,
                    '\u{e8a7}',
                )
            }
            let width = w - LEFT - 30. - 288. - 22.;
            let ratio = self.screen.0 / self.screen.1;
            let mh = (width / ratio).min(h - 372.);
            let mw = mh * ratio;
            self.monitor = Area(
                LEFT + (width - mw) / 2.,
                TOP + (h - 372. - mh) * 0.5,
                mw,
                mh,
            );
            self.draw_monitor(p);
            if self.page == 0 {
                self.library(p, h, width);
                self.inspector(p, w - 318., h)
            } else {
                self.widget_controls(p, w - 318., h, width)
            }
        } else if self.page == 5 {
            self.gaming(p, w, h);
        } else if self.page == 6 {
            self.slides(p, w, h);
        } else if self.page == 4 {
            self.settings(p, w)
        } else {
            self.cards(p, w, h)
        }
        if self.workspace.modal != Overlay::Closed || self.busy() {
            self.overlay(p, w, h);
            return;
        }
        if !self.message.is_empty() {
            let width = (self.message.chars().count() as f32 * 8.4 + 60.).clamp(210., w - 50.);
            p.round((w - width) / 2., h - 70., width, 50., 12., 0xf2eee8);
            p.text(
                &self.message,
                (w - width) / 2. + 12.,
                h - 70.,
                width - 24.,
                50.,
                14.,
                600,
                BG,
                0,
            );
        }
    }
    fn draw_monitor(&mut self, p: &mut Paint) {
        let Area(x, y, w, h) = self.monitor;
        let mut t = if self.workspace.comparing {
            self.workspace.reference.clone()
        } else {
            self.data.theme.clone()
        };
        if self.page == 7 && self.preview {
            t.widgets[self.selected].enabled = true;
        }
        if self.page == 5 {
            for (id, b) in t.widgets.iter_mut().enumerate() {
                b.enabled = id == 3;
            }
        }
        if t.glow {
            for j in 1..=16 {
                let pad = j as f32 * 1.15;
                p.alpha(
                    x - pad,
                    y - pad,
                    w + pad * 2.,
                    h + pad * 2.,
                    15. + pad,
                    t.accent,
                    0.008,
                );
            }
        }
        p.round(x, y, w, h, 14., 0x090a0e);
        if let Some(id) = self.data.preview(p, &self.dir, t.wall, true) {
            p.positioned_photo(&id, x, y, w, h, 14., t.mode(), 1., t.anchor());
            if self.page == 0 && !self.workspace.comparing && self.overflow().is_some() {
                self.zone(x, y, w, h, Reframe);
            }
        } else {
            p.text("Image unavailable", x, y, w, h, 15., 500, DIM, 0);
        }
        if !self.workspace.comparing
            && let Some((old, anchor, start)) = self.dissolve
        {
            let k = (start.elapsed().as_secs_f32() / 0.36).min(1.);
            if k >= 1. {
                self.dissolve = Option::None;
            } else if let Some(key) = self.data.preview(p, &self.dir, old, true) {
                let opacity = 1. - k * k * (3. - 2. * k);
                p.positioned_photo(&key, x, y, w, h, 14., t.mode(), opacity, anchor);
            }
        }
        if t.dim > 0 {
            p.alpha(x, y, w, h, 14., 0, t.dim as f32 / 100.);
        }
        let s = p.scale;
        for (i, b) in t.widgets.iter().enumerate() {
            if !b.enabled {
                continue;
            }
            let (ww, hh) = widget::size(i, &t);
            let z = ((w / self.screen.0).min(h / self.screen.1) * b.scale)
                .min(w / ww)
                .min(h / hh);
            let x1 = x + (w - ww * z).max(1.) * b.x;
            let y1 = y + (h - hh * z).max(1.) * b.y;
            let hover = !self.workspace.comparing && self.zone(x1, y1, ww * z, hh * z, Move(i));
            p.transform(s * z, x1 * s, y1 * s);
            widget::draw(p, &t, i, &self.session, false);
            p.transform(s, 0., 0.);
            if hover || matches!(self.page, 1 | 8) && i == self.selected && !self.preview {
                p.outline(x1, y1, ww * z, hh * z, 7., 1.4, ORANGE);
            }
        }
        if self.page == 8 && self.workspace.guides {
            for k in 1..4 {
                let f = k as f32 / 4.;
                p.alpha(x + w * f, y, 1., h, 0., 0xffffff, 0.4);
                p.alpha(x, y + h * f, w, 1., 0., 0xffffff, 0.4);
            }
        }
        if !self.preview {
            let edge = if t.widgets[3].enabled && t.widgets[3].y < 0.5 {
                y + h - 50.
            } else {
                y + 15.
            };
            let badge = if t.widgets[3].enabled && t.widgets[3].x < 0.5 && t.widgets[3].y < 0.5 {
                y + h - 46.
            } else {
                y + 16.
            };
            let badge_width = if self.workspace.comparing { 200. } else { 126. };
            p.alpha(x + 16., badge, badge_width, 29., 8., 0x121216, 0.76);
            p.round(
                x + 28.,
                badge + 11.,
                7.,
                7.,
                4.,
                if self.workspace.comparing {
                    ORANGE
                } else {
                    0x87dfbb
                },
            );
            p.text(
                if !self.workspace.comparing {
                    "Live preview"
                } else if self.workspace.applied {
                    "Last applied wallpaper"
                } else {
                    "Starting design"
                },
                x + 44.,
                badge,
                badge_width - 31.,
                29.,
                13.,
                600,
                WHITE,
                -1,
            );

            let over = self.zone(x + w - 55., edge, 40., 40., Preview);
            p.alpha(
                x + w - 51.,
                edge + 1.,
                35.,
                35.,
                9.,
                0x0c0c0e,
                if over { 0.9 } else { 0.67 },
            );
            glyph(p, '\u{e740}', x + w - 33.5, edge + 18.5, 17., WHITE);
        }
    }
    fn library(&mut self, p: &mut Paint, h: f32, width: f32) {
        let y = h - 211.;
        p.text(
            "Wallpapers",
            LEFT,
            y,
            width - 180.,
            42.,
            20.,
            600,
            WHITE,
            -1,
        );
        self.button(
            p,
            LEFT + width - 139.,
            y,
            139.,
            "Add images",
            Choose,
            false,
            '\u{e710}',
        );
        self.button(
            p,
            LEFT + width - 282.,
            y,
            132.,
            "Add folder",
            Folder,
            false,
            '\u{e8b7}',
        );
        let start = self.gallery * 4;
        self.button(
            p,
            LEFT + width - 521.,
            y,
            137.,
            if self.rotating {
                "Playing"
            } else {
                "Slideshow"
            },
            Nav(6),
            false,
            '\u{e768}',
        );
        if BUILTINS + self.data.images.len() > 4 {
            self.icon(p, LEFT + width - 347., y + 20., '\u{e76b}', Gallery(-1));
            self.icon(p, LEFT + width - 310., y + 20., '\u{e76c}', Gallery(1));
        }
        let tw = (width - 42.) / 4.;
        let iy = y + 60.;
        for i in start..(start + 4).min(BUILTINS + self.data.images.len()) {
            let x = LEFT + (i - start) as f32 * (tw + 14.);
            let sel = i == self.data.theme.wall;
            let over = self.zone(x, iy, tw, 128., Wall(i));
            self.wall(p, i, false, Area(x, iy, tw, 92.), 10., 0);
            if sel || over {
                p.outline(
                    x - 3.,
                    iy - 3.,
                    tw + 6.,
                    98.,
                    13.,
                    2.,
                    if sel { ORANGE } else { DIM },
                );
            }
            if sel {
                p.round(x + tw - 31., iy + 9., 22., 22., 12., ORANGE);
                glyph(p, '\u{e73e}', x + tw - 20., iy + 20., 15., BG);
            }
            p.text(
                &short(self.data.title(i), 19),
                x,
                iy + 100.,
                tw,
                27.,
                14.,
                if sel { 600 } else { 500 },
                if sel { WHITE } else { DIM },
                -1,
            );
        }
    }
    fn inspector(&mut self, p: &mut Paint, x: f32, h: f32) {
        let t = self.data.theme.clone();
        let a = x + 20.;
        p.round(x, TOP, 288., h - TOP - 30., 16., BOX);
        p.outline(x, TOP, 288., h - TOP - 30., 16., 1., STROKE);
        p.text("Appearance", a, 164., 205., 36., 19., 600, WHITE, -1);
        self.icon(p, x + 254., 183., '\u{e72c}', Reset);
        p.rect(a, 214., 248., 1., STROKE);
        p.text("Picture fit", a, 230., 248., 24., 14., 600, WHITE, -1);
        if self.overflow().is_some() {
            if t.focus == 500 {
                p.text(
                    "Drag picture to crop",
                    a + 90.,
                    230.,
                    158.,
                    24.,
                    13.,
                    500,
                    DIM,
                    1,
                );
            } else {
                let hover = self.zone(a + 116., 226., 132., 32., Centre);
                p.text(
                    "Centre picture",
                    a + 116.,
                    230.,
                    132.,
                    24.,
                    13.,
                    550,
                    if hover { WHITE } else { ORANGE },
                    1,
                );
            }
        }
        p.round(a, 265., 248., 39., 9., BG);
        for (i, title) in ["Fill", "Fit", "Stretch"].iter().enumerate() {
            let l = a + 3. + 81. * i as f32;
            let over = self.zone(l, 268., 80., 33., Fit(i));
            let on = t.mode() == i;
            if on || over {
                p.round(l, 268., 80., 33., 7., if on { 0x373940 } else { HOVER })
            }
            p.text(
                title,
                l,
                268.,
                80.,
                33.,
                13.,
                600,
                if on { WHITE } else { DIM },
                0,
            )
        }
        self.stepper(
            p,
            a,
            316.,
            "Dim wallpaper",
            &format!("{}%", t.dim),
            Dim(-1),
            Dim(1),
        );
        self.zone(a + 165., 317., 50., 36., SetDim);
        self.dim_track(p, a, 365., 248., t.dim);
        p.rect(a, 380., 248., 1., STROKE);
        p.text("Wallpaper palette", a, 390., 150., 30., 14., 600, WHITE, -1);
        let hot = self.zone(a + 151., 388., 98., 33., Linked);
        p.round(
            a + 157.,
            391.,
            91.,
            29.,
            8.,
            if hot {
                STROKE
            } else if t.design.linked {
                0x3a2a22
            } else {
                HOVER
            },
        );
        let tc = if t.design.linked { ORANGE } else { DIM };
        glyph(
            p,
            if t.design.linked {
                '\u{e71b}'
            } else {
                '\u{e72e}'
            },
            a + 172.,
            405.,
            14.,
            tc,
        );
        p.text(
            if t.design.linked { "Auto" } else { "Locked" },
            a + 181.,
            391.,
            64.,
            28.,
            13.,
            600,
            tc,
            0,
        );
        let palette = t.palette().map_or(COLORS, |pal| pal.swatches);
        for (i, c) in palette.into_iter().enumerate() {
            let l = a + 5. + 41.3 * i as f32;
            let hot = self.zone(l - 5., 423., 41., 45., Swatch(c));
            if hot || c == t.accent {
                p.outline(
                    l - 3.,
                    428.,
                    37.,
                    37.,
                    19.,
                    1.5,
                    if hot { DIM } else { WHITE },
                );
            }
            p.round(l, 431., 31., 31., 16., c);
            if c == t.accent {
                glyph(
                    p,
                    '\u{e73e}',
                    l + 15.5,
                    446.5,
                    16.,
                    crate::palette::readable(c),
                );
            }
        }
        p.text("Theme accent", a, 471., 124., 32., 14., 500, WHITE, -1);
        let hot = self.zone(a + 128., 470., 120., 34., CustomAccent);
        p.round(a + 131., 471., 117., 32., 7., if hot { STROKE } else { BG });
        p.round(a + 141., 479., 16., 16., 5., t.accent);
        p.font(
            "Consolas",
            &format!("#{:06X}", t.accent),
            a + 167.,
            471.,
            77.,
            32.,
            14.,
            500,
            WHITE,
            -1,
        );
        let font_hot = self.zone(a + 40., 517., 168., 40., Types);
        p.round(
            a,
            517.,
            248.,
            40.,
            8.,
            if font_hot { STROKE } else { HOVER },
        );
        p.tracked(
            FONTS[t.font],
            FONTS[t.font],
            a + 40.,
            519.,
            145.,
            36.,
            17.,
            500,
            0.,
            WHITE,
            0,
        );
        glyph(p, '\u{e70d}', a + 195., 537., 14., DIM);
        self.icon(p, a + 20., 537., '\u{e76b}', Font(-1));
        self.icon(p, a + 228., 537., '\u{e76c}', Font(1));
        self.setting(p, a, 566., "Ambient glow", t.glow, Glow);
        self.setting(p, a, 606., "24-hour clock", t.use24, Format);
        let edit_label = if self.workspace.layer_focus {
            format!("Edit {}", WIDGETS[self.selected])
        } else {
            "Open widget designer".into()
        };
        self.button(
            p,
            a,
            651.,
            248.,
            &edit_label,
            EditWidget(self.selected),
            false,
            '\u{e771}',
        );
        p.rect(a, h - 107., 248., 1., STROKE);
        self.button(
            p,
            a,
            h - 89.,
            248.,
            "Apply wallpaper only",
            Wallpaper,
            false,
            '\u{eb9f}',
        );
    }
    fn setting(&mut self, p: &mut Paint, x: f32, y: f32, s: &str, on: bool, a: Action) {
        p.text(s, x, y, 197., 32., 14., 500, WHITE, -1);
        self.switch(p, x + 210., y + 6., on, a)
    }
    fn stepper(
        &mut self,
        p: &mut Paint,
        x: f32,
        y: f32,
        s: &str,
        val: &str,
        down: Action,
        up: Action,
    ) {
        p.text(s, x, y, 140., 40., 14., 500, WHITE, -1);
        self.icon(p, x + 148., y + 20., '\u{e738}', down);
        self.icon(p, x + 233., y + 20., '\u{e710}', up);
        p.text(val, x + 165., y, 50., 40., 14., 600, WHITE, 0);
    }

    fn widget_controls(&mut self, p: &mut Paint, x: f32, h: f32, width: f32) {
        let t = self.data.theme.clone();
        let a = x + 20.;
        let sel = self.selected;
        p.round(x, TOP, 288., h - TOP - 30., 16., BOX);
        p.text("Widget layers", a, 165., 245., 38., 19., 600, WHITE, -1);
        for (i, name) in WIDGETS.iter().enumerate() {
            let y = 211. + 50. * i as f32;
            let on = t.widgets[i].enabled;
            let over = self.zone(a, y, 248., 45., Select(i));
            p.round(
                a,
                y,
                248.,
                45.,
                10.,
                if i == sel {
                    0x392c25
                } else if over {
                    HOVER
                } else {
                    SIDE
                },
            );
            glyph(
                p,
                ['\u{e917}', '\u{e916}', '\u{e9d5}', '\u{e7fc}', '\u{e9d9}'][i],
                a + 24.,
                y + 22.5,
                21.,
                if i == sel { ORANGE } else { DIM },
            );
            p.text(name, a + 46., y, 146., 45., 15., 600, WHITE, -1);
            self.switch(p, a + 197., y + 12., on, Toggle(i));
        }
        p.rect(a, 474., 248., 1., STROKE);
        p.text(WIDGETS[sel], a, 488., 245., 37., 18., 600, WHITE, -1);
        self.stepper(
            p,
            a,
            535.,
            "Size",
            &format!("{:.0}%", t.widgets[sel].scale * 100.),
            Scale(-1),
            Scale(1),
        );
        self.setting(p, a, 590., "Pin on top", t.widgets[sel].pin, Pin);
        self.button(
            p,
            a,
            636.,
            248.,
            "Design this widget",
            Nav(7),
            false,
            '\u{e771}',
        );
        if self.page == 8 {
            self.icon(p, a + 227., 507., '\u{e72c}', Reset);
            self.button(
                p,
                a,
                h - 90.,
                248.,
                "Change wallpaper",
                Nav(0),
                false,
                '\u{e790}',
            );
            self.shared_styles(p, h, width);
            return;
        }
        if sel == 3 {
            self.button(
                p,
                a,
                h - 90.,
                248.,
                "Gaming HUD settings",
                Nav(5),
                false,
                '\u{e7fc}',
            );
        } else {
            self.icon(p, a + 227., 507., '\u{e72c}', Reset);
        }
        if sel != 3 {
            self.button(
                p,
                a,
                h - 90.,
                248.,
                "Load live layout",
                Pull,
                false,
                '\u{e8b5}',
            );
        } else {
            self.button(
                p,
                LEFT + width - 179.,
                h - 204.,
                179.,
                "Load live layout",
                Pull,
                false,
                '\u{e8b5}',
            );
        }
        p.text(
            "Arrange your desktop",
            LEFT,
            h - 205.,
            width - 185.,
            36.,
            20.,
            600,
            WHITE,
            -1,
        );
        for (i, l) in [
            "Switch on a layer, then drag it in the preview. Show widgets publishes this layout.",
            "Hover to pin or close a widget. The HUD lets clicks pass through by default.",
            "Edit goals and check off tasks on the desktop. Right-click a widget to reopen Studio.",
        ]
        .iter()
        .enumerate()
        {
            p.text(
                l,
                LEFT,
                h - 156. + 30. * i as f32,
                width,
                28.,
                14.,
                400,
                DIM,
                -1,
            );
        }
    }
    fn cards(&mut self, p: &mut Paint, w: f32, h: f32) {
        let saved = self.page == 2;
        if saved {
            self.button(
                p,
                w - 218.,
                78.,
                188.,
                "Save current theme",
                Save,
                true,
                '\u{e74e}',
            );
        }
        let n = if saved { self.data.saved.len() } else { 4 };
        let start = if saved { self.saved_page * 4 } else { 0 };
        p.text(
            if saved {
                "Saved locally. Open a theme to edit it before applying."
            } else {
                "Pick a starting layout. Customize the design before it goes live."
            },
            LEFT,
            132.,
            w - 275.,
            32.,
            15.,
            400,
            DIM,
            -1,
        );
        if n == 0 {
            crate::logo::draw_logo(p, (w + 198.) / 2. - 37., h * 0.39, 74.);
            p.text(
                "Create your first theme",
                198.,
                h * 0.39 + 96.,
                w - 198.,
                42.,
                24.,
                600,
                WHITE,
                0,
            );
            p.text(
                "Save your current wallpaper, colours and widget layout together.",
                198.,
                h * 0.39 + 145.,
                w - 198.,
                28.,
                15.,
                400,
                DIM,
                0,
            );
            self.button(
                p,
                (w + 198.) / 2. - 90.,
                h * 0.39 + 203.,
                180.,
                "Save theme",
                Save,
                true,
                '\u{e710}',
            );
            return;
        }
        if saved && n > 4 {
            self.icon(p, w - 91., 148., '\u{e76b}', Gallery(-1));
            self.icon(p, w - 50., 148., '\u{e76c}', Gallery(1));
        }
        let cw = (w - LEFT - 54.) / 2.;
        let ch = (h - 242.) / 2.;
        for i in start..(start + 4).min(n) {
            let (name, t) = if saved {
                self.data.saved[i].clone()
            } else {
                (
                    ["Minimal", "Study", "Work", "Gaming"][i].to_string(),
                    Theme::preset(i),
                )
            };
            let x = LEFT + ((i - start) % 2) as f32 * (cw + 24.);
            let y = 187. + ((i - start) / 2) as f32 * (ch + 20.);
            let over = self.zone(x, y, cw, ch, if saved { Load(i) } else { Preset(i) });
            p.round(x, y, cw, ch, 15., if over { HOVER } else { BOX });
            self.wall(
                p,
                t.wall,
                false,
                Area(x + 9., y + 9., cw - 18., ch - 91.),
                10.,
                0,
            );
            if over {
                p.outline(x, y, cw, ch, 15., 1.5, ORANGE);
            }
            p.round(x + 22., y + ch - 59., 11., 11., 6., t.accent);
            p.text(
                &short(&name, 32),
                x + 44.,
                y + ch - 72.,
                cw - 112.,
                34.,
                19.,
                600,
                WHITE,
                -1,
            );
            let list = t
                .widgets
                .iter()
                .enumerate()
                .filter(|(_, v)| v.enabled)
                .map(|(i, _)| WIDGETS[i])
                .collect::<Vec<_>>()
                .join("   ·   ");
            p.text(
                if list.is_empty() {
                    "Wallpaper only"
                } else {
                    &list
                },
                x + 44.,
                y + ch - 42.,
                cw - 110.,
                28.,
                13.,
                400,
                DIM,
                -1,
            );
            if saved {
                self.icon(p, x + cw - 36., y + ch - 40., '\u{e74d}', Del(i))
            } else {
                glyph(p, '\u{e72a}', x + cw - 34., y + ch - 40., 23., ORANGE)
            }
        }
    }
    fn settings(&mut self, p: &mut Paint, w: f32) {
        let width = w - LEFT - 30.;
        for (i, (title, sub, a, label)) in [
            (
                "Launch animation",
                "Play the intro when Windows animations are enabled. Esc skips it.",
                Opening,
                "",
            ),
            (
                "Start widgets at sign-in",
                "Launch only the last published layout when you sign in to Windows.",
                Startup,
                "",
            ),
            (
                "Replay animation",
                "Watch the opening sequence again.",
                Replay,
                "Play",
            ),
            (
                "Windows personalization",
                "Manage Windows colours, sounds and system themes in Settings.",
                ShowWindows,
                "Open settings",
            ),
            (
                "Current wallpaper",
                "Copy your current Windows picture into the local gallery.",
                Action::ChooseCurrent,
                "Import current",
            ),
            (
                "Wallpaper backup",
                "Restore the previous static wallpaper on each display.",
                Undo,
                "Undo",
            ),
        ]
        .iter()
        .enumerate()
        {
            let y = 148. + 94. * i as f32;
            p.round(LEFT, y, width, 81., 13., BOX);
            p.text(
                title,
                LEFT + 22.,
                y + 10.,
                width - 230.,
                29.,
                16.,
                600,
                WHITE,
                -1,
            );
            p.text(
                sub,
                LEFT + 22.,
                y + 40.,
                width - 223.,
                28.,
                14.,
                400,
                DIM,
                -1,
            );
            if i < 2 {
                self.switch(
                    p,
                    LEFT + width - 67.,
                    y + 30.,
                    if i == 0 {
                        self.data.intro
                    } else {
                        self.startup
                    },
                    *a,
                )
            } else if *a != Undo || self.undo {
                self.button(p, LEFT + width - 176., y + 21., 154., label, *a, false, ' ')
            } else {
                p.text("No backup yet", w - 210., y, 153., 81., 14., 500, DIM, 1)
            }
        }
        let about = concat!(
            "Forge UI   /   ",
            env!("CARGO_PKG_VERSION"),
            "      ·      Native Rust   +   Direct2D      ·      Local storage only"
        );
        p.text(about, LEFT, 732., width, 35., 14., 500, DIM, -1);
    }
    pub fn move_widget(&mut self, i: usize, dx: f32, dy: f32) {
        let Area(_, _, w, h) = self.monitor;
        let (ww, hh) = widget::size(i, &self.data.theme);
        let b = &mut self.data.theme.widgets[i];
        let z = ((w / self.screen.0).min(h / self.screen.1) * b.scale)
            .min(w / ww)
            .min(h / hh);
        b.x = (b.x + dx / (w - ww * z).max(1.)).clamp(0., 1.);
        b.y = (b.y + dy / (h - hh * z).max(1.)).clamp(0., 1.);
        self.selected = i;
    }
    pub fn act(&mut self, h: HWND, a: Action) -> Result<(), String> {
        use crate::system::*;
        let a = if a == StartLive && self.page == 5 {
            PublishHud
        } else {
            a
        };
        if self.busy() {
            return Ok(());
        }
        if a == Dismiss {
            self.workspace.modal = Overlay::Closed;
            return Ok(());
        }
        if self.workspace.modal != Overlay::Closed && matches!(a, UndoEdit | RedoEdit) {
            return Ok(());
        }
        if !matches!(a, Support(_) | None) {
            self.workspace.modal = Overlay::Closed;
        }
        let selected = self.selected;
        let before = self
            .designer
            .drag_start
            .take()
            .unwrap_or_else(|| self.data.theme.clone());
        let mut msg = "";
        match a {
            Review => {
                self.workspace.can_restore = desktop::inspect().is_ok();
                self.workspace.modal = Overlay::Apply;
                return Ok(());
            }
            Types => {
                self.workspace.modal = Overlay::Fonts;
                return Ok(());
            }
            Compare | Dismiss => return Ok(()),
            BrowseWidgets => {
                self.workspace.gallery_open = true;
                self.workspace.active_only = false;
                return Ok(());
            }
            AllWidgets | ActiveWidgets => {
                self.workspace.active_only = a == ActiveWidgets;
                return Ok(());
            }
            Guides => {
                self.workspace.guides ^= true;
                return Ok(());
            }
            Pair(index) => {
                let t = &mut self.data.theme;
                let font = crate::paint::fonts::PAIRS[index].1;
                if self.page == 7 {
                    let l = &mut t.design.layers[selected];
                    l.family = Option::None;
                    l.font = Some(font);
                    l.support_font = Option::None;
                } else {
                    t.font = font;
                    for l in &mut t.design.layers {
                        l.font = Option::None;
                        l.family = Option::None;
                        l.support_font = Option::None;
                    }
                }
            }
            Support(delta) => {
                let t = &mut self.data.theme;
                let current = t.style(0).support();
                let idx = FONTS.iter().position(|&f| f == current).unwrap_or(16);
                t.design.layers[0].support_font =
                    Some((idx as i32 + delta).rem_euclid(FONTS.len() as i32) as usize);
            }
            SetDim => {
                if let Some(val) = dialog::ask(
                    "Wallpaper dimming",
                    "Enter a percentage from 0 to 80",
                    &self.data.theme.dim.to_string(),
                    2,
                ) {
                    self.data.theme.dim = val
                        .trim()
                        .parse::<u8>()
                        .ok()
                        .filter(|v| *v <= 80)
                        .ok_or("Use a value from 0 to 80.")?;
                }
            }
            DimSlider | Reframe => {}
            Centre => self.data.theme.focus = 500,
            Style(k) => {
                for i in 0..5 {
                    self.data.theme.choose_look(i, k)
                }
            }
            Blank => {
                self.data.theme = Theme::default();
                for b in &mut self.data.theme.widgets {
                    b.enabled = false
                }
                self.selected = 0;
                self.gallery = 0;
            }
            EditWidget(i) => {
                self.selected = i;
                self.page = 7;
                self.workspace.gallery_open = false;
                self.designer.role = 0;
                self.preview = false;
            }
            UndoEdit | RedoEdit => {
                self.restore_edit(a == RedoEdit);
                self.message.clear();
            }
            Edit(change) => {
                msg = self.change_style(h, change)?;
            }
            Linked => {
                let t = &mut self.data.theme;
                t.design.linked ^= true;
                if t.design.linked {
                    if let Some(p) = t.palette() {
                        t.accent = p.accent;
                    }
                    msg = "Accent follows your wallpaper";
                } else {
                    msg = "Accent locked across wallpaper changes";
                }
            }
            Swatch(c) => {
                self.data.theme.accent = c;
                self.data.theme.design.linked = false;
            }
            Nav(n) => {
                self.page = n;
                self.workspace.gallery_open = false;
                self.workspace.layer_focus = false;
                if n == 5 {
                    self.selected = 3;
                } else if n == 7 {
                    self.designer.role = 0;
                }
                self.preview = false;
                self.saved_page = 0;
                self.gallery = self.data.theme.wall / 4;
            }
            HudStyle(i) => self.data.theme.hud.style = i,
            HudAlpha(d) => {
                self.data.theme.hud.opacity =
                    (self.data.theme.hud.opacity as i32 + d * 10).clamp(10, 100) as u8
            }
            PassThrough => self.data.theme.hud.pass_through ^= true,
            Place(n) => {
                let b = &mut self.data.theme.widgets[3];
                b.x = if n % 2 == 0 { 0.015 } else { 0.985 };
                b.y = if n < 2 { 0.022 } else { 0.978 };
            }
            PublishHud => {
                let mut t = self.data.theme.clone();
                for (i, b) in t.widgets.iter_mut().enumerate() {
                    b.enabled = i == 3;
                }
                let Some(switch) = Handoff::prepare(h, &self.dir)? else {
                    return Ok(());
                };
                switch.publish(&self.dir, &t)?;
                msg = "Gaming HUD published  ·  Stop from the sidebar";
            }
            AddSlide(i) => {
                let queue = &mut self.data.theme.rotation;
                if let Some(n) = queue.iter().position(|&v| v == i) {
                    queue.remove(n);
                } else {
                    queue.push(i);
                }
            }
            Interval(n) => self.data.theme.interval = n,
            AllSlides => {
                self.data.theme.rotation = (0..BUILTINS + self.data.images.len()).collect()
            }
            ClearSlides => self.data.theme.rotation.clear(),
            StartSlides => {
                let t = &self.data.theme;
                if t.rotation.len() < 2 {
                    return Err("Select at least two pictures.".into());
                }
                if !confirm(
                    h,
                    "Start wallpaper rotation?",
                    &format!(
                        "Change the Windows wallpaper on all displays every {} seconds? The slideshow continues after Studio closes. Stop it here or use Undo wallpaper to restore the previous picture.",
                        t.interval
                    ),
                ) {
                    return Ok(());
                }
                let paths = t
                    .rotation
                    .iter()
                    .map(|&i| self.data.render(&self.dir, i))
                    .collect::<Result<Vec<_>, _>>()?;
                crate::rotation::start(&self.dir, paths, t.fit, t.interval)?;
                self.rotating = true;
                self.undo = true;
                msg = "Slideshow started";
            }
            StopSlides => {
                crate::rotation::stop(&self.dir)?;
                self.rotating = false;
                msg = "Rotation stopped  ·  Current picture kept";
            }
            Preview => self.preview = true,
            Back => self.preview = false,
            Choose | ChooseCurrent | Folder => {
                let files = if a == Folder {
                    choose_folder(h)?.into_iter().collect()
                } else if a == ChooseCurrent {
                    vec![desktop::current()?]
                } else {
                    choose(h)
                };
                return self.import_files(h, files);
            }
            Gallery(d) => {
                let (target, count) = if self.page == 2 {
                    (&mut self.saved_page, self.data.saved.len())
                } else {
                    (&mut self.gallery, BUILTINS + self.data.images.len())
                };
                *target = (*target as i32 + d).rem_euclid(count.div_ceil(4).max(1) as i32) as usize
            }
            Wall(i) => {
                if i != self.data.theme.wall && motion_enabled() {
                    self.dissolve = Some((
                        self.data.theme.wall,
                        self.data.theme.anchor(),
                        Instant::now(),
                    ));
                }
                self.data.select(i);
                self.workspace.layer_focus = false;
                self.gallery = i / 4;
            }
            Accent(i) => {
                if self.page == 5 {
                    self.data.theme.design.layers[3].accent = Some(COLORS[i]);
                } else {
                    self.data.theme.accent = COLORS[i];
                    self.data.theme.design.linked = false;
                }
            }
            CustomAccent => {
                if let Some(s) = dialog::ask(
                    "Widget accent",
                    "Enter a six-digit hex colour",
                    &format!(
                        "#{:06X}",
                        if self.page == 5 {
                            self.data.theme.style(3).accent
                        } else {
                            self.data.theme.accent
                        }
                    ),
                    7,
                ) {
                    let hex = s.trim().trim_start_matches('#');
                    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                        return Err("Use six hex digits, for example #FF874C.".into());
                    }
                    let rgb = u32::from_str_radix(hex, 16).map_err(|e| e.to_string())?;
                    if self.page == 5 {
                        self.data.theme.design.layers[3].accent = Some(rgb);
                    } else {
                        self.data.theme.accent = rgb;
                        self.data.theme.design.linked = false;
                    }
                }
            }
            Font(d) => {
                if self.page == 5 {
                    self.change_style(h, designer::Edit::Font(d))?;
                } else {
                    self.data.theme.font =
                        (self.data.theme.font as i32 + d).rem_euclid(FONTS.len() as i32) as usize;
                }
            }
            Dim(d) => self.data.theme.dim = (self.data.theme.dim as i32 + d * 5).clamp(0, 80) as u8,
            Glow if self.page == 5 => {
                self.change_style(h, designer::Edit::Glow)?;
            }
            Glow => self.data.theme.glow ^= true,
            Format => self.data.theme.use24 ^= true,
            Fit(i) => {
                self.data.theme.fit =
                    [desktop::Fit::Fill, desktop::Fit::Fit, desktop::Fit::Stretch][i]
            }
            Select(i) | Move(i) => {
                self.workspace.layer_focus = true;
                self.selected = i;
                self.designer.role = 0;
            }
            Toggle(i) => {
                self.selected = i;
                self.data.theme.widgets[i].enabled ^= true
            }
            Scale(d) => {
                let b = &mut self.data.theme.widgets[selected];
                b.scale = ((b.scale * 10.).round() + d as f32).clamp(7., 16.) / 10.;
            }
            Pin => self.data.theme.widgets[selected].pin ^= true,
            Reset => {
                if matches!(self.page, 1 | 8) {
                    let b = &mut self.data.theme.widgets[selected];
                    let Placement { x, y, .. } = Theme::default().widgets[selected];
                    b.x = x;
                    b.y = y;
                } else {
                    let t = &mut self.data.theme;
                    t.glow = true;
                    t.font = Theme::default().font;
                    t.design.linked = true;
                    t.dim = 0;
                    t.focus = 500;
                    t.fit = desktop::Fit::Fill;
                    t.use24 = true;
                    let wall = t.wall;
                    self.data.select(wall);
                }
            }
            Save => {
                if let Some(n) = dialog::ask(
                    "Save theme",
                    "Name this desktop layout",
                    self.data.title(self.data.theme.wall),
                    36,
                ) {
                    if n.trim().is_empty() {
                        return Err("Give the theme a name.".into());
                    }
                    self.data.saved.insert(
                        0,
                        (n.trim().to_string(), {
                            let mut t = self.data.theme.clone();
                            if self.page == 5 {
                                for (i, b) in t.widgets.iter_mut().enumerate() {
                                    b.enabled = i == 3;
                                }
                            }
                            t
                        }),
                    );
                    self.saved_page = 0;
                    msg = "Saved to My themes";
                }
            }
            Load(i) | Preset(i) => {
                self.data.theme = if a == Load(i) {
                    self.data.saved[i].1.clone()
                } else {
                    Theme::preset(i)
                };
                self.gallery = self.data.theme.wall / 4;
                self.page = 0;
                self.selected = self
                    .data
                    .theme
                    .widgets
                    .iter()
                    .position(|v| v.enabled)
                    .unwrap_or(0);
                if a == Preset(3) {
                    self.page = 5;
                }
                msg = "Preview loaded  ·  Apply when ready";
            }
            Del(i) => {
                if confirm(
                    h,
                    "Remove this saved theme?",
                    "Your current draft and images will stay in your library.",
                ) {
                    self.data.saved.remove(i);
                    self.saved_page = self
                        .saved_page
                        .min(self.data.saved.len().saturating_sub(1) / 4);
                }
            }
            Apply | Wallpaper => {
                let t = &self.data.theme;
                let note = if a == Wallpaper {
                    "Only the static background and picture fit will change. Live widgets are unaffected."
                } else {
                    "The background and picture fit will change on every monitor. Your widget layout will run on the main display."
                };
                if !confirm(
                    h,
                    "Apply to Windows?",
                    &format!(
                        "{note}\n\nUse Undo wallpaper to restore the previous static background."
                    ),
                ) {
                    return Ok(());
                }
                let switch = if a == Apply && t.widgets.iter().any(|w| w.enabled) {
                    let Some(switch) = Handoff::prepare(h, &self.dir)? else {
                        return Ok(());
                    };
                    Some(switch)
                } else {
                    Option::None
                };
                let path = self.data.output(&self.dir)?;
                desktop::apply(&path, t.fit, &self.dir)?;
                self.undo = desktop::can_undo(&self.dir);
                self.workspace.applied = true;
                self.workspace.reference = t.clone();
                for placement in &mut self.workspace.reference.widgets {
                    placement.enabled = false;
                }
                if a == Apply {
                    (if let Some(switch) = switch {
                        switch.publish(&self.dir, t)
                    } else {
                        publish(&self.dir, t)
                    })
                    .map_err(|e| format!("Wallpaper applied. Widget error: {e}"))?;
                    self.workspace.reference = t.clone();
                } else if self.live
                    && let Ok(live) = Theme::load_live(&self.dir)
                {
                    // Wallpaper-only preserves the separately published widget layout.
                    let reference = &mut self.workspace.reference;
                    reference.widgets = live.widgets;
                    reference.design.layers = live.design.layers;
                    reference.hud = live.hud;
                    reference.accent = live.accent;
                    reference.glow = live.glow;
                    reference.font = live.font;
                    reference.use24 = live.use24;
                }
                msg = if a == Apply {
                    "Desktop applied"
                } else {
                    "Wallpaper applied"
                };
            }
            Publish | StartLive => {
                if self.data.theme.widgets.iter().any(|b| b.enabled) {
                    let Some(switch) = Handoff::prepare(h, &self.dir)? else {
                        return Ok(());
                    };
                    switch.publish(&self.dir, &self.data.theme)?;
                } else {
                    publish(&self.dir, &self.data.theme)?;
                }
                msg = if self.data.theme.widgets.iter().any(|b| b.enabled) {
                    "Widget layout published"
                } else {
                    "No layers enabled  ·  Widgets stopped"
                };
            }
            Stop => {
                stop();
                msg = "Widgets stopped";
            }
            Pull => {
                let t =
                    Theme::load_live(&self.dir).map_err(|_| "Publish a widget layout first.")?;
                self.data.theme.widgets = t.widgets;
                self.data.theme.hud = t.hud;
                self.data.theme.design.layers = t.design.layers;
                msg = "Live positions, pins and layer styles loaded";
            }
            Undo => {
                if confirm(h, "Restore wallpaper?", desktop::undo_prompt(&self.dir)) {
                    desktop::undo(&self.dir)?;
                    self.workspace.applied = false;
                    self.workspace.reference = self.data.theme.clone();
                    self.undo = desktop::can_undo(&self.dir);
                    msg = "Previous wallpaper restored";
                }
            }
            ShowWindows => open_windows()?,
            Startup => {
                if !self.startup && !self.dir.join("live.json").exists() {
                    return Err("Show a widget layout first.".into());
                }
                self.startup = startup(Some(!self.startup))?;
            }
            Opening => self.data.intro ^= true,
            None | Replay => return Ok(()),
        }
        if self.data.theme.design.scene.is_none() {
            self.data.resolve_design(&self.dir, self.screen);
        }
        if !matches!(a, UndoEdit | RedoEdit) && self.data.theme != before {
            self.remember(before);
        }
        self.data.save(&self.dir)?;
        if !msg.is_empty() {
            self.toast(msg)
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn gaming_and_slideshow_drafts_roundtrip() {
    let dir = std::env::temp_dir().join(format!("forge-gaming-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut ui = StudioWindow::open(dir.clone(), true).unwrap();
    let h = std::ptr::null_mut();
    for op in [
        Nav(5),
        HudStyle(0),
        Scale(-1),
        HudAlpha(-1),
        PassThrough,
        Glow,
        Place(2),
        Font(1),
        Accent(1),
        Nav(6),
        AllSlides,
        ClearSlides,
        AddSlide(7),
        AddSlide(1),
        AddSlide(1),
        AddSlide(4),
        Interval(10),
    ] {
        ui.act(h, op).unwrap();
    }
    let saved = Studio::open(&dir).unwrap();
    let t = saved.theme;
    assert_eq!(t.hud.style, 0);
    let hud = t.style(3);
    assert!(!t.hud.pass_through && !hud.glow && t.widgets[3].pin);
    assert_eq!(t.hud.opacity, 70);
    assert_eq!(hud.accent, COLORS[1]);
    assert_eq!(hud.font, Theme::default().font + 1);
    // Gaming edits are independent. Other widgets keep the theme defaults.
    assert!(t.glow && t.style(0).glow);
    assert_eq!(t.font, Theme::default().font);
    assert_eq!(t.accent, t.palette().unwrap().accent);
    assert_eq!(t.widgets[3].scale, 0.9);
    assert!(t.widgets[3].x < 0.05 && t.widgets[3].y > 0.95);
    assert_eq!(t.rotation, vec![7, 4]);
    assert_eq!(t.interval, 10);
    assert!(!dir.join("live.json").exists());
    std::fs::remove_file(dir.join("studio.json")).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[cfg(test)]
#[test]
fn import_layout_publish_and_reopen() {
    let dir = std::env::temp_dir().join(format!("forge-studio-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let original = dir.join("input.png");
    let img = image::RgbImage::from_pixel(120, 80, image::Rgb([160, 80, 40]));
    img.save(&original).unwrap();
    let mut ui = StudioWindow::open(dir.clone(), true).unwrap();
    ui.data.import(&dir, &original).unwrap();
    let h = std::ptr::null_mut();
    ui.act(h, Dim(1)).unwrap();
    ui.act(h, Fit(1)).unwrap();
    ui.act(h, Toggle(1)).unwrap();
    ui.act(h, Scale(1)).unwrap();
    ui.monitor = Area(0., 0., 800., 450.);
    ui.move_widget(1, 10000., 10000.);
    ui.data.theme.save_live(&dir).unwrap();
    ui.data.saved.push(("Test".into(), ui.data.theme.clone()));
    ui.data.save(&dir).unwrap();
    let state = Studio::open(&dir).unwrap();
    let live = Theme::load_live(&dir).unwrap();
    assert_eq!(state.saved.len(), 1);
    assert!(live.widgets[1].enabled);
    assert_eq!(live.widgets[1].x, 1.);
    assert_eq!(live.widgets[1].y, 1.);
    assert_eq!(state.theme.fit, desktop::Fit::Fit);
    let out = state.output(&dir).unwrap();
    assert_eq!(
        image::open(out).unwrap().to_rgb8().get_pixel(0, 0).0,
        [152, 76, 38]
    );
    assert_eq!(image::open(&original).unwrap().to_rgb8(), img);
    for entry in std::fs::read_dir(&dir).unwrap() {
        std::fs::remove_file(entry.unwrap().path()).unwrap();
    }
    std::fs::remove_dir(&dir).unwrap();
}

impl StudioWindow {
    fn segment(
        &mut self,
        p: &mut Paint,
        x: f32,
        y: f32,
        width: f32,
        items: &[(&str, Action)],
        current: usize,
    ) {
        p.round(x, y, width, 38., 10., BG);
        let part = (width - 6.) / items.len() as f32;
        for (i, (s, a)) in items.iter().enumerate() {
            let left = x + 3. + part * i as f32;
            let hover = self.zone(left, y + 3., part, 32., *a);
            if i == current || hover {
                p.round(
                    left,
                    y + 3.,
                    part,
                    32.,
                    8.,
                    if i == current { 0x393a41 } else { HOVER },
                );
            }
            p.text(
                s,
                left,
                y + 3.,
                part,
                32.,
                13.,
                600,
                if i == current { WHITE } else { DIM },
                0,
            );
        }
    }
    fn gaming(&mut self, p: &mut Paint, w: f32, h: f32) {
        let t = self.data.theme.clone();
        let cfg = t.widgets[3];
        let hud_style = t.style(3);
        let panel = w - 322.;
        let x = panel + 20.;
        let width = panel - LEFT - 22.;
        self.button(
            p,
            w - 341.,
            78.,
            141.,
            "Save theme",
            Save,
            false,
            '\u{e74e}',
        );
        self.button(
            p,
            w - 189.,
            78.,
            159.,
            "Launch HUD",
            PublishHud,
            true,
            '\u{e768}',
        );
        let ratio = self.screen.0 / self.screen.1;
        let mh = (width / ratio).min(h - 436.);
        let mw = mh * ratio;
        self.monitor = Area(LEFT + (width - mw) / 2., TOP, mw, mh);
        self.draw_monitor(p);
        let y = TOP + mh + 18.;
        // The detailed panel gets its own column. Each style uses the live renderer.
        let detailed = t.hud.style == 2;
        let base = p.scale;
        if detailed {
            p.transform(base, base * LEFT, base * (y + 5.));
            crate::hud::draw(p, &t);
        } else {
            p.round(LEFT, y, width, 78., 13., BOX);
            p.text(
                "Overlay",
                LEFT + 18.,
                y + 9.,
                100.,
                28.,
                16.,
                600,
                WHITE,
                -1,
            );
            p.text(
                "Detail view",
                LEFT + 18.,
                y + 37.,
                105.,
                25.,
                13.,
                400,
                DIM,
                -1,
            );
            let (uw, uh) = crate::hud::size(t.hud.style);
            let z = (1.2_f32).min((width - 155.) / uw).min(66. / uh);

            p.transform(
                base * z,
                base * (LEFT + width - uw * z - 18.),
                base * (y + 39. - uh * z / 2.),
            );
            crate::hud::draw(p, &t);
        }
        p.transform(base, 0., 0.);
        let s = crate::telemetry::latest();
        let values = crate::hud::values();
        let cy = y + 98.;
        let cw = if detailed {
            (width - 291.) / 2.
        } else {
            (width - 30.) / 4.
        };
        for (j, (title, idx, color)) in [
            ("GPU load", 1, 0x8ce2c2),
            ("GPU temp", 2, 0xffac70),
            ("CPU load", 3, 0xb7a5ff),
            ("Memory", 4, 0x84c3f8),
        ]
        .into_iter()
        .enumerate()
        {
            let l = if detailed {
                LEFT + 281. + (j % 2) as f32 * (cw + 10.)
            } else {
                LEFT + j as f32 * (cw + 10.)
            };
            let cy = if detailed && j < 2 { y - 3. } else { cy };
            p.round(l, cy, cw, 96., 13., BOX);
            p.round(l + 14., cy + 16., 6., 6., 3., color);
            p.text(title, l + 28., cy + 6., cw - 33., 26., 13., 500, DIM, -1);
            p.text(
                &values[idx],
                l + 14.,
                cy + 30.,
                cw - 20.,
                38.,
                23.,
                600,
                WHITE,
                -1,
            );
            let mut last: Option<(f32, f32)> = Option::None;
            for (k, entry) in self.history.iter().enumerate() {
                let value = [
                    entry.hardware.gpu,
                    entry.hardware.temp,
                    entry.hardware.cpu,
                    entry.ram,
                ][j];
                let Some(v) = value else {
                    last = Option::None;
                    continue;
                };
                let xx = l + cw
                    - 14.
                    - (self.history.len() - k - 1) as f32 * (cw - 28.)
                        / self.history.len().saturating_sub(1).max(1) as f32;
                let yy = cy + 85. - v.clamp(0., 100.) * 0.17;
                if let Some((x0, y0)) = last {
                    p.line(x0, y0, xx, yy, 1.6, color);
                }
                last = Some((xx, yy));
            }
            if let Some((lx, ly)) = last {
                p.round(lx - 2., ly - 2., 4., 4., 2., color);
            }
        }
        let status = if s.sequence == 0 {
            "Reading Windows performance counters…"
        } else {
            "FPS starts when you launch the HUD and follows the active app. A dash means no reading."
        };
        p.text(status, LEFT, cy + 101., width, 24., 13., 400, DIM, -1);
        p.text(
            "Launch replaces live widgets. Use borderless mode for games.",
            LEFT,
            cy + 124.,
            width,
            25.,
            13.,
            400,
            DIM,
            -1,
        );
        p.round(panel, TOP, 292., h - TOP - 30., 15., BOX);
        p.outline(panel, TOP, 292., h - TOP - 30., 15., 1., STROKE);
        p.text("Overlay style", x, 161., 250., 38., 19., 600, WHITE, -1);
        self.segment(
            p,
            x,
            209.,
            252.,
            &[
                ("FPS", HudStyle(0)),
                ("Compact", HudStyle(1)),
                ("Panel", HudStyle(2)),
            ],
            t.hud.style,
        );
        self.stepper(
            p,
            x,
            258.,
            "Size",
            &format!("{:.0}%", cfg.scale * 100.),
            Scale(-1),
            Scale(1),
        );
        self.stepper(
            p,
            x,
            301.,
            "Opacity",
            &format!("{}%", t.hud.opacity),
            HudAlpha(-1),
            HudAlpha(1),
        );
        p.text("Position", x, 354., 200., 24., 14., 600, WHITE, -1);
        for j in 0..4 {
            let left = x + j as f32 * 65.;
            let on = (cfg.x - if j % 2 == 0 { 0.015 } else { 0.985 }).abs() < 0.01
                && (cfg.y - if j < 2 { 0.022 } else { 0.978 }).abs() < 0.01;
            let hover = self.zone(left, 387., 56., 38., Place(j));
            p.round(
                left,
                387.,
                56.,
                38.,
                8.,
                if on {
                    0x483024
                } else if hover {
                    STROKE
                } else {
                    HOVER
                },
            );
            p.outline(
                left + 14.,
                397.,
                28.,
                18.,
                3.,
                1.,
                if on { ORANGE } else { DIM },
            );
            p.round(
                left + if j % 2 == 0 { 17. } else { 30. },
                if j < 2 { 400. } else { 408. },
                9.,
                4.,
                1.,
                if on { ORANGE } else { DIM },
            );
        }
        p.text("Accent", x, 440., 105., 23., 14., 600, WHITE, -1);
        let over = self.zone(x + 155., 433., 97., 34., CustomAccent);
        p.round(
            x + 157.,
            438.,
            95.,
            26.,
            6.,
            if over { STROKE } else { HOVER },
        );
        p.text(
            &format!("#{:06X}", hud_style.accent),
            x + 157.,
            438.,
            95.,
            26.,
            13.,
            600,
            DIM,
            0,
        );
        for (j, c) in COLORS.iter().enumerate() {
            let xx = x + 3. + 43.3 * j as f32;
            let hover = self.zone(xx - 3., 470., 37., 39., Accent(j));
            p.round(xx, 475., 29., 29., 15., *c);
            if *c == hud_style.accent || hover {
                p.outline(xx - 3., 472., 35., 35., 18., 1.5, *c);
            }
        }
        p.text("Typeface", x, 520., 160., 25., 14., 600, WHITE, -1);
        p.round(x, 553., 252., 40., 9., HOVER);
        p.font(
            hud_style.typeface(),
            &short(hud_style.typeface(), 18),
            x + 40.,
            553.,
            172.,
            40.,
            16.,
            500,
            WHITE,
            0,
        );
        self.icon(p, x + 20., 573., '\u{e76b}', Font(-1));
        self.icon(p, x + 232., 573., '\u{e76c}', Font(1));
        self.setting(p, x, 607., "Ambient glow", hud_style.glow, Glow);
        self.setting(p, x, 650., "Pin on top", cfg.pin, Pin);
        self.setting(p, x, 693., "Click-through", t.hud.pass_through, PassThrough);
        p.text(
            "Drag in the preview to fine-tune.",
            x,
            739.,
            255.,
            24.,
            13.,
            400,
            DIM,
            -1,
        );
    }
    fn slides(&mut self, p: &mut Paint, w: f32, h: f32) {
        let t = self.data.theme.clone();
        let side = w - 334.;
        let a = side + 21.;
        let width = side - LEFT - 22.;
        let n = BUILTINS + self.data.images.len();
        self.button(
            p,
            w - 385.,
            78.,
            172.,
            "Import images",
            Choose,
            false,
            '\u{e710}',
        );
        if self.rotating {
            self.button(
                p,
                w - 199.,
                78.,
                169.,
                "Stop slideshow",
                StopSlides,
                true,
                '\u{e71a}',
            );
        } else {
            self.button(
                p,
                w - 199.,
                78.,
                169.,
                "Start slideshow",
                StartSlides,
                true,
                '\u{e768}',
            );
        }
        p.text(
            "Select pictures in playback order",
            LEFT,
            TOP,
            width - 204.,
            34.,
            16.,
            600,
            WHITE,
            -1,
        );
        let end = LEFT + width;
        self.icon(p, end - 135., TOP + 17., '\u{e76b}', Gallery(-1));
        self.icon(p, end - 17., TOP + 17., '\u{e76c}', Gallery(1));
        p.text(
            &format!("{}  /  {}", self.gallery + 1, n.div_ceil(4)),
            end - 113.,
            TOP,
            74.,
            34.,
            13.,
            600,
            DIM,
            0,
        );
        let cw = (width - 18.) / 2.;
        let ch = (h - 261.) / 2.;
        for i in self.gallery * 4..(self.gallery * 4 + 4).min(n) {
            let x = LEFT + (i % 2) as f32 * (cw + 18.);
            let y = 197. + ((i % 4) / 2) as f32 * (ch + 17.);
            let over = self.zone(x, y, cw, ch, AddSlide(i));
            let sel = t.rotation.iter().position(|&j| j == i);
            p.round(x, y, cw, ch, 14., if over { HOVER } else { BOX });
            self.wall(
                p,
                i,
                false,
                Area(x + 7., y + 7., cw - 14., ch - 64.),
                10.,
                0,
            );
            if sel.is_some() || over {
                p.outline(
                    x,
                    y,
                    cw,
                    ch,
                    14.,
                    1.8,
                    if sel.is_some() { ORANGE } else { DIM },
                );
            }
            p.text(
                &short(self.data.title(i), 28),
                x + 18.,
                y + ch - 53.,
                cw - 80.,
                46.,
                16.,
                600,
                WHITE,
                -1,
            );
            p.round(
                x + cw - 47.,
                y + ch - 43.,
                27.,
                27.,
                14.,
                if sel.is_some() { ORANGE } else { STROKE },
            );
            p.text(
                &sel.map(|j| (j + 1).to_string())
                    .unwrap_or_else(|| "+".into()),
                x + cw - 47.,
                y + ch - 43.,
                27.,
                27.,
                14.,
                650,
                if sel.is_some() { BG } else { WHITE },
                0,
            );
        }
        p.round(side, TOP, 304., h - TOP - 30., 16., BOX);
        p.text("Playback", a, 163., 176., 40., 19., 600, WHITE, -1);
        let state = if self.rotating { "Playing" } else { "Stopped" };
        let color = if self.rotating { 0x76dabc } else { DIM };
        p.round(a + 177., 178., 7., 7., 4., color);
        p.text(state, a + 191., 162., 80., 40., 13., 600, color, -1);
        p.rect(a, 214., 262., 1., STROKE);
        p.text(
            "Change picture every",
            a,
            232.,
            262.,
            28.,
            15.,
            600,
            WHITE,
            -1,
        );
        self.segment(
            p,
            a,
            270.,
            262.,
            &[("10 seconds", Interval(10)), ("15 seconds", Interval(15))],
            if t.interval == 10 { 0 } else { 1 },
        );
        p.text("Picture fit", a, 325., 262., 28., 15., 600, WHITE, -1);
        self.segment(
            p,
            a,
            362.,
            262.,
            &[("Fill", Fit(0)), ("Fit", Fit(1)), ("Stretch", Fit(2))],
            t.mode(),
        );
        self.stepper(
            p,
            a,
            411.,
            "Dim pictures",
            &format!("{}%", t.dim),
            Dim(-1),
            Dim(1),
        );
        p.rect(a, 467., 262., 1., STROKE);
        p.text(
            &format!("Queue   ·   {}", t.rotation.len()),
            a,
            480.,
            261.,
            36.,
            17.,
            600,
            WHITE,
            -1,
        );
        if t.rotation.is_empty() {
            p.text(
                "Choose two or more pictures.",
                a,
                530.,
                261.,
                32.,
                14.,
                400,
                DIM,
                -1,
            );
        }
        for (k, &i) in t.rotation.iter().take(4).enumerate() {
            let y = 522. + k as f32 * 34.;
            p.text(&(k + 1).to_string(), a, y, 22., 28., 13., 600, ORANGE, -1);
            self.wall(p, i, false, Area(a + 22., y + 2., 41., 24.), 4., 0);
            p.text(
                &short(self.data.title(i), 22),
                a + 74.,
                y,
                186.,
                28.,
                14.,
                500,
                WHITE,
                -1,
            );
        }
        if t.rotation.len() > 4 {
            p.text(
                &format!("+ {} more", t.rotation.len() - 4),
                a,
                654.,
                260.,
                23.,
                12.,
                500,
                DIM,
                -1,
            );
        }
        self.button(p, a, 685., 124., "Select all", AllSlides, false, ' ');
        self.button(p, a + 137., 685., 125., "Clear", ClearSlides, false, ' ');
        if self.rotating {
            self.button(
                p,
                a,
                h - 83.,
                262.,
                "Apply queue changes",
                StartSlides,
                false,
                '\u{e72c}',
            );
        } else {
            p.text(
                "Stop keeps the current picture.",
                a,
                739.,
                262.,
                25.,
                13.,
                500,
                DIM,
                -1,
            );
        }
    }
}
