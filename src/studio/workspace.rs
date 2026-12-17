//! Image imports, type and apply dialogs, widget gallery and shared style previews.
use super::*;
use crate::paint::fonts::PAIRS;

#[derive(PartialEq, Clone, Copy)]
pub(super) enum Overlay {
    Closed,
    Fonts,
    Apply,
}
pub struct Workspace {
    pub(super) modal: Overlay,
    pub(super) reference: Theme,
    pub(super) applied: bool,
    pub(super) can_restore: bool,
    pub(super) layer_focus: bool,
    pub gallery_open: bool,
    pub(super) guides: bool,
    pub(super) active_only: bool,
    pub comparing: bool,
    slider: (f32, f32),
    import: Option<(ImportJob, Theme)>,
}
impl Workspace {
    pub(super) fn new(t: &Theme) -> Self {
        Self {
            modal: Overlay::Closed,
            reference: t.clone(),
            applied: false,
            can_restore: false,
            layer_focus: false,
            gallery_open: false,
            guides: false,
            active_only: false,
            comparing: false,
            slider: (0., 1.),
            import: Option::None,
        }
    }
}
impl StudioWindow {
    pub fn busy(&self) -> bool {
        self.workspace.import.is_some()
    }
    pub fn can_compare(&self) -> bool {
        self.page == 0 && !self.preview && !self.busy() && self.workspace.modal == Overlay::Closed
    }
    pub fn escape(&mut self) {
        if let Some((job, _)) = self.workspace.import.as_ref() {
            job.cancel();
        } else if self.workspace.modal != Overlay::Closed {
            self.workspace.modal = Overlay::Closed;
        } else {
            self.close_overlay();
        }
    }
    pub fn close_overlay(&mut self) {
        self.workspace.modal = Overlay::Closed;
        self.workspace.comparing = false;
        self.workspace.gallery_open = false;
        self.preview = false;
        self.message.clear();
    }
    pub fn import_files(&mut self, h: HWND, files: Vec<PathBuf>) -> Result<(), String> {
        if files.is_empty() || self.busy() {
            return Ok(());
        }
        let linked = if files.iter().any(|f| f.is_dir()) {
            let Some(link) = crate::system::link_folders(h) else {
                return Ok(());
            };
            link
        } else {
            false
        };
        self.close_overlay();
        self.dissolve = Option::None;
        let job = self
            .data
            .begin_import(&self.dir, files, linked, self.page == 6)?;
        self.workspace.import = Some((job, self.data.theme.clone()));
        Ok(())
    }
    pub fn poll_import(&mut self) -> Result<(), String> {
        let Some((job, _)) = self.workspace.import.as_mut() else {
            return Ok(());
        };
        if let Some(result) = job.poll(&mut self.data, &self.dir) {
            let (_, prior) = self.workspace.import.take().unwrap();
            let text = match result {
                Err(e) if e == "Import cancelled" => {
                    self.toast(&e);
                    return Ok(());
                }
                other => other?,
            };
            self.data.resolve_design(&self.dir, self.screen);
            if prior != self.data.theme {
                self.remember(prior);
            }
            if self.page != 6 {
                self.page = 0;
            }
            self.gallery = self.data.theme.wall / 4;
            self.workspace.layer_focus = false;
            self.toast(&text);
        }
        Ok(())
    }
    // Only one axis overflows with Fill. Measure it in logical preview pixels.
    pub(super) fn overflow(&self) -> Option<(bool, f32)> {
        let t = &self.data.theme;
        if t.mode() != 0 {
            return Option::None;
        }
        let aspect = t.design.scene.as_ref()?.aspect;
        let Area(_, _, w, h) = self.monitor;
        let dx = h * aspect - w;
        let dy = w / aspect - h;
        let span = dx.max(dy);
        (span > 2.).then_some((dx > dy, span))
    }
    pub fn reframe(&mut self, start: (f32, f32, f32), x: f32, y: f32) {
        if let Some((horizontal, span)) = self.overflow() {
            let delta = if horizontal { x - start.0 } else { y - start.1 };
            self.data.theme.focus = ((start.2 - delta / span).clamp(0., 1.) * 1000.).round() as u16;
        }
    }
    pub fn dim_at(&mut self, x: f32) {
        let (left, width) = self.workspace.slider;
        self.data.theme.dim = (((x - left) / width).clamp(0., 1.) * 80.).round() as u8;
    }
    pub(super) fn dim_track(&mut self, p: &mut Paint, x: f32, y: f32, width: f32, dim: u8) {
        let start = x + 5.;
        let range = width - 10.;
        let amount = range * dim as f32 / 80.;
        self.workspace.slider = (start, range);
        let hot = self.zone(x, y - 9., width, 20., DimSlider);
        p.round(start, y - 1.5, range, 3., 1.5, 0x393a43);
        if amount > 0. {
            p.round(start, y - 1.5, amount, 3., 1.5, ORANGE);
        }
        if hot {
            p.alpha(start + amount - 9., y - 9., 18., 18., 9., ORANGE, 0.2);
        }
        p.round(start + amount - 5., y - 5., 10., 10., 5., ORANGE);
    }
    fn title(&self, p: &mut Paint, text: &str, x: f32, y: f32) {
        p.text(text, x, y, 330., 46., 27., 650, WHITE, -1);
    }
    pub(super) fn widget_gallery(&mut self, p: &mut Paint, w: f32, h: f32) {
        self.segment(
            p,
            LEFT + 273.,
            78.,
            209.,
            &[("All", AllWidgets), ("In layout", ActiveWidgets)],
            self.workspace.active_only as usize,
        );
        self.button(p, w - 350., 78., 141., "Arrange", Nav(1), false, '\u{e8a9}');
        self.button(
            p,
            w - 197.,
            78.,
            167.,
            "Show widgets",
            Publish,
            true,
            '\u{e8a7}',
        );
        let gap = 18.;
        let height = (h - TOP - 30. - gap) * 0.5;
        let cw = (w - LEFT - 30. - gap * 2.) / 3.;
        let mut slot = 0;
        for i in [0, 1, 2, 4, 3] {
            let mut t = self.data.theme.clone();
            if self.workspace.active_only && !t.widgets[i].enabled {
                continue;
            }
            let x = LEFT + (slot % 3) as f32 * (cw + gap);
            let y = TOP + (slot / 3) as f32 * (height + gap);
            let art = height - 65.;
            let over = self.zone(x, y, cw, height, EditWidget(i));
            p.round(x, y, cw, height, 14., if over { HOVER } else { BOX });
            let wall = [t.wall, 4, 1, 6, 7][i];
            // Show each item at a readable scale, independent of its desktop placement.
            self.wall(
                p,
                wall,
                true,
                Area(x + 6., y + 6., cw - 12., art - 6.),
                10.,
                0,
            );
            // A transparent clock can span both light and dark areas in this
            // close-up, even when its actual location in the draft is clear.
            let style = t.style(i);
            if style.opacity < 25 {
                p.alpha(
                    x + 6.,
                    y + 6.,
                    cw - 12.,
                    art - 6.,
                    10.,
                    crate::palette::readable(style.ink),
                    0.34,
                );
            }
            if i == 3 {
                t.hud.style = 2;
            }
            let (uw, uh) = widget::size(i, &t);
            let z = ((cw - 46.) / uw).min((art - 32.) / uh).min(1.3);
            let base = p.scale;
            p.transform(
                base * z,
                base * (x + (cw - uw * z) * 0.5),
                base * (y + (art + 6. - uh * z) * 0.5),
            );
            widget::draw(p, &t, i, &self.session, false);
            p.transform(base, 0., 0.);
            p.text(
                WIDGETS[i],
                x + 19.,
                y + art + 5.,
                cw - 125.,
                30.,
                17.,
                600,
                WHITE,
                -1,
            );
            p.text(
                if over {
                    "Edit style   →"
                } else {
                    crate::design::LOOKS[t.style(i).look]
                },
                x + 19.,
                y + art + 31.,
                cw - 115.,
                23.,
                13.,
                500,
                if over { ORANGE } else { DIM },
                -1,
            );
            self.switch(
                p,
                x + cw - 59.,
                y + art + 22.,
                t.widgets[i].enabled,
                Toggle(i),
            );
            slot += 1;
        }
        let x = LEFT + (slot % 3) as f32 * (cw + gap);
        let y = TOP + (slot / 3) as f32 * (height + gap);
        let cy = y + height * 0.5;
        let count = self.data.theme.widgets.iter().filter(|b| b.enabled).count();
        p.outline(x + 0.5, y + 0.5, cw - 1., height - 1., 14., 1., STROKE);
        glyph(p, '\u{e7f4}', x + cw / 2., cy - 68., 34., ORANGE);
        p.text(
            &format!("{count} of 5 in layout"),
            x,
            cy - 41.,
            cw,
            36.,
            20.,
            600,
            WHITE,
            0,
        );
        p.text(
            "Select a widget to edit its style.",
            x,
            cy - 3.,
            cw,
            27.,
            14.,
            400,
            DIM,
            0,
        );
        self.button(
            p,
            x + cw / 2. - 93.,
            cy + 42.,
            186.,
            "Load live layout",
            Pull,
            false,
            '\u{e8b5}',
        );
    }
    pub(super) fn shared_styles(&mut self, p: &mut Paint, h: f32, width: f32) {
        let split = LEFT + width + 30.;
        let y = h - 196.;
        p.text("Style all layers", LEFT, y, 215., 32., 18., 600, WHITE, -1);
        p.text(
            "Drag widgets in the preview",
            LEFT + 159.,
            y,
            width - 295.,
            32.,
            14.,
            400,
            DIM,
            -1,
        );
        p.text("Guides", split - 137., y, 60., 32., 14., 550, DIM, -1);
        self.switch(p, split - 68., y + 6., self.workspace.guides, Guides);
        let tw = (width - 28.) / 3.;
        for (k, name) in crate::design::LOOKS.iter().enumerate() {
            let x = LEFT + k as f32 * (tw + 14.);
            let y = y + 48.;
            let hot = self.zone(x, y, tw, 118., Style(k));
            let chosen = (0..5).all(|i| self.data.theme.style(i).look == k);
            let mut trial = self.data.theme.clone();
            trial.choose_look(0, k);
            let style = trial.style(0);
            p.round(x, y, tw, 118., 11., BOX);
            self.wall(
                p,
                trial.wall,
                false,
                Area(x + 5., y + 5., tw - 10., 78.),
                8.,
                0,
            );
            if style.opacity < 25 {
                p.alpha(
                    x + 5.,
                    y + 5.,
                    tw - 10.,
                    78.,
                    8.,
                    crate::palette::readable(style.ink),
                    0.34,
                );
            }
            let z = ((tw - 16.) / 520.).min(76. / 230.);
            let base = p.scale;
            p.transform(
                base * z,
                base * (x + (tw - 520. * z) / 2.),
                base * (y + 44. - 115. * z),
            );
            crate::clock::draw(p, style, trial.use24, false);
            p.transform(base, 0., 0.);
            p.text(name, x + 12., y + 84., tw - 54., 32., 14., 600, WHITE, -1);
            if chosen {
                p.round(x + tw - 31., y + 90., 20., 20., 10., ORANGE);
                glyph(p, '\u{e73e}', x + tw - 21., y + 100., 14., BG);
            }
            p.outline(
                x,
                y,
                tw,
                118.,
                11.,
                if hot || chosen { 1.5 } else { 1. },
                if chosen {
                    ORANGE
                } else if hot {
                    DIM
                } else {
                    STROKE
                },
            );
        }
    }
    pub(super) fn overlay(&mut self, p: &mut Paint, w: f32, h: f32) {
        self.hits.clear();
        p.alpha(0., 0., w, h, 0., 0x040507, 0.72);
        let fonts = self.workspace.modal == Overlay::Fonts;
        let (mw, mh) = if self.busy() {
            (440., 132.)
        } else if fonts {
            (
                856.,
                if self.page == 7 && self.selected == 0 {
                    574.
                } else {
                    510.
                },
            )
        } else {
            (512., 381.)
        };
        let x = (w - mw) * 0.5;
        let y = (h - mh) * 0.5;
        p.round(x, y, mw, mh, 18., BOX);
        p.outline(x, y, mw, mh, 18., 1., 0x414248);
        if let Some((job, _)) = &self.workspace.import {
            let (n, total) = job.progress();
            p.text(
                "Adding wallpapers",
                x + 24.,
                y + 16.,
                340.,
                36.,
                18.,
                600,
                WHITE,
                -1,
            );
            p.text(
                "Esc to cancel",
                x + 287.,
                y + 16.,
                129.,
                36.,
                13.,
                500,
                DIM,
                1,
            );
            let message = if total > 0 {
                format!("{n} of {total} images")
            } else {
                "Reading folders…".into()
            };
            p.text(&message, x + 24., y + 53., 373., 30., 14., 500, DIM, -1);
            p.round(x + 24., y + 98., 392., 4., 2., HOVER);
            if n > 0 {
                p.round(
                    x + 24.,
                    y + 98.,
                    392. * (n as f32 / total.max(1) as f32).min(1.),
                    4.,
                    2.,
                    ORANGE,
                )
            }
            return;
        }
        self.zone(0., 0., w, h, Dismiss);
        self.zone(x, y, mw, mh, Action::None);
        self.icon(p, x + mw - 34., y + 34., '\u{e711}', Dismiss);
        let left = x + 28.;
        if fonts {
            self.title(p, "Typeface pairs", left, y + 16.);
            let description = if self.page == 7 {
                "Choose a display face for this widget."
            } else {
                "Apply a type pairing to all widgets. This replaces individual typeface overrides."
            };
            p.text(description, left, y + 60., mw - 64., 28., 14., 400, DIM, -1);
            let tm = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
            let t = &self.data.theme;
            let hour = if t.use24 {
                tm.wHour
            } else {
                (tm.wHour + 11) % 12 + 1
            };
            let mut weekday = crate::clock::DAYS[tm.wDayOfWeek as usize].to_ascii_lowercase();
            weekday[..1].make_ascii_uppercase();
            let digits = format!("{hour:02}:{:02}", tm.wMinute);
            let current = if self.page == 7 {
                t.style(self.selected).typeface().to_owned()
            } else {
                FONTS[t.font].to_owned()
            };
            for (i, (name, primary, secondary)) in PAIRS.into_iter().enumerate() {
                let l = left + (i % 3) as f32 * 271.;
                let top = y + 108. + (i / 3) as f32 * 187.;
                let hot = self.zone(l, top, 258., 174., Pair(i));
                let selected = current == FONTS[primary];
                p.round(l, top, 258., 174., 11., if hot { HOVER } else { BG });
                if selected || hot {
                    p.outline(
                        l,
                        top,
                        258.,
                        174.,
                        11.,
                        1.6,
                        if selected { ORANGE } else { DIM },
                    );
                }
                p.text(
                    name,
                    l + 17.,
                    top + 8.,
                    185.,
                    30.,
                    13.,
                    600,
                    if selected { ORANGE } else { DIM },
                    -1,
                );
                if selected {
                    glyph(p, '\u{e73e}', l + 233., top + 23., 16., ORANGE);
                }
                p.tracked(
                    FONTS[primary],
                    &digits,
                    l + 10.,
                    top + 41.,
                    238.,
                    65.,
                    58.,
                    500,
                    0.,
                    WHITE,
                    0,
                );
                p.tracked(
                    FONTS[secondary],
                    &weekday,
                    l + 15.,
                    top + 106.,
                    228.,
                    23.,
                    15.,
                    500,
                    1.,
                    WHITE,
                    0,
                );
                p.tracked(
                    "Segoe UI",
                    &format!("{}  /  {}", FONTS[primary], FONTS[secondary]),
                    l + 10.,
                    top + 135.,
                    238.,
                    28.,
                    12.,
                    500,
                    0.,
                    DIM,
                    0,
                );
            }
            if self.page == 7 && self.selected == 0 {
                p.text(
                    "Date typeface",
                    left,
                    y + 497.,
                    208.,
                    43.,
                    15.,
                    550,
                    WHITE,
                    -1,
                );
                let face = self.data.theme.style(0).support();
                self.icon(p, x + 473., y + 519., '\u{e76b}', Support(-1));
                self.icon(p, x + 800., y + 519., '\u{e76c}', Support(1));
                p.tracked(
                    face,
                    face,
                    x + 495.,
                    y + 497.,
                    284.,
                    43.,
                    19.,
                    500,
                    0.,
                    WHITE,
                    0,
                );
            }
        } else {
            self.title(p, "Apply to desktop", left, y + 16.);
            let t = &self.data.theme;
            let n = t.widgets.iter().filter(|b| b.enabled).count();
            p.text(
                &short(self.data.title(t.wall), 41),
                left,
                y + 70.,
                450.,
                30.,
                17.,
                600,
                WHITE,
                -1,
            );
            p.text(
                &format!(
                    "{}  ·  {}% dimming  ·  All displays",
                    ["Fill", "Fit", "Stretch"][t.mode()],
                    t.dim
                ),
                left,
                y + 100.,
                450.,
                26.,
                14.,
                450,
                DIM,
                -1,
            );
            p.text(
                &if n == 0 {
                    "This layout stops any live widgets.".into()
                } else {
                    format!(
                        "{n} {} on the main display",
                        if n == 1 { "widget" } else { "widgets" }
                    )
                },
                left,
                y + 132.,
                450.,
                26.,
                14.,
                500,
                WHITE,
                -1,
            );
            p.text(
                if self.workspace.can_restore {
                    "The current static wallpaper can be restored in Settings."
                } else {
                    "Use Picture in Windows first. Dynamic backgrounds are unsupported."
                },
                left,
                y + 165.,
                458.,
                28.,
                14.,
                400,
                DIM,
                -1,
            );
            self.button(
                p,
                left,
                y + 208.,
                456.,
                "Wallpaper and widgets",
                Apply,
                true,
                '\u{e73e}',
            );
            self.button(
                p,
                left,
                y + 261.,
                456.,
                "Wallpaper only",
                Wallpaper,
                false,
                '\u{e790}',
            );
            self.button(
                p,
                left,
                y + 314.,
                456.,
                "Widgets only",
                Publish,
                false,
                '\u{e8a7}',
            );
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::{fs, ptr::null_mut};

    fn project(test: &str) -> StudioWindow {
        let dir = std::env::temp_dir().join(format!("forge-057-{test}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        StudioWindow::open(dir, true).unwrap()
    }

    #[test]
    fn widget_pairs_and_draft_history_stay_local() {
        let mut ui = project("type");
        assert_eq!(ui.page, 0);
        let h = null_mut();
        for a in [Wall(2), Pair(4), EditWidget(0), Pair(0), Support(1), Nav(0)] {
            ui.act(h, a).unwrap();
        }
        let t = &ui.data.theme;
        assert_eq!(t.wall, 2);
        assert_eq!(t.style(0).typeface(), "Bodoni Moda");
        assert_eq!(t.style(0).support(), "DM Sans");
        assert_eq!(t.style(1).typeface(), "Fraunces");
        assert_eq!(t.style(1).support(), "Source Sans 3");
        let previous = t.clone();
        ui.begin_move();
        ui.workspace.slider = (100., 240.);
        for x in [40., 125., 184., 280.] {
            ui.dim_at(x);
        }
        ui.act(h, DimSlider).unwrap();
        assert_eq!(ui.data.theme.dim, 60);
        ui.act(h, UndoEdit).unwrap();
        assert_eq!(ui.data.theme, previous);
        ui.act(h, RedoEdit).unwrap();
        ui.act(h, Pair(5)).unwrap();
        assert_eq!(ui.data.theme.style(0).typeface(), "Jost");
        assert_eq!(ui.data.theme.style(0).support(), "Inter");
        let after = Studio::open(&ui.dir).unwrap();
        assert_eq!(after.theme.dim, 60);
        assert_eq!(after.theme.style(0).support(), "Inter");
        assert!(!ui.dir.join("live.json").exists());
        fs::remove_file(ui.dir.join("studio.json")).unwrap();
        fs::remove_dir(ui.dir).unwrap();
    }

    #[test]
    fn fill_drag_crop_is_reversible_and_keeps_the_original() {
        let mut ui = project("crop");
        let src = ui.dir.join("gradient.png");
        let photo = image::RgbImage::from_fn(160, 180, |x, y| image::Rgb([x as u8, y as u8, 0]));
        photo.save(&src).unwrap();
        ui.data.import(&ui.dir, &src).unwrap();
        ui.data.resolve_design(&ui.dir, ui.screen);
        ui.monitor = Area(0., 0., 320., 180.);
        ui.begin_move();
        ui.reframe((0., 90., 0.5), 0., -100.);
        ui.act(null_mut(), Reframe).unwrap();
        let cropped = image::open(ui.data.output(&ui.dir).unwrap())
            .unwrap()
            .to_rgb8();
        assert_eq!(cropped.dimensions(), (160, 90));
        assert_eq!(cropped.get_pixel(0, 0).0, [0, 90, 0]);
        ui.act(null_mut(), UndoEdit).unwrap();
        assert_eq!(ui.data.theme.focus, 500);
        ui.act(null_mut(), RedoEdit).unwrap();
        assert_eq!(ui.data.theme.focus, 1000);
        ui.act(null_mut(), Fit(1)).unwrap();
        assert_eq!(ui.data.theme.anchor(), 0.5);
        assert!(ui.overflow().is_none());
        assert_eq!(
            image::open(ui.data.output(&ui.dir).unwrap())
                .unwrap()
                .to_rgb8(),
            photo
        );
        assert_eq!(image::open(src).unwrap().to_rgb8(), photo);
        for entry in fs::read_dir(&ui.dir).unwrap() {
            fs::remove_file(entry.unwrap().path()).unwrap();
        }
        fs::remove_dir(ui.dir).unwrap();
    }

    /// Called by the native Direct2D test after COM initialization.
    pub(crate) fn verify_surfaces(ui: &mut StudioWindow, p: &mut Paint) {
        fn target(ui: &StudioWindow, action: Action) {
            let visible = ui.hits.iter().any(|(Area(x, y, w, h), a)| {
                action == *a && ui.hit(x + w / 2., y + h / 2.) == action
            });
            assert!(
                visible,
                "Missing or obstructed action {action:?} on page {}",
                ui.page
            );
        }
        for (width, height) in [
            (1280, 820),
            (1600, 1025),
            (1920, 1230),
            (956, 626),
            (1440, 900),
            (1080, 900),
        ] {
            let (scale, w, h) = crate::layout(width, height);
            p.resize(width as u32, height as u32).unwrap();
            ui.close_overlay();
            ui.page = 0;
            let mut paint = |ui: &mut StudioWindow| {
                p.begin(scale);
                ui.draw(p, w, h, false);
                p.end().unwrap();
            };
            paint(ui);
            for a in [
                Nav(0),
                Nav(1),
                Nav(8),
                Nav(4),
                Nav(3),
                Nav(6),
                Choose,
                ChooseCurrent,
                Folder,
                Review,
                Compare,
                Wall(0),
                Wall(3),
                Preview,
            ] {
                target(ui, a);
            }
            let Area(x, y, mw, mh) = ui.monitor;
            assert!(x >= LEFT - 0.1 && y >= 142.9 && x + mw <= w - 29.9 && y + mh < h - 180.);
            for page in 0..NAV.len() {
                target(ui, Nav(page));
                // A destination must be reachable directly in the left rail.
                assert!(ui.hits.iter().any(|(Area(x, y, w, h), action)| {
                    *action == Nav(page)
                        && x + w <= 198.
                        && ui.hit(x + w / 2., y + h / 2.) == Nav(page)
                }));
            }
            for a in [DimSlider, SetDim, Types, Save, Glow, Fit(0), Fit(2), Linked] {
                target(ui, a);
            }
            ui.workspace.layer_focus = true;
            paint(ui);
            target(ui, Save);
            target(ui, EditWidget(ui.selected));
            ui.workspace.layer_focus = false;
            ui.act(null_mut(), Types).unwrap();
            paint(ui);
            for i in 0..6 {
                target(ui, Pair(i));
            }
            assert_eq!(ui.hit(305., 32.), Dismiss);
            ui.escape();
            ui.close_overlay();
            ui.workspace.modal = Overlay::Apply;
            paint(ui);
            for a in [Apply, Wallpaper, Publish] {
                target(ui, a);
            }
            ui.escape();
            ui.page = 1;
            paint(ui);
            for a in [
                BrowseWidgets,
                Nav(7),
                Pull,
                Publish,
                Pin,
                Reset,
                Scale(1),
                Toggle(0),
            ] {
                target(ui, a);
            }
            ui.act(null_mut(), BrowseWidgets).unwrap();
            paint(ui);
            target(ui, AllWidgets);
            target(ui, ActiveWidgets);
            for i in 0..5 {
                target(ui, EditWidget(i));
                target(ui, Toggle(i));
            }
            ui.workspace.gallery_open = false;
            ui.page = 8;
            paint(ui);
            for a in [Blank, Nav(2), Save, Review, Guides, Style(0), Style(2)] {
                target(ui, a);
            }
        }
    }
}
