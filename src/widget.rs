//! Studio and the runtime draw from the same coordinates and visual style.
use crate::{
    design::Style,
    dialog,
    model::Theme,
    paint::{Paint, mix},
    palette::readable,
    session::Session,
};
use std::f32::consts::TAU;
use windows::Win32::System::SystemInformation::GetLocalTime;

pub fn size(i: usize, theme: &Theme) -> (f32, f32) {
    [
        (520., 230.),
        (354., 266.),
        (354., 352.),
        crate::hud::size(theme.hud.style),
        (285., 133.),
    ][i]
}

pub fn glyph(p: &mut Paint, ch: char, x: f32, y: f32, s: f32, c: u32) {
    p.font(
        "Segoe Fluent Icons",
        &ch.to_string(),
        x - s * 0.5,
        y - s * 0.7,
        s,
        s * 1.4,
        s * 0.87,
        400,
        c,
        0,
    )
}

pub fn short(s: &str, n: usize) -> String {
    if s.chars().count() > n {
        format!(
            "{}…",
            s.chars().take(n.saturating_sub(1)).collect::<String>()
        )
    } else {
        s.into()
    }
}

// A nearly transparent hit surface keeps a text-only layer draggable.
pub(crate) fn surface(p: &Paint, st: Style, w: f32, h: f32) {
    let a = st.opacity as f32 / 100.;
    let r = st.radius.clamp(0., h.min(w) * 0.5);
    p.alpha(0., 0., w, h, r, st.surface, a.max(0.008));
    if a == 0. {
        return;
    }
    let glass = st.look == 1;
    let tint = match (glass, st.glow) {
        (true, true) => mix(st.accent, st.ink, 0.24),
        (true, false) => st.ink,
        _ => st.accent,
    };
    let wash = match (glass, st.glow) {
        (true, true) => 0.34,
        (true, false) => 0.12,
        (false, true) => 0.15,
        _ => 0.,
    };
    p.tint_panel(
        w,
        h,
        r,
        tint,
        wash * a,
        [0., 0.29, 0.17][st.look] * a,
        st.ink,
    );
}

pub(crate) fn ring(p: &Paint, st: Style, x: f32, y: f32, r: f32, thickness: f32, fraction: f32) {
    let t = fraction.clamp(0., 1.);
    p.arc(x, y, r, 1., thickness, mix(st.surface, st.ink, 0.18));
    if t == 0. {
        return;
    }
    let (sx, sy) = (t * TAU).sin_cos();
    let end = (x + r * sx, y - r * sy);
    p.arc(x, y, r, t, thickness, st.accent);
    for (cx, cy) in [(x, y - r), end] {
        let d = thickness * 0.5;
        p.round(cx - d, cy - d, thickness, thickness, d, st.accent);
    }
}

pub(crate) fn progress(p: &Paint, st: Style, x: f32, y: f32, width: f32, fraction: f32) {
    let amount = fraction.clamp(0., 1.) * width;
    if st.look == 2 {
        let cells = (width / 8.).round().max(1.) as usize;
        let cell = (width + 2.) / cells as f32;
        for j in 0..cells {
            let d = j as f32 * cell;
            let h = if j % 5 == 0 { 10. } else { 7. };
            let color = if d < amount {
                st.accent
            } else {
                mix(st.surface, st.ink, 0.22)
            };
            p.round(x + d, y - h / 2., cell - 2., h, 0.7, color);
        }
    } else {
        let t = if st.look == 0 { 2. } else { 5. };
        p.alpha(x, y - t * 0.5, width, t, t * 0.5, st.ink, 0.22);
        if amount > 0. {
            p.round(x, y - t * 0.5, amount, t, t * 0.5, st.accent);
        }
    }
}

