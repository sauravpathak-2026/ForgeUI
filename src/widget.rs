//! Studio and the runtime draw from the same coordinates and visual style.
use crate::{
    design::Style,
    dialog,
    model::Theme,
    paint::{Paint, mix},
    palette::readable,
    session::Session,
};
use std::f32::consts::{FRAC_PI_2, TAU};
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

// A nearly transparent hit surface keeps controls usable on a fully clear layer.
// Rounded corners remain transparent to the windows underneath.
pub(crate) fn surface(p: &Paint, st: Style, w: f32, h: f32) {
    let a = st.opacity as f32 / 100.;
    let r = st.radius.clamp(0., h.min(w) * 0.5);
    let glass = st.look == 1;
    let inset = if glass && a > 0. { 1. } else { 0. };
    if glass && a > 0. {
        p.alpha(0., 0., w, h, r, st.ink, 0.28 * a);
    }
    p.alpha(
        inset,
        inset,
        w - 2. * inset,
        h - 2. * inset,
        (r - inset).max(0.),
        st.surface,
        a.max(0.008),
    );
    if glass {
        // Taper the upper highlight along the curved edge.
        let span = (h - 2. * r).max(0.);
        for i in 0..24 {
            let u = i as f32 / 24.;
            p.alpha(
                2.,
                2.,
                w - 4.,
                h - 4. - span * u,
                (r - 2.).max(0.),
                st.ink,
                0.004 * a * (span / h),
            );
        }
        p.alpha(r + 1., 0., w - r * 2. - 2., 1., 0., st.ink, 0.36 * a);
    }
    if st.glow {
        for i in 0..20 {
            let u = i as f32 / 20.;
            let width = w * (0.75 - 0.62 * u);
            let height = h * (0.95 - 0.65 * u);
            let pad = (r + 2. - height.min(width) * 0.5).max(2.).min(h - height);
            p.alpha(
                pad,
                pad,
                width,
                height,
                (r - 1.).max(0.).min(width.min(height) * 0.5),
                st.accent,
                0.012 * a,
            );
        }
    }
}

fn header(p: &mut Paint, st: Style, title: &str, status: &str) {
    let y = 27.;
    let x = match st.look {
        0 => {
            p.round(22., y - 1., 18., 2., 1., st.accent);
            51.
        }
        1 => {
            p.alpha(20., y - 8., 16., 16., 8., st.accent, 0.18);
            p.round(24., y - 4., 8., 8., 4., st.accent);
            45.
        }
        _ => {
            for j in 0..3 {
                let x = 22. + j as f32 * 5.;
                p.line(x, y + 5., x + 4., y - 5., 2., st.accent);
            }
            46.
        }
    };
    p.tracked(
        "Segoe UI",
        title,
        x,
        y - 12.,
        111.,
        24.,
        12.,
        700,
        if st.look == 0 { 2.6 } else { 1.6 },
        st.ink,
        -1,
    );
    if !status.is_empty() {
        p.text(
            status,
            163.,
            y - 12.,
            111.,
            24.,
            13.,
            500,
            mix(st.surface, st.ink, 0.80),
            1,
        );
    }
}

// A circular gauge has a stationary start mark at noon, and the data endpoint
// advances clockwise. Interpolate the last segment to keep small changes visible.
fn ring(p: &Paint, st: Style, x: f32, y: f32, r: f32, fraction: f32) {
    let t = 4.;
    let n = (r * 2.4).ceil();
    let len = fraction.clamp(0., 1.) * n;
    let point = |i: f32| {
        let (sin, cos) = (TAU * i / n - FRAC_PI_2).sin_cos();
        (x + cos * r, y + sin * r)
    };
    p.outline(
        x - r,
        y - r,
        r * 2.,
        r * 2.,
        r,
        t,
        mix(st.surface, st.ink, 0.18),
    );
    for i in 0..len.ceil() as u32 {
        let (x1, y1) = point(i as f32);
        let (x2, y2) = point((i as f32 + 1.).min(len));
        p.line(x1, y1, x2, y2, t, st.accent);
        p.round(x1 - t * 0.5, y1 - t * 0.5, t, t, t * 0.5, st.accent);
    }
    let (x1, y1) = point(len);
    if st.glow {
        p.alpha(x1 - 7., y1 - 7., 14., 14., 7., st.accent, 0.20);
    }
    p.round(x1 - 3.5, y1 - 3.5, 7., 7., 3.5, st.accent);
}

