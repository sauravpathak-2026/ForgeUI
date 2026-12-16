//! The same 520 × 230 composition is used in the designer and the live window.
//! Read the clock once per render so all three date fields and both hands agree.
use crate::{
    design::Style,
    paint::{Paint, mix},
};
use std::f32::consts::TAU;
use windows::Win32::System::SystemInformation::GetLocalTime;

const DAYS: [&str; 7] = [
    "SUNDAY",
    "MONDAY",
    "TUESDAY",
    "WEDNESDAY",
    "THURSDAY",
    "FRIDAY",
    "SATURDAY",
];
const MONTHS: [&str; 12] = [
    "JANUARY",
    "FEBRUARY",
    "MARCH",
    "APRIL",
    "MAY",
    "JUNE",
    "JULY",
    "AUGUST",
    "SEPTEMBER",
    "OCTOBER",
    "NOVEMBER",
    "DECEMBER",
];

struct Time {
    hour: u16,
    minute: u16,
    weekday: usize,
    day: u16,
    month: usize,
    year: u16,
    use24: bool,
}

impl Time {
    fn digits(&self) -> String {
        let hour = if self.use24 {
            self.hour
        } else {
            (self.hour + 11) % 12 + 1
        };
        format!("{hour:02}:{:02}", self.minute)
    }

    fn period(&self) -> &'static str {
        if self.use24 {
            "24H"
        } else if self.hour < 12 {
            "AM"
        } else {
            "PM"
        }
    }

    fn hands(&self) -> (f32, f32) {
        let minute = self.minute as f32 / 60.;
        (((self.hour % 12) as f32 + minute) / 12., minute)
    }
}

pub fn draw(p: &mut Paint, style: Style, use24: bool, hover: bool) {
    let tm = unsafe { GetLocalTime() };
    let t = Time {
        hour: tm.wHour,
        minute: tm.wMinute,
        weekday: tm.wDayOfWeek as usize,
        day: tm.wDay,
        month: tm.wMonth as usize - 1,
        year: tm.wYear,
        use24,
    };
    paint_face(p, style, &t, hover);
}

fn paint_face(p: &mut Paint, s: Style, t: &Time, hover: bool) {
    // Zero alpha makes a layered window pass mouse events through to the
    // desktop. One alpha step keeps a text-only clock easy to drag.
    let opacity = (s.opacity as f32 / 100.).max(1. / 255.);
    let radius = s.radius.clamp(0., 112.);
    p.alpha(1., 1., 518., 228., radius, s.surface, opacity);
    if hover {
        p.alpha(1., 1., 518., 228., radius, s.surface, 0.18);
    }
    match s.look {
        1 => glass(p, s, t),
        2 => instrument(p, s, t),
        _ => editorial(p, s, t),
    }
}

// A soft falloff confined to the supplied rectangle, including on a WIC
// surface whose origin and scale differ from the Studio preview.
fn haze(p: &Paint, center: (f32, f32), size: (f32, f32), c: u32, strength: f32) {
    for i in (1..=20).rev() {
        let r = i as f32 / 20.;
        let (rx, ry) = (size.0 * r, size.1 * r);
        p.alpha(
            center.0 - rx,
            center.1 - ry,
            2. * rx,
            2. * ry,
            rx.min(ry),
            c,
            strength * (1. - r) * 0.1,
        );
    }
}

fn editorial(p: &mut Paint, s: Style, t: &Time) {
    let digits = t.digits();
    let mut date = format!("{}  {}  {}", t.day, MONTHS[t.month], t.year);
    if !t.use24 {
        date.push_str("   ·   ");
        date.push_str(t.period());
    }
    if s.glow {
        haze(p, (260., 115.), (259., 114.), s.surface, 0.40);
        haze(p, (260., 154.), (148., 70.), s.accent, 0.20);
    }
    for (offset, c) in [(1.6, mix(s.surface, s.ink, 0.10)), (0., s.ink)] {
        p.tracked(
            "Segoe UI",
            DAYS[t.weekday],
            100.,
            10. + offset,
            320.,
            34.,
            20.,
            600,
            7.,
            c,
            0,
        );
        p.tracked(
            s.typeface(),
            &digits,
            12.,
            29. + offset,
            496.,
            156.,
            154.,
            s.weight,
            s.tracking as f32,
            c,
            0,
        );
        p.tracked(
            "Segoe UI",
            &date,
            36.,
            183. + offset,
            448.,
            35.,
            18.,
            600,
            3.8,
            c,
            0,
        );
    }
    // A pair of fine rules and diamond stops frame the dateline.
    for direction in [-1., 1.] {
        let x = 260. + direction * 116.;
        p.line(
            x + direction * 11.,
            28.,
            x + direction * 72.,
            28.,
            1.5,
            s.accent,
        );
        p.poly(
            &[(x - 4., 28.), (x, 24.), (x + 4., 28.), (x, 32.)],
            s.accent,
        );
    }
}