// Label, state and hover controls share the top line on the taller widgets.
fn heading(p: &mut Paint, st: Style, label: &str, detail: &str) {
    // Small vector symbols keep their shape on machines without icon fonts.
    let c = st.accent;
    if label == "FOCUS" {
        p.outline(22., 20., 14., 14., 7., 1.7, c);
        p.round(26., 16., 6., 2., 1., c);
        p.line(29., 27., 32., 23., 1.7, c);
        p.round(27.5, 25.5, 3., 3., 1.5, c);
    } else {
        for row in [22., 30.] {
            p.round(22., row - 1.5, 3., 3., 1.5, c);
            p.round(28., row - 1., 10., 2., 1., c);
        }
    }
    p.tracked(
        "Segoe UI", label, 46., 14., 63., 24., 12., 700, 2., st.ink, -1,
    );
    if !detail.is_empty() {
        p.alpha(115., 20., 1., 12., 0., st.ink, 0.35);
        p.tracked(
            "Segoe UI",
            detail,
            128.,
            14.,
            153.,
            24.,
            13.,
            500,
            0.,
            mix(st.ink, st.surface, 0.20),
            -1,
        );
    }
}

fn focus(p: &mut Paint, st: Style, s: &Session) {
    let remain = s.remaining();
    let duration = s.minutes * 60;
    let elapsed = 1. - remain as f32 / duration as f32;
    let (state, action) = if remain == 0 {
        ("Complete", "Again")
    } else if s.running() {
        ("In progress", "Pause")
    } else if remain == duration {
        ("Ready", "Start")
    } else {
        ("Paused", "Resume")
    };
    let face = st.typeface();
    let spacing = st.tracking as f32;
    let soft = mix(st.ink, st.surface, 0.24);
    heading(p, st, "FOCUS", state);
    let goal = if s.goal.is_empty() {
        "Set a study goal"
    } else {
        &s.goal
    };
    p.tracked(
        face,
        goal,
        22.,
        43.,
        275.,
        35.,
        20.,
        st.weight,
        spacing * 0.15,
        st.ink,
        -1,
    );
    p.alpha(305., 47., 27., 27., 13.5, st.ink, 0.08);
    glyph(p, '\u{e70f}', 318.5, 60.5, 16., st.ink);
    let time = format!("{:02}:{:02}", remain / 60, remain % 60);
    let pct = format!("{}%", (duration - remain) * 100 / duration);
    match st.look {
        0 => {
            p.tracked(
                face, &time, 22., 77., 310., 94., 84., st.weight, spacing, st.ink, 0,
            );
            progress(p, st, 22., 181., 310., elapsed);
            let x = 22. + 310. * elapsed;
            p.poly(
                &[(x, 175.), (x + 6., 181.), (x, 187.), (x - 6., 181.)],
                st.accent,
            );
        }
        1 => {
            // A minute dial for progress and a separate, large remaining time.
            let (x, y) = (74., 136.);
            for k in 0..40 {
                let (dx, dy) = (k as f32 * TAU / 40.).sin_cos();
                let d = if k % 5 == 0 { 44. } else { 47. };
                p.line(
                    x + dx * d,
                    y + dy * d,
                    x + dx * 50.,
                    y + dy * 50.,
                    1.45,
                    if k % 5 == 0 {
                        soft
                    } else {
                        mix(st.surface, st.ink, 0.32)
                    },
                );
            }
            ring(p, st, x, y, 36., 6., elapsed);
            let (sx, sy) = (elapsed * TAU).sin_cos();
            let (u, v) = (x + 36. * sx, y - 36. * sy);
            p.round(u - 5., v - 5., 10., 10., 5., st.accent);
            p.round(u - 2., v - 2., 4., 4., 2., readable(st.accent));
            p.tracked(
                face,
                &pct,
                x - 28.,
                y - 14.,
                56.,
                28.,
                20.,
                st.weight,
                0.,
                st.ink,
                0,
            );
            p.tracked(
                face, &time, 141., 93., 191., 63., 66., st.weight, spacing, st.ink, 0,
            );
            p.tracked(
                "Segoe UI",
                "REMAINING",
                141.,
                159.,
                191.,
                23.,
                11.,
                600,
                2.4,
                soft,
                0,
            );
        }
        _ => {
            p.tracked(
                face, &time, 22., 80., 217., 80., 69., st.weight, spacing, st.ink, -1,
            );
            p.tracked(
                "Segoe UI", "ELAPSED", 245., 93., 87., 19., 11., 600, 1.5, soft, 1,
            );
            p.tracked(
                face, &pct, 245., 113., 87., 33., 25., st.weight, 0., st.ink, 1,
            );
            progress(p, st, 22., 177., 310., elapsed);
        }
    }
    let r = (st.radius * 0.66).min(20.);
    p.alpha(19., 202., 127., 40., r, st.ink, 0.09);
    for (x, plus, enabled) in [(37., false, s.minutes > 5), (128., true, s.minutes < 180)] {
        let color = if enabled {
            st.ink
        } else {
            mix(st.surface, st.ink, 0.4)
        };
        p.round(x - 6., 221., 12., 2., 1., color);
        if plus {
            p.round(x - 1., 216., 2., 12., 1., color);
        }
    }
    p.text(
        &format!("{}m", s.minutes),
        55.,
        202.,
        55.,
        40.,
        15.,
        600,
        st.ink,
        0,
    );
    p.round(155., 202., 102., 40., r, st.accent);
    let on = readable(st.accent);
    if s.running() && remain > 0 {
        for x in [172., 178.] {
            p.round(x, 216., 3., 12., 1., on);
        }
    } else {
        p.poly(&[(172., 215.5), (182., 222.), (172., 228.5)], on);
    }
    p.text(action, 185., 202., 66., 40., 15., 600, on, 0);
    p.alpha(265., 202., 67., 40., r, st.ink, 0.09);
    p.text("Reset", 265., 202., 67., 40., 15., 600, st.ink, 0);
}

