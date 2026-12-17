//! Widget styling is a non-destructive draft operation. The user publishes the result explicitly.
use super::*;
use crate::design::{LOOKS, Layer};
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct Designer {
    pub(super) role: usize,
    undo: VecDeque<Theme>,
    redo: Vec<Theme>,
    pub(super) drag_start: Option<Theme>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    Picture(i32),
    Look(usize),
    Font(i32),
    Browse,
    Weight(i32),
    Tracking(i32),
    Role(usize),
    Chip(u32),
    Hex,
    Pick,
    Auto,
    Alpha(i32),
    Radius(i32),
    Glow,
    Reset,
    Copy,
}
impl StudioWindow {
    pub fn begin_move(&mut self) {
        self.designer.drag_start = Some(self.data.theme.clone())
    }
    pub(super) fn remember(&mut self, theme: Theme) {
        if self.designer.undo.len() >= 40 {
            self.designer.undo.pop_front();
        }
        self.designer.undo.push_back(theme);
        self.designer.redo.clear();
    }
    pub(super) fn restore_edit(&mut self, redo: bool) {
        let history = &mut self.designer;
        if redo {
            if let Some(t) = history.redo.pop() {
                history
                    .undo
                    .push_back(std::mem::replace(&mut self.data.theme, t));
            }
        } else if let Some(t) = history.undo.pop_back() {
            history
                .redo
                .push(std::mem::replace(&mut self.data.theme, t));
        }
        self.gallery = self.data.theme.wall / 4;
        self.dissolve = Option::None;
    }
    pub(super) fn change_style(&mut self, h: HWND, change: Edit) -> Result<&'static str, String> {
        if let Edit::Picture(d) = change {
            let count = BUILTINS + self.data.images.len();
            let next = (self.data.theme.wall as i32 + d).rem_euclid(count as i32) as usize;
            self.data.select(next);
            self.gallery = next / 4;
            return Ok("");
        }
        let i = self.selected;
        let t = &mut self.data.theme;
        let result = t.style(i);
        let look = result.look;
        let (font, wt, tracking, opacity, radius, glow) = (
            result.font,
            result.weight,
            result.tracking,
            result.opacity,
            result.radius,
            result.glow,
        );
        let role = self.designer.role;
        let current = [result.accent, result.ink, result.surface][role];
        let mut colors = t.palette().map_or(COLORS, |pal| pal.swatches);
        if role == 1 {
            colors[0] = 0x0a0c11;
            colors[5] = 0xffffff;
        }
        if change == Edit::Browse {
            if let Some(name) = crate::system::family(h, result.typeface()) {
                let f = FONTS.iter().position(|v| v.eq_ignore_ascii_case(&name));
                t.design.layers[i].family = if f.is_some() {
                    Option::None
                } else {
                    Some(name)
                };
                t.design.layers[i].font = f;
            }
            return Ok("");
        }
        let layer = &mut t.design.layers[i];
        match change {
            Edit::Look(n) => t.choose_look(i, n),
            Edit::Font(d) => {
                layer.family = Option::None;
                layer.font = Some((font as i32 + d).rem_euclid(FONTS.len() as i32) as usize);
            }
            Edit::Picture(_) | Edit::Browse => unreachable!(),
            Edit::Weight(d) => layer.weight = Some((wt as i32 + d * 100).clamp(100, 900) as u16),
            Edit::Tracking(d) => layer.tracking = Some((tracking + d).clamp(-3, 8)),
            Edit::Radius(d) => layer.radius = Some((radius as i32 + d * 2).clamp(0, 42) as u8),
            Edit::Glow => layer.glow = Some(!glow),
            Edit::Alpha(d) => {
                let v = (opacity as i32 + d * 5).clamp(0, 100) as u8;
                if i == 3 {
                    t.hud.opacity = v.max(10);
                } else {
                    layer.opacity = Some(v);
                }
            }
            Edit::Role(r) => self.designer.role = r,
            Edit::Auto | Edit::Chip(_) | Edit::Hex | Edit::Pick => {
                let value = match change {
                    Edit::Chip(c) => Some(c),
                    Edit::Pick => {
                        let Some(c) = crate::system::pick_color(h, current, colors) else {
                            return Ok("");
                        };
                        Some(c)
                    }
                    Edit::Hex => {
                        let Some(s) = dialog::ask(
                            "Layer colour",
                            "Enter a six-digit hex colour",
                            &format!("#{current:06X}"),
                            7,
                        ) else {
                            return Ok("");
                        };
                        let code = s.trim().trim_start_matches('#');
                        if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_hexdigit()) {
                            return Err("Use six hex digits, for example #E03669.".into());
                        }
                        Some(u32::from_str_radix(code, 16).map_err(|e| e.to_string())?)
                    }
                    _ => Option::None,
                };
                match role {
                    0 => layer.accent = value,
                    1 => layer.ink = value,
                    _ => layer.surface = value,
                }
            }
            Edit::Reset => {
                *layer = Layer::default();
                if i == 3 {
                    t.hud.opacity = Hud::default().opacity;
                }
                return Ok("Layer restored to theme defaults");
            }
            Edit::Copy => {
                // Shared visual attributes only. Preserve individual placement, visibility, panel opacity and interaction.
                let mut copied = layer.clone();
                copied.look = Some(look);
                copied.font = Some(font);
                copied.tracking = Some(tracking);
                copied.weight = Some(wt);
                copied.glow = Some(glow);
                copied.radius = Some(radius as u8);
                for (j, l) in t.design.layers.iter_mut().enumerate() {
                    if i != j {
                        *l = Layer {
                            opacity: l.opacity,
                            ..copied.clone()
                        };
                    }
                }
                return Ok("Style copied to all widgets   ·   Undo with Ctrl+Z");
            }
        }
        Ok("")
    }

    pub(super) fn edit_buttons(&mut self, p: &mut Paint, x: f32, y: f32) {
        for (j, (ic, action, on)) in [
            ('\u{e7a7}', UndoEdit, !self.designer.undo.is_empty()),
            ('\u{e7a6}', RedoEdit, !self.designer.redo.is_empty()),
        ]
        .into_iter()
        .enumerate()
        {
            let xx = x + j as f32 * 37.;
            if on {
                self.icon(p, xx, y, ic, action);
            } else {
                glyph(p, ic, xx, y, 17., 0x5b5d68);
            }
        }
    }
    fn sample(&self, p: &mut Paint, t: &Theme, area: Area, small: bool) {
        let Area(x, y, w, h) = area;
        let radius = if small { 9. } else { 16. };
        self.wall(p, t.wall, !small, area, radius, 0);
        if t.dim > 0 {
            p.alpha(x, y, w, h, radius, 0, t.dim as f32 / 100.);
        }
        let i = self.selected;
        let (uw, uh) = widget::size(i, t);
        let margin = if small { 8. } else { 38. };
        let z = ((w - 2. * margin) / uw)
            .min((h - 2. * margin) / uh)
            .min(if small { 0.64 } else { 1.4 });
        let s = p.scale;
        p.transform(
            s * z,
            s * (x + (w - z * uw) / 2.),
            s * (y + (h - z * uh) / 2.),
        );
        widget::draw(p, t, i, &self.session, false);
        p.transform(s, 0., 0.);
    }
    pub(super) fn designer_page(&mut self, p: &mut Paint, w: f32, h: f32) {
        let t = self.data.theme.clone();
        let i = self.selected;
        let style = t.style(i);
        let on = t.widgets[i].enabled;
        self.edit_buttons(p, w - 423., 98.);
        self.button(
            p,
            w - 351.,
            78.,
            142.,
            "Save theme",
            Save,
            false,
            '\u{e74e}',
        );
        if on {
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
        } else {
            self.button(
                p,
                w - 197.,
                78.,
                167.,
                "Enable widget",
                Toggle(i),
                true,
                '\u{e710}',
            );
        }
        let panel = w - 350.;
        let width = panel - LEFT - 22.;
        let x = panel + 20.;
        let labels = [
            "Clock",
            "Focus timer",
            "Daily tasks",
            "Gaming HUD",
            "System",
        ];
        p.round(LEFT, TOP, width, 44., 12., BOX);
        let tab = (width - 8.) / 5.;
        for (j, label) in labels.iter().enumerate() {
            let l = LEFT + 4. + tab * j as f32;
            let hot = self.zone(l, TOP + 4., tab, 36., Select(j));
            if j == i || hot {
                p.round(
                    l,
                    TOP + 4.,
                    tab,
                    36.,
                    9.,
                    if j == i { 0x3e2b23 } else { HOVER },
                );
            }
            let c = if i == j { ORANGE } else { DIM };
            p.text(label, l, TOP + 4., tab, 36., 14., 600, c, 0);
        }
        let bottom = h - 261.;
        let art = Area(LEFT, 207., width, bottom - 207.);
        self.sample(p, &t, art, false);
        let badge = if on { "In layout" } else { "Preview only" };
        p.alpha(LEFT + 14., 221., 118., 26., 8., 0x0f1015, 0.80);
        p.round(
            LEFT + 25.,
            231.,
            6.,
            6.,
            3.,
            if on { 0x83e4b1 } else { 0xf2ad79 },
        );
        p.text(badge, LEFT + 39., 221., 92., 26., 12., 550, WHITE, -1);
        let hot = self.zone(LEFT + width - 53., 219., 40., 40., Preview);
        p.alpha(
            LEFT + width - 50.,
            221.,
            35.,
            34.,
            9.,
            0x141414,
            if hot { 0.95 } else { 0.68 },
        );
        glyph(p, '\u{e740}', LEFT + width - 32.5, 238., 17., WHITE);

        p.text(
            "Style presets",
            LEFT,
            bottom + 14.,
            220.,
            44.,
            19.,
            600,
            WHITE,
            -1,
        );
        let mid = LEFT + width * 0.5;
        self.icon(
            p,
            mid - 109.,
            bottom + 36.,
            '\u{e76b}',
            Action::Edit(Edit::Picture(-1)),
        );
        self.icon(
            p,
            mid + 109.,
            bottom + 36.,
            '\u{e76c}',
            Action::Edit(Edit::Picture(1)),
        );
        p.tracked(
            "Segoe UI",
            &short(self.data.title(t.wall), 24),
            mid - 89.,
            bottom + 22.,
            178.,
            28.,
            14.,
            500,
            0.,
            DIM,
            0,
        );
        let info = if i == 3 {
            "Gaming settings"
        } else {
            "Arrange widgets"
        };
        let action = if i == 3 { Nav(5) } else { Nav(1) };
        let over = self.zone(LEFT + width - 158., bottom + 17., 158., 36., action);
        p.text(
            info,
            LEFT + width - 157.,
            bottom + 14.,
            132.,
            44.,
            14.,
            600,
            if over { WHITE } else { ORANGE },
            1,
        );
        glyph(p, '\u{e72a}', LEFT + width - 8., bottom + 36., 16., ORANGE);
        let cw = (width - 28.) / 3.;
        let cy = bottom + 67.;
        for (k, name) in LOOKS.iter().enumerate() {
            let l = LEFT + (cw + 14.) * k as f32;
            let hot = self.zone(l, cy, cw, 164., Action::Edit(Edit::Look(k)));
            let chosen = style.look == k;
            p.round(l, cy, cw, 164., 13., if hot { HOVER } else { BOX });
            let mut trial = t.clone();
            trial.choose_look(i, k);
            self.sample(p, &trial, Area(l + 6., cy + 6., cw - 12., 112.), true);
            p.outline(
                l,
                cy,
                cw,
                164.,
                13.,
                if chosen { 1.7 } else { 1. },
                if chosen {
                    ORANGE
                } else if hot {
                    DIM
                } else {
                    STROKE
                },
            );
            p.text(name, l + 14., cy + 118., cw - 54., 44., 15., 600, WHITE, -1);
            if chosen {
                p.round(l + cw - 34., cy + 130., 20., 20., 10., ORANGE);
                glyph(p, '\u{e73e}', l + cw - 24., cy + 140., 14., BG);
            }
        }
        p.round(panel, TOP, 320., h - TOP - 30., 16., BOX);
        p.outline(panel, TOP, 320., h - TOP - 30., 16., 1., STROKE);
        p.text(WIDGETS[i], x, 163., 203., 36., 19., 650, WHITE, -1);
        p.text("In layout", x + 157., 163., 72., 36., 13., 500, DIM, 1);
        self.switch(p, x + 241., 171., on, Toggle(i));
        p.rect(x, 211., 280., 1., STROKE);
        p.text("Typeface", x, 223., 151., 28., 14., 600, WHITE, -1);
        let browse = self.zone(x + 160., 221., 120., 32., Action::Edit(Edit::Browse));
        p.text(
            "Installed fonts",
            x + 160.,
            223.,
            119.,
            28.,
            13.,
            600,
            if browse { WHITE } else { ORANGE },
            1,
        );
        p.round(x, 258., 280., 42., 9., BG);
        self.icon(p, x + 21., 279., '\u{e76b}', Action::Edit(Edit::Font(-1)));
        self.icon(p, x + 259., 279., '\u{e76c}', Action::Edit(Edit::Font(1)));
        let font = style.typeface();
        if self.zone(x + 40., 260., 200., 38., Types) {
            p.round(x + 40., 260., 200., 38., 7., HOVER);
        }
        p.tracked(font, font, x + 40., 261., 176., 36., 17., 500, 0., WHITE, 0);
        glyph(p, '\u{e70d}', x + 224., 279., 14., DIM);
        for (name, v, y, less, more) in [
            (
                "Weight",
                style.weight.to_string(),
                306.,
                Edit::Weight(-1),
                Edit::Weight(1),
            ),
            (
                "Letter spacing",
                format!("{} px", style.tracking),
                345.,
                Edit::Tracking(-1),
                Edit::Tracking(1),
            ),
            (
                "Opacity",
                format!("{}%", style.opacity),
                561.,
                Edit::Alpha(-1),
                Edit::Alpha(1),
            ),
            (
                "Corner radius",
                format!("{} px", style.radius),
                600.,
                Edit::Radius(-1),
                Edit::Radius(1),
            ),
        ] {
            p.text(name, x, y, 145., 38., 14., 500, WHITE, -1);
            self.icon(p, x + 165., y + 19., '\u{e738}', Action::Edit(less));
            p.text(&v, x + 184., y, 62., 38., 14., 600, WHITE, 0);
            self.icon(p, x + 264., y + 19., '\u{e710}', Action::Edit(more));
        }
        p.rect(x, 394., 280., 1., STROKE);
        let role = self.designer.role;
        let layer = &t.design.layers[i];
        let chosen = [style.accent, style.ink, style.surface][role];
        let inherited = [layer.accent, layer.ink, layer.surface][role].is_none();
        self.segment(
            p,
            x,
            408.,
            280.,
            &[
                ("Accent", Action::Edit(Edit::Role(0))),
                ("Text", Action::Edit(Edit::Role(1))),
                ("Surface", Action::Edit(Edit::Role(2))),
            ],
            role,
        );
        let mut chips = t.palette().map_or(COLORS, |pal| pal.swatches);
        if role == 1 {
            chips[0] = 0x0a0c11;
            chips[5] = 0xffffff;
        }
        for (n, c) in chips.into_iter().enumerate() {
            let l = x + 4. + n as f32 * 40.25;
            let hot = self.zone(l - 4., 455., 39., 39., Action::Edit(Edit::Chip(c)));
            p.round(l, 459., 31., 31., 16., c);
            if c == chosen || hot {
                p.outline(
                    l - 3.,
                    456.,
                    37.,
                    37.,
                    19.,
                    1.6,
                    if hot { DIM } else { WHITE },
                );
            }
            if c == chosen {
                glyph(
                    p,
                    '\u{e73e}',
                    l + 15.5,
                    474.5,
                    16.,
                    crate::palette::readable(c),
                );
            }
        }
        let plus = self.zone(x + 241., 455., 39., 39., Action::Edit(Edit::Pick));
        p.round(
            x + 245.,
            459.,
            31.,
            31.,
            16.,
            if plus { STROKE } else { HOVER },
        );
        glyph(p, '\u{e710}', x + 260.5, 474.5, 16., WHITE);
        let hot = self.zone(x, 502., 144., 36., Action::Edit(Edit::Hex));
        p.round(x, 502., 143., 36., 9., if hot { HOVER } else { BG });
        p.round(x + 10., 511., 18., 18., 5., chosen);
        p.font(
            "Consolas",
            &format!("#{chosen:06X}"),
            x + 38.,
            502.,
            104.,
            36.,
            15.,
            500,
            WHITE,
            -1,
        );
        let hot = self.zone(x + 148., 502., 132., 36., Action::Edit(Edit::Auto));
        let label = if inherited {
            ["Theme accent", "Auto contrast", "From image"][role]
        } else {
            "Reset colour"
        };
        p.text(
            label,
            x + 148.,
            502.,
            132.,
            36.,
            13.,
            600,
            if hot {
                WHITE
            } else if inherited {
                DIM
            } else {
                ORANGE
            },
            1,
        );
        p.rect(x, 551., 280., 1., STROKE);
        p.text("Ambient glow", x, 643., 198., 36., 14., 500, WHITE, -1);
        self.switch(p, x + 241., 651., style.glow, Action::Edit(Edit::Glow));
        if i == 0 {
            p.text("24-hour clock", x, 682., 190., 35., 14., 500, WHITE, -1);
            self.switch(p, x + 241., 690., t.use24, Format);
        } else {
            p.text("Pin on top", x, 682., 190., 35., 14., 500, WHITE, -1);
            self.switch(p, x + 241., 690., t.widgets[i].pin, Pin);
        }
        self.button(
            p,
            x,
            h - 88.,
            130.,
            "Reset layer",
            Action::Edit(Edit::Reset),
            false,
            ' ',
        );
        self.button(
            p,
            x + 140.,
            h - 88.,
            140.,
            "Style all",
            Action::Edit(Edit::Copy),
            false,
            '\u{e8c8}',
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, ptr::null_mut};

    #[test]
    fn local_edits_copy_and_history_survive_a_published_round_trip() {
        let dir = std::env::temp_dir().join(format!("forge-design-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut app = StudioWindow::open(dir.clone(), true).unwrap();
        let prior = app.data.theme.clone();
        for change in [
            Edit::Look(1),
            Edit::Font(1),
            Edit::Tracking(2),
            Edit::Weight(1),
            Edit::Glow,
            Edit::Radius(1),
            Edit::Alpha(1),
            Edit::Role(2),
            Edit::Chip(0x091021),
        ] {
            app.act(null_mut(), Action::Edit(change)).unwrap();
        }
        let edited = app.data.theme.clone();
        let s = edited.style(0);
        assert_eq!(
            (
                s.look, s.weight, s.tracking, s.radius, s.opacity, s.surface, s.glow
            ),
            (1, 700, 1, 32., 69, 0x091021, false)
        );
        assert_eq!(edited.design.layers[1..], prior.design.layers[1..]);
        app.act(null_mut(), Action::Edit(Edit::Copy)).unwrap();
        assert!(
            app.data
                .theme
                .design
                .layers
                .iter()
                .all(|l| l.surface == Some(0x091021))
        );
        assert_eq!(app.data.theme.widgets, prior.widgets);
        app.act(null_mut(), UndoEdit).unwrap();
        assert_eq!(app.data.theme, edited);
        app.act(null_mut(), RedoEdit).unwrap();
        assert_eq!(app.data.theme.style(2).surface, 0x091021);
        app.act(null_mut(), UndoEdit).unwrap();
        app.act(null_mut(), Action::Edit(Edit::Reset)).unwrap();
        assert!(app.designer.redo.is_empty());
        assert_eq!(app.data.theme, prior);
        app.act(null_mut(), UndoEdit).unwrap();
        edited.save_live(&dir).unwrap();
        assert_eq!(Theme::load_live(&dir).unwrap(), edited);
        assert_eq!(Studio::open(&dir).unwrap().theme, edited);
        for name in ["live.json", "studio.json"] {
            fs::remove_file(dir.join(name)).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn change_wallpaper_with_lock_and_undo_drag() {
        let dir = std::env::temp_dir().join(format!("forge-choice-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut ui = StudioWindow::open(dir.clone(), true).unwrap();
        ui.act(null_mut(), Swatch(0x887799)).unwrap();
        ui.act(null_mut(), Action::Edit(Edit::Picture(-1))).unwrap();
        assert_eq!(ui.data.theme.wall, 7);
        assert_eq!(ui.data.theme.accent, 0x887799);
        ui.act(null_mut(), Linked).unwrap();
        assert_eq!(
            ui.data.theme.accent,
            ui.data.theme.palette().unwrap().accent
        );
        let start = ui.data.theme.widgets[0];
        ui.monitor = Area(0., 0., 640., 360.);
        ui.begin_move();
        for _ in 0..10 {
            ui.move_widget(0, 5., 10.)
        }
        ui.act(null_mut(), Move(0)).unwrap();
        assert_ne!(start, ui.data.theme.widgets[0]);
        ui.act(null_mut(), UndoEdit).unwrap();
        assert_eq!(start, ui.data.theme.widgets[0]);
        fs::remove_file(dir.join("studio.json")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