pub(crate) fn progress(p: &Paint, st: Style, x: f32, y: f32, width: f32, fraction: f32) {
    let amount = fraction.clamp(0., 1.) * width;
    if st.look == 2 {
        let cells = (width / 9.).round().max(1.) as usize;
        let cell = (width + 2.) / cells as f32;
        for j in 0..cells {
            let d = j as f32 * cell;
            let color = if d < amount {
                st.accent
            } else {
                mix(st.surface, st.ink, 0.22)
            };
            p.round(x + d, y - 4., cell - 2., 8., 1., color);
        }
    } else {
        let t = if st.look == 0 { 2. } else { 5. };
        p.alpha(x, y - t * 0.5, width, t, t * 0.5, st.ink, 0.22);
        if amount > 0. {
            p.round(x, y - t * 0.5, amount, t, t * 0.5, st.accent);
        }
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
    header(p, st, "FOCUS", state);
    let face = st.typeface();
    let spacing = st.tracking as f32;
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
        277.,
        36.,
        20.,
        st.weight,
        spacing * 0.15,
        st.ink,
        -1,
    );
    glyph(p, '\u{e70f}', 319., 61., 18., st.ink);
    let time = format!("{:02}:{:02}", remain / 60, remain % 60);
    match st.look {
        0 => {
            p.tracked(
                face, &time, 17., 75., 320., 99., 78., st.weight, spacing, st.ink, 0,
            );
            progress(p, st, 22., 182., 310., elapsed);
            p.round(18. + elapsed * 310., 178., 8., 8., 4., st.accent);
        }
        1 => {
            ring(p, st, 69., 134., 41., elapsed);
            let percent = format!("{}%", (elapsed * 100.).floor() as i32);
            p.tracked(
                face, &percent, 31., 117., 76., 34., 19., st.weight, 0., st.ink, 0,
            );
            p.tracked(
                face, &time, 122., 90., 211., 87., 61., st.weight, spacing, st.ink, 0,
            );
        }
        _ => {
            p.tracked(
                face, &time, 18., 78., 226., 84., 62., st.weight, spacing, st.ink, -1,
            );
            p.text("ELAPSED", 248., 95., 84., 19., 11., 700, st.ink, 1);
            let percent = format!("{}%", (elapsed * 100.).floor() as i32);
            p.tracked(
                face, &percent, 248., 111., 84., 36., 24., st.weight, 0., st.ink, 1,
            );
            progress(p, st, 22., 176., 310., elapsed);
        }
    }
    let r = (st.radius * 0.6).min(20.);
    p.alpha(19., 202., 127., 40., r, st.ink, 0.10);
    p.text("−", 19., 202., 36., 40., 21., 500, st.ink, 0);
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
    p.text("+", 110., 202., 36., 40., 21., 500, st.ink, 0);
    p.round(155., 202., 102., 40., r, st.accent);
    p.text(
        action,
        155.,
        202.,
        102.,
        40.,
        16.,
        600,
        readable(st.accent),
        0,
    );
    p.alpha(265., 202., 67., 40., r, st.ink, 0.10);
    p.text("Reset", 265., 202., 67., 40., 15., 600, st.ink, 0);
}