fn tick(p: &Paint, x: f32, y: f32, c: u32) {
    p.line(x - 4.6, y - 0.5, x - 1., y + 3.1, 2., c);
    p.line(x - 1.9, y + 3.1, x + 5., y - 3.7, 2., c);
}

// An empty notebook, using the same accent as the live checklist.
fn notebook(p: &Paint, st: Style) {
    p.alpha(134., 118., 86., 86., 43., st.accent, 0.12);
    p.round(153., 133., 48., 56., 7., mix(st.surface, st.ink, 0.8));
    for x in [165., 189.] {
        p.round(x - 2., 128., 4., 11., 2., st.accent);
    }
    for j in 0..3 {
        let y = 148. + j as f32 * 11.;
        p.round(161., y, 4., 4., 2., st.surface);
        p.round(170., y + 1., 22. - j as f32 * 4., 2., 1., st.surface);
    }
    p.round(185., 170., 28., 28., 14., st.accent);
    tick(p, 199., 184., readable(st.accent));
}

const FIRST_ROW: f32 = 91.;
const ROW_HEIGHT: f32 = 33.;
const REMOVE_X: f32 = 299.;
fn tasks(p: &mut Paint, st: Style, s: &Session, hover: bool) {
    let count = s.tasks.iter().filter(|(_, done)| *done).count();
    let total = s.tasks.len();
    let done = count as f32 / total.max(1) as f32;
    let muted = mix(st.surface, st.ink, 0.69);
    let tm = unsafe { GetLocalTime() };
    let date = format!(
        "{} {} {}",
        DAYS[tm.wDayOfWeek as usize],
        tm.wDay,
        MONTHS[tm.wMonth as usize - 1]
    );
    let summary = match total - count {
        _ if total == 0 => "".to_owned(),
        0 => "All done".to_owned(),
        n => format!("{n} left"),
    };
    heading(p, st, "TASKS", &summary);
    p.tracked(
        st.typeface(),
        &date,
        22.,
        38.,
        202.,
        42.,
        28.,
        st.weight,
        st.tracking as f32 * 0.4,
        st.ink,
        -1,
    );
    if total > 0 {
        let glass = st.look == 1;
        let right = if glass { 284. } else { 332. };
        p.tracked(
            st.typeface(),
            &format!("{count} / {total}"),
            230.,
            42.,
            right - 230.,
            34.,
            17.,
            st.weight,
            0.,
            st.ink,
            1,
        );
        if glass {
            ring(p, st, 314., 59., 15., 4., done);
        } else {
            progress(p, st, 22., 84., 309., done);
        }
    } else {
        notebook(p, st);
        p.text("No tasks yet", 20., 208., 314., 30., 18., 600, st.ink, 0);
        p.text(
            "Add up to six for today",
            20.,
            238.,
            314.,
            24.,
            14.,
            400,
            muted,
            0,
        );
    }
    let next = s.tasks.iter().position(|(_, checked)| !*checked);
    for (i, (text, checked)) in s.tasks.iter().enumerate().take(6) {
        let y = FIRST_ROW + i as f32 * ROW_HEIGHT;
        let cy = y + 16.;
        let r = [4., 8., 2.][st.look];
        let current = Some(i) == next;
        if current && st.look == 1 {
            p.alpha(14., y + 0.5, 326., 31., 10., st.accent, 0.135);
        }
        if *checked {
            p.round(22., cy - 8., 16., 16., r, st.accent);
            tick(p, 30., cy, readable(st.accent));
        } else {
            p.outline(
                22.,
                cy - 8.,
                16.,
                16.,
                r,
                1.6,
                if current { st.accent } else { muted },
            );
        }
        p.tracked(
            st.typeface(),
            text,
            51.,
            y,
            REMOVE_X - 54.,
            32.,
            16.,
            if current {
                st.weight.clamp(500, 700)
            } else {
                st.weight.min(500)
            },
            0.,
            if *checked { muted } else { st.ink },
            -1,
        );
        if hover {
            glyph(p, '\u{e711}', 319., cy, 14., muted);
        }
        if st.look != 1 && i + 1 < total {
            p.alpha(51., y + 32., 279., 1., 0., st.ink, 0.10);
        }
    }
    if total < 6 {
        let r = (st.radius * 0.65).min(18.);
        p.alpha(20., 297., 314., 36., r, st.accent, 0.20);
        p.round(134., 314., 12., 2., 1., st.ink);
        p.round(139., 309., 2., 12., 1., st.ink);
        p.text("Add task", 153., 297., 70., 36., 15., 600, st.ink, 0);
    } else {
        p.text(
            "List full   ·   Remove a task to add another",
            20.,
            297.,
            314.,
            36.,
            13.,
            500,
            muted,
            0,
        );
    }
}