fn glass(p: &mut Paint, s: Style, t: &Time) {
    let radius = s.radius.clamp(0., 112.);
    let alpha = s.opacity as f32 / 100.;
    let glint = mix(s.surface, s.ink, 0.52);
    if alpha > 0. {
        // Broad top shimmer, then a fine edge that catches the light.
        for i in 1..=18 {
            let k = i as f32 / 18.;
            p.alpha(
                1.,
                1.,
                518.,
                (1. - k) * 125. + 102.,
                radius.min(51.),
                0xffffff,
                0.0045 * alpha,
            );
        }
        p.outline(
            1.5,
            1.5,
            517.,
            227.,
            radius,
            1.2,
            mix(s.surface, glint, 0.72),
        );
        let edge = radius.max(32.);
        p.line(edge + 2., 1.5, 518. - edge, 1.5, 1.5, glint);
    }
    if s.glow {
        haze(p, (122., 89.), (117., 83.), s.accent, 0.33);
        haze(p, (404., 150.), (104., 73.), s.accent, 0.30);
    }
    p.tracked(
        "Segoe UI",
        DAYS[t.weekday],
        34.,
        28.,
        232.,
        32.,
        19.,
        600,
        4.,
        s.ink,
        -1,
    );
    if !t.use24 {
        p.tracked(
            "Segoe UI",
            t.period(),
            270.,
            28.,
            54.,
            32.,
            18.,
            700,
            2.,
            s.ink,
            1,
        );
    }
    p.tracked(
        s.typeface(),
        &t.digits(),
        26.,
        49.,
        302.,
        124.,
        111.,
        s.weight,
        s.tracking as f32,
        s.ink,
        0,
    );

    // Monday-first week strip. Local SYSTEMTIME starts on Sunday.
    for (i, day) in ["M", "T", "W", "T", "F", "S", "S"].into_iter().enumerate() {
        let x = 48. + 42.6 * i as f32;
        let today = i == (t.weekday + 6) % 7;
        if today {
            p.round(x - 16., 167., 32., 32., 16., s.accent);
        }
        let mark = if today { on_accent(s.accent) } else { s.ink };
        p.text(
            day,
            x - 15.,
            167.,
            30.,
            32.,
            16.,
            if today { 700 } else { 500 },
            mark,
            0,
        );
    }
    // A two-ring tear-off calendar. The fine separator runs behind the rings.
    let cr = radius.min(19.);
    p.alpha(351., 46., 136., 143., cr, s.surface, 0.49);
    p.alpha(351., 46., 136., 143., cr, s.ink, 0.10);
    p.outline(351., 46., 136., 143., cr, 1.2, glint);
    for x in [381., 457.] {
        p.round(x - 4., 36., 8., 22., 4., s.accent);
    }
    p.tracked(
        "Segoe UI",
        &MONTHS[t.month][..3],
        356.,
        58.,
        126.,
        33.,
        19.,
        700,
        3.,
        s.ink,
        0,
    );
    p.alpha(352., 96., 134., 1., 0., s.ink, 0.29);
    p.tracked(
        s.typeface(),
        &format!("{:02}", t.day),
        355.,
        95.,
        128.,
        87.,
        72.,
        s.weight,
        s.tracking as f32 * 0.45,
        s.ink,
        0,
    );
}

fn on_accent(c: u32) -> u32 {
    crate::palette::readable(c)
}

// Unit vector in screen coordinates. Zero is twelve o'clock.
fn direction(turn: f32) -> (f32, f32) {
    let (dx, dy) = (turn * TAU).sin_cos();
    (dx, -dy)
}