fn tasks(p: &mut Paint, st: Style, s: &Session, hover: bool) {
    let count = s.tasks.iter().filter(|(_, done)| *done).count();
    let total = s.tasks.len();
    let done = count as f32 / total.max(1) as f32;
    let face = st.typeface();
    let muted = mix(st.surface, st.ink, 0.75);
    header(
        p,
        st,
        "TODAY",
        if count == total && total > 0 {
            "All done"
        } else {
            ""
        },
    );
    p.tracked(
        face,
        "Daily tasks",
        20.,
        40.,
        204.,
        42.,
        29.,
        st.weight,
        st.tracking as f32 * 0.55,
        st.ink,
        -1,
    );
    let n = format!("{count} / {total}");
    let count_width = if st.look == 1 { 61. } else { 105. };
    p.tracked(
        face,
        &n,
        226.,
        44.,
        count_width,
        34.,
        18.,
        st.weight,
        0.,
        st.ink,
        1,
    );
    if st.look == 1 {
        ring(p, st, 315., 61., 14., done);
    } else {
        progress(p, st, 22., 86., 309., done);
    }
    if total == 0 {
        // Small hand-drawn ruled sheet for the empty state.
        let x = 154.;
        let y = 136.;
        p.alpha(x, y, 46., 54., 8., st.ink, 0.08);
        p.outline(x, y, 46., 54., 8., 1.4, muted);
        for j in 0..3 {
            let cy = y + 14. + j as f32 * 13.;
            p.round(x + 18., cy - 1., 19. - j as f32 * 3., 2., 1., muted);
            p.round(x + 8., cy - 2., 4., 4., 2., st.accent);
        }
        p.round(x + 29., y + 36., 24., 24., 12., st.accent);
        glyph(p, '\u{e73e}', x + 41., y + 48., 16., readable(st.accent));
        p.text("No tasks yet", 20., 204., 314., 32., 17., 500, st.ink, 0);
    }
    for (i, (text, checked)) in s.tasks.iter().take(6).enumerate() {
        let y = 91. + i as f32 * 33.;
        let r = match st.look {
            0 => 4.,
            1 => 8.,
            _ => 2.,
        };
        if *checked {
            p.round(22., y + 8., 16., 16., r, st.accent);
            glyph(p, '\u{e73e}', 30., y + 16., 14., readable(st.accent));
        } else {
            p.outline(22., y + 8., 16., 16., r, 1.45, muted);
        }
        p.tracked(
            face,
            text,
            50.,
            y,
            247.,
            32.,
            16.,
            st.weight.min(600),
            0.,
            if *checked { muted } else { st.ink },
            -1,
        );
        if hover {
            glyph(p, '\u{e711}', 319., y + 16., 15., muted);
        }
        if st.look == 0 && i + 1 < total {
            p.alpha(50., y + 32., 248., 1., 0., st.ink, 0.11);
        }
    }
    let more = total < 6;
    p.alpha(
        20.,
        297.,
        314.,
        36.,
        (st.radius * 0.6).min(18.),
        st.accent,
        if more { 0.20 } else { 0.09 },
    );
    p.text(
        if more {
            "+   Add task"
        } else {
            "Six tasks   ·   × to remove"
        },
        20.,
        297.,
        314.,
        36.,
        15.,
        600,
        st.ink,
        0,
    );
}

fn system(p: &mut Paint, st: Style, use24: bool) {
    let tm = unsafe { GetLocalTime() };
    let hour = if use24 {
        tm.wHour
    } else {
        (tm.wHour + 11) % 12 + 1
    };
    let time = format!("{hour:02}:{:02}", tm.wMinute);
    let ram = crate::telemetry::memory();
    let pct = crate::telemetry::label(ram, "%");
    let font = st.typeface();
    let day = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][tm.wDayOfWeek as usize];
    let month = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ][tm.wMonth as usize - 1];
    let meridiem = if use24 {
        ""
    } else if tm.wHour < 12 {
        "  ·  AM"
    } else {
        "  ·  PM"
    };
    let stamp = format!("{} {} {}{meridiem}", day, tm.wDay, month);
    header(p, st, "SYSTEM", "");
    let glass = st.look == 1;
    let y = if glass { 42. } else { 34. };
    p.tracked(
        font,
        &time,
        20.,
        y,
        142.,
        54.,
        42.,
        st.weight,
        st.tracking as f32,
        st.ink,
        -1,
    );
    p.text(
        &stamp,
        22.,
        y + 50.,
        143.,
        24.,
        13.,
        500,
        mix(st.surface, st.ink, 0.78),
        -1,
    );
    if glass {
        if let Some(v) = ram {
            ring(p, st, 222., 76., 38., v / 100.);
        }
        p.text("RAM", 191., 54., 62., 18., 11., 700, st.ink, 0);
        p.tracked(
            font, &pct, 191., 70., 62., 30., 21., st.weight, 0., st.ink, 0,
        );
    } else {
        p.text("RAM", 176., 44., 87., 21., 12., 700, st.ink, 1);
        p.tracked(
            font,
            &pct,
            166.,
            63.,
            97.,
            34.,
            26.,
            st.weight,
            st.tracking as f32 * 0.4,
            st.ink,
            1,
        );
        if let Some(v) = ram {
            progress(p, st, 22., 113., 241., v / 100.);
        }
    }
}

pub fn draw(p: &mut Paint, t: &Theme, i: usize, s: &Session, hover: bool) {
    let (w, h) = size(i, t);
    let st = t.style(i);
    if i == 0 {
        crate::clock::draw(p, st, t.use24, hover);
    } else if i == 3 {
        crate::hud::draw(p, t);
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
        2 if (91.0..289.).contains(&y) => {
            let n = ((y - 91.) / 33.) as usize;
            if x >= 299. { s.remove(n) } else { s.check(n) }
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