const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn system(p: &mut Paint, st: Style, use24: bool) {
    let tm = unsafe { GetLocalTime() };
    let hour = if use24 {
        tm.wHour
    } else {
        (tm.wHour + 11) % 12 + 1
    };
    let time = format!("{hour:02}:{:02}", tm.wMinute);
    let date = format!(
        "{} {} {}",
        DAYS[tm.wDayOfWeek as usize],
        tm.wDay,
        MONTHS[tm.wMonth as usize - 1]
    );
    let ram = crate::telemetry::memory_status();
    let pct = crate::telemetry::label(ram.map(|v| v.load), "%");
    let font = st.typeface();
    let muted = mix(st.surface, st.ink, 0.78);
    let period = if use24 {
        ""
    } else if tm.wHour < 12 {
        "  AM"
    } else {
        "  PM"
    };
    let left = 19.;
    p.tracked(
        "Segoe UI",
        &format!("{date}{period}"),
        left,
        14.,
        136.,
        20.,
        13.,
        600,
        0.6,
        muted,
        -1,
    );
    p.tracked(
        font,
        &time,
        left,
        37.,
        131.,
        56.,
        46.,
        st.weight,
        st.tracking as f32,
        st.ink,
        -1,
    );
    let capacity = ram.map_or_else(
        || "Memory unavailable".to_owned(),
        |m| format!("{:.1} / {:.1} GB", m.used_gb, m.total_gb),
    );
    if st.look == 1 {
        p.tracked(
            "Segoe UI", &capacity, left, 94., 147., 22., 13., 500, 0., muted, -1,
        );
        if let Some(m) = ram {
            ring(p, st, 221., 77., 39., 7., m.load / 100.);
        }
        p.tracked(
            "Segoe UI", "RAM", 191., 53., 60., 16., 10., 700, 1.3, muted, 0,
        );
        p.tracked(
            font, &pct, 191., 71., 60., 28., 23., st.weight, 0., st.ink, 0,
        );
    } else {
        p.alpha(157., 30., 1., 60., 0., st.ink, 0.17);
        p.tracked(
            "Segoe UI", "RAM", 174., 34., 90., 17., 11., 700, 1.5, muted, -1,
        );
        p.tracked(
            font, &pct, 174., 51., 90., 39., 29., st.weight, 0., st.ink, -1,
        );
        if let Some(m) = ram {
            progress(p, st, left, 108., 112., m.load / 100.);
        }
        p.tracked(
            "Segoe UI", &capacity, 140., 97., 126., 22., 13., 500, 0., muted, 1,
        );
    }
}