fn instrument(p: &mut Paint, s: Style, t: &Time) {
    let (x, y) = (115., 115.);
    let rim = mix(s.surface, s.ink, 0.31);
    let secondary = mix(s.ink, s.surface, 0.22);
    if s.glow {
        haze(p, (x, y), (112., 112.), s.accent, 0.37);
        haze(p, (417., 114.), (100., 95.), s.accent, 0.16);
    }
    p.alpha(x - 93., y - 93., 186., 186., 93., s.surface, 0.56);
    p.outline(x - 93., y - 93., 186., 186., 93., 1.4, rim);
    p.outline(
        x - 88.,
        y - 88.,
        176.,
        176.,
        88.,
        1.2,
        mix(s.surface, s.ink, 0.18),
    );
    for i in 0..60 {
        let (dx, dy) = direction(i as f32 / 60.);
        let (radius, thick, color) = if i % 15 == 0 {
            (69., 3.5, s.accent)
        } else if i % 5 == 0 {
            (72., 2.7, s.ink)
        } else {
            (78., 1.5, secondary)
        };
        p.line(
            x + radius * dx,
            y + radius * dy,
            x + 82. * dx,
            y + 82. * dy,
            thick,
            color,
        );
    }
    for (i, n) in ["12", "3", "6", "9"].into_iter().enumerate() {
        let (dx, dy) = direction(i as f32 / 4.);
        p.font(
            "Bahnschrift",
            n,
            x + dx * 55. - 15.,
            y + dy * 55. - 12.,
            30.,
            24.,
            15.,
            600,
            secondary,
            0,
        );
    }
    let (hour, minute) = t.hands();
    for (turn, len, thick, color) in [(hour, 43., 6., s.ink), (minute, 67., 3.5, s.accent)] {
        let (dx, dy) = direction(turn);
        let (ex, ey) = (x + dx * len, y + dy * len);
        p.line(x - dx * 9., y - dy * 9., ex, ey, thick + 2., s.surface);
        p.line(x - dx * 9., y - dy * 9., ex, ey, thick, color);
        p.round(
            ex - thick / 2.,
            ey - thick / 2.,
            thick,
            thick,
            thick / 2.,
            color,
        );
    }
    p.round(x - 7., y - 7., 14., 14., 7., s.accent);
    p.round(x - 3., y - 3., 6., 6., 3., s.surface);

    p.round(235., 43., 8., 8., 4., s.accent);
    p.tracked(
        "Bahnschrift",
        "LOCAL TIME",
        254.,
        31.,
        174.,
        33.,
        16.,
        600,
        2.8,
        secondary,
        -1,
    );
    p.tracked(
        "Bahnschrift",
        t.period(),
        435.,
        31.,
        54.,
        33.,
        16.,
        600,
        1.7,
        s.accent,
        1,
    );
    p.tracked(
        s.typeface(),
        &t.digits(),
        224.,
        59.,
        271.,
        105.,
        94.,
        s.weight,
        s.tracking as f32,
        s.ink,
        0,
    );
    p.rect(235., 158., 253., 1., rim);
    p.rect(235., 157., 30., 3., s.accent);
    let date = format!(
        "{}  /  {:02} {}  /  {}",
        &DAYS[t.weekday][..3],
        t.day,
        &MONTHS[t.month][..3],
        t.year
    );
    p.tracked(
        "Bahnschrift",
        &date,
        234.,
        169.,
        256.,
        35.,
        18.,
        500,
        1.8,
        secondary,
        0,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midnight_noon_and_partial_hours() {
        let mut t = Time {
            hour: 0,
            minute: 0,
            weekday: 0,
            day: 7,
            month: 4,
            year: 2026,
            use24: false,
        };
        assert_eq!(t.digits(), "12:00");
        assert_eq!(t.period(), "AM");
        t.hour = 12;
        assert_eq!(t.digits(), "12:00");
        assert_eq!(t.period(), "PM");
        t.hour = 15;
        t.minute = 30;
        assert_eq!(t.digits(), "03:30");
        assert_eq!(t.hands(), (3.5 / 12., 0.5));
        t.use24 = true;
        assert_eq!(t.digits(), "15:30");
        assert_eq!(direction(0.), (0., -1.));
    }
}