pub fn draw(p: &mut Paint, t: &Theme, i: usize, s: &Session, hover: bool) {
    let (w, h) = size(i, t);
    let st = t.style(i);
    if i == 0 {
        crate::clock::draw(p, st, t.use24, hover);
    } else if i == 3 {
        crate::hud::draw_widget(p, t, hover);
    } else {
        surface(p, st, w, h);
        match i {
            1 => focus(p, st, s),
            2 => tasks(p, st, s, hover),
            4 => system(p, st, t.use24),
            _ => unreachable!(),
        }
    }
    if hover {
        // Match the two runtime hit centers; pin state stays visible even over
        // a bright picture or fully transparent widget.
        p.round(w - 62., 4., 58., 28., 14., 0x1b1d23);
        p.outline(w - 61.5, 4.5, 57., 27., 13.5, 1., 0x434650);
        let pin = t.widgets[i].pin;
        if pin {
            p.round(w - 58., 7., 22., 22., 11., st.accent);
        }
        glyph(
            p,
            '\u{e718}',
            w - 47.,
            18.,
            15.,
            if pin { readable(st.accent) } else { 0xf8f8fa },
        );
        glyph(p, '\u{e711}', w - 19., 18., 14., 0xf8f8fa);
    }
}

pub fn click(i: usize, x: f32, y: f32, s: &mut Session) {
    match i {
        1 if (44.0..80.).contains(&y) => {
            if let Some(g) = dialog::ask("Study goal", "What do you want to finish?", &s.goal, 30) {
                s.goal = g
            }
        }
        1 if (198.0..247.).contains(&y) => match x as i32 {
            19..=55 => s.adjust(-5),
            110..=146 => s.adjust(5),
            155..=257 => s.toggle(),
            265..=332 => s.reset(),
            _ => {}
        },
        2 if (297.0..335.).contains(&y) && s.tasks.len() < 6 => {
            if let Some(t) = dialog::ask("Add task", "What do you want to do today?", "", 32) {
                s.add(&t)
            }
        }
        2 if (FIRST_ROW..FIRST_ROW + ROW_HEIGHT * 6.).contains(&y) => {
            let n = ((y - FIRST_ROW) / ROW_HEIGHT) as usize;
            if x >= REMOVE_X {
                s.remove(n)
            } else {
                s.check(n)
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_button_centres_and_task_rows_match_the_layout() {
        let mut s = Session::default();
        click(1, 37., 222., &mut s);
        assert_eq!(s.minutes, 20);
        click(1, 128., 222., &mut s);
        assert_eq!(s.minutes, 25);
        click(1, 206., 222., &mut s);
        assert!(s.running());
        click(1, 206., 222., &mut s);
        assert!(!s.running());
        click(1, 299., 222., &mut s);
        assert_eq!(s.remaining(), 25 * 60);
        for i in 0..6 {
            s.add(&format!("Task {i}"));
        }
        for i in 0..6 {
            click(2, 30., 107. + i as f32 * 33., &mut s);
            assert!(s.tasks[i].1);
        }
        click(2, 319., 107. + 3. * 33., &mut s);
        assert_eq!(s.tasks.len(), 5);
        assert_eq!(s.tasks[3].0, "Task 4");
    }
}
