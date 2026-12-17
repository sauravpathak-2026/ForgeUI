//! The same 520 × 230 composition is used in the designer and the live window.
//! Read the clock once per render so all three date fields and both hands agree.
use crate::{
    design::Style,
    paint::{Paint, mix},
};
use std::f32::consts::TAU;
use windows::Win32::System::SystemInformation::GetLocalTime;

pub(crate) const DAYS: [&str; 7] = [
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
    crate::widget::surface(p, s, 520., 230.);
    if hover {
        p.alpha(0., 0., 520., 230., s.radius, s.surface, 0.18);
    }
    match s.look {
        1 => glass(p, s, t),
        2 => instrument(p, s, t),
        _ => editorial(p, s, t),
    }
}

// The small landscape is a time-of-day illustration, not a local sunrise
// forecast. The sun follows a 06:00–18:00 arc, then the moon takes its place.
fn sky(t: &Time) -> (bool, f32, f32) {
    let daylight = (6..18).contains(&t.hour);
    let progress = ((t.hour + 6) % 12 * 60 + t.minute) as f32 / 720.;
    let angle = progress * TAU / 2.;
    (daylight, 420. - 31. * angle.cos(), 104. - 36. * angle.sin())
}

fn landscape(p: &Paint, s: Style, t: &Time) {
    let (daylight, x, y) = sky(t);
    let night = mix(0x0e1323, s.accent, 0.14);
    let paper = mix(0xfff9ea, s.accent, 0.18);
    let sky_ink = if daylight { paper } else { night };
    let ridge = mix(night, s.accent, if daylight { 0.74 } else { 0.48 });
    let lake = mix(ridge, paper, if daylight { 0.58 } else { 0.18 });

    // An arched window with a flat sill. Keep every detail inside the arch
    // without a clipping layer, even when the panel itself is transparent.
    p.round(354., 32., 132., 132., 66., sky_ink);
    p.rect(354., 98., 132., 100., sky_ink);
    if !daylight {
        for (sx, sy, r) in [
            (383., 65., 1.4),
            (411., 48., 1.),
            (445., 54., 1.5),
            (461., 73., 1.),
            (403., 90., 1.),
            (437., 96., 1.),
        ] {
            p.round(sx - r, sy - r, 2. * r, 2. * r, r, paper);
        }
    }
    let disc = if daylight {
        mix(s.accent, night, 0.12)
    } else {
        paper
    };
    if s.glow {
        for radius in [24., 28., 32.] {
            p.alpha(
                x - radius,
                y - radius,
                2. * radius,
                2. * radius,
                radius,
                disc,
                0.075,
            );
        }
    }
    p.round(x - 18., y - 18., 36., 36., 18., disc);
    if !daylight {
        p.round(x - 9., y - 22., 31., 31., 15.5, sky_ink);
    }
    p.poly(
        &[
            (354., 106.),
            (379., 118.),
            (406., 101.),
            (430., 122.),
            (467., 94.),
            (486., 105.),
            (486., 152.),
            (354., 152.),
        ],
        ridge,
    );
    p.poly(
        &[
            (354., 121.),
            (371., 110.),
            (416., 139.),
            (437., 125.),
            (453., 131.),
            (486., 114.),
            (486., 152.),
            (354., 152.),
        ],
        mix(night, ridge, 0.52),
    );
    p.rect(354., 152., 132., 46., lake);
    // Broken reflections follow the disc across the water.
    for (i, width) in [27., 18., 31., 12., 20., 9.].into_iter().enumerate() {
        p.round(
            x - width / 2.,
            155. + i as f32 * 5.,
            width,
            1.5,
            0.75,
            paper,
        );
    }
    p.poly(
        &[
            (354., 132.),
            (394., 151.),
            (365., 154.),
            (389., 166.),
            (420., 175.),
            (452., 163.),
            (479., 160.),
            (456., 154.),
            (486., 135.),
            (486., 198.),
            (354., 198.),
        ],
        night,
    );
}

fn editorial(p: &mut Paint, s: Style, t: &Time) {
    landscape(p, s, t);
    let digits = t.digits();
    let date = format!("{:02}   {}   {}", t.day, MONTHS[t.month], t.year);
    p.round(31., 39., 22., 3., 1.5, s.accent);
    // A fine offset edge keeps the transparent clock legible on photographs.
    for (offset, color) in [(1., crate::palette::readable(s.ink)), (0., s.ink)] {
        if offset > 0. && s.opacity > 60 {
            continue;
        }
        p.tracked(
            s.support(),
            DAYS[t.weekday],
            65.,
            28. + offset,
            205.,
            25.,
            16.,
            700,
            4.2,
            color,
            -1,
        );
        p.tracked(
            s.support(),
            t.period(),
            274.,
            28. + offset,
            51.,
            25.,
            15.,
            600,
            2.,
            color,
            1,
        );
        p.tracked(
            s.typeface(),
            &digits,
            30.,
            53. + offset,
            295.,
            120.,
            134.,
            s.weight,
            s.tracking as f32,
            color,
            -1,
        );
        p.tracked(
            s.support(),
            &date,
            31.,
            174. + offset,
            294.,
            30.,
            16.,
            600,
            3.1,
            color,
            -1,
        );
    }
}

// First Monday-based column and number of days. The current weekday comes
// from the same local time sample as the clock, including across midnight.
fn month_grid(t: &Time) -> (usize, usize) {
    let monday_based = (t.weekday + 6) % 7;
    let days_since_first = t.day as usize - 1;
    let column = (monday_based + 7 - days_since_first % 7) % 7;
    let leap = t.year % 4 == 0 && (t.year % 100 != 0 || t.year % 400 == 0);
    let days = match t.month {
        1 if leap => 29,
        1 => 28,
        3 | 5 | 8 | 10 => 30,
        _ => 31,
    };
    (column, days)
}

fn glass(p: &mut Paint, s: Style, t: &Time) {
    p.tracked(
        s.support(),
        DAYS[t.weekday],
        30.,
        36.,
        180.,
        28.,
        16.,
        700,
        2.8,
        s.ink,
        -1,
    );
    p.tracked(
        s.support(),
        t.period(),
        209.,
        36.,
        46.,
        28.,
        14.,
        600,
        1.5,
        s.ink,
        1,
    );
    p.tracked(
        s.typeface(),
        &t.digits(),
        29.,
        63.,
        226.,
        99.,
        91.,
        s.weight,
        s.tracking as f32,
        s.ink,
        -1,
    );
    let date = format!("{} {}  ·  {}", t.day, MONTHS[t.month], t.year);
    p.tracked(
        s.support(),
        &date,
        30.,
        163.,
        225.,
        32.,
        15.,
        600,
        1.3,
        s.ink,
        -1,
    );
    p.alpha(273., 32., 1., 166., 0., s.ink, 0.20);

    // Fill the same space for a four-, five- or six-week month.
    let (start, days) = month_grid(t);
    let rows = (start + days).div_ceil(7);
    let step = 144. / rows as f32;
    let column_x = |col: usize| 304. + 30. * col as f32;
    for (col, day) in ["M", "T", "W", "T", "F", "S", "S"].into_iter().enumerate() {
        p.font(
            s.support(),
            day,
            column_x(col) - 14.,
            28.,
            28.,
            24.,
            12.,
            700,
            s.ink,
            0,
        );
    }
    for d in 1..=days {
        let cell = start + d - 1;
        let x = column_x(cell % 7);
        let y = 57. + (cell / 7) as f32 * step + step / 2.;
        let (weight, color) = if d == t.day as usize {
            p.round(x - 12., y - 12., 24., 24., 12., s.accent);
            (700, crate::palette::readable(s.accent))
        } else {
            (500, s.ink)
        };
        p.font(
            s.support(),
            &d.to_string(),
            x - 14.,
            y - 12.,
            28.,
            24.,
            14.,
            weight,
            color,
            0,
        );
    }
}

// Unit vector in screen coordinates. Zero is twelve o'clock.
fn direction(turn: f32) -> (f32, f32) {
    let (dx, dy) = (turn * TAU).sin_cos();
    (dx, -dy)
}

fn instrument(p: &mut Paint, s: Style, t: &Time) {
    let (x, y) = (115., 115.);
    let steel = mix(s.surface, s.ink, 0.58);
    let rim = mix(s.surface, s.ink, 0.25);
    let secondary = mix(s.surface, s.ink, 0.85);
    p.alpha(19., 19., 192., 192., 96., s.surface, 0.45);
    p.outline(19., 19., 192., 192., 96., 1.6, steel);
    p.outline(23., 23., 184., 184., 92., 1., rim);
    p.outline(50., 50., 130., 130., 65., 1., rim);

    for i in 0..60 {
        let (dx, dy) = direction(i as f32 / 60.);
        let (inner, thick, color) = if i % 15 == 0 {
            (70., 4., s.accent)
        } else if i % 5 == 0 {
            (73., 3., s.ink)
        } else {
            (81., 1.5, steel)
        };
        p.line(
            x + inner * dx,
            y + inner * dy,
            x + 86. * dx,
            y + 86. * dy,
            thick,
            color,
        );
    }
    for (i, n) in ["12", "3", "6", "9"].into_iter().enumerate() {
        let (dx, dy) = direction(i as f32 / 4.);
        p.font(
            s.support(),
            n,
            x + dx * 50. - 14.,
            y + dy * 50. - 12.,
            28.,
            24.,
            16.,
            600,
            secondary,
            0,
        );
    }
    // The hands taper to distinct tips. An opaque edge separates them when
    // they cross the applied numerals or align with each other.
    let (hour, minute) = t.hands();
    for (turn, length, width, color) in [(hour, 43., 4., s.ink), (minute, 74., 2.4, s.accent)] {
        let (dx, dy) = direction(turn);
        let point = |r: f32, w: f32| (x + r * dx - w * dy, y + r * dy + w * dx);
        for (offset, fill) in [(1.3, s.surface), (0., color)] {
            let half = width + offset;
            p.poly(
                &[
                    point(-12., -half),
                    point(length - 9., -half * 0.70),
                    point(length + offset, 0.),
                    point(length - 9., half * 0.70),
                    point(-12., half),
                ],
                fill,
            );
        }
    }
    p.round(x - 8., y - 8., 16., 16., 8., s.surface);
    p.round(x - 6., y - 6., 12., 12., 6., s.accent);
    p.round(x - 2., y - 2., 4., 4., 2., s.surface);

    p.tracked(
        s.support(),
        DAYS[t.weekday],
        234.,
        28.,
        193.,
        30.,
        17.,
        600,
        2.7,
        secondary,
        -1,
    );
    p.tracked(
        s.support(),
        t.period(),
        435.,
        28.,
        54.,
        30.,
        16.,
        600,
        1.7,
        s.ink,
        1,
    );
    p.tracked(
        s.typeface(),
        &t.digits(),
        234.,
        59.,
        255.,
        91.,
        94.,
        s.weight,
        s.tracking as f32,
        s.ink,
        -1,
    );
    let fraction = (t.hour * 60 + t.minute) as f32 / 1440.;
    let now = 234. + 255. * fraction;
    p.alpha(234., 159., 255., 2., 1., s.ink, 0.22);
    p.rect(234., 159., now - 234., 2., s.accent);
    for i in 0..=24 {
        let u = 234. + 255. * i as f32 / 24.;
        let size = if i % 6 == 0 { 6. } else { 3. };
        p.line(
            u,
            160. - size,
            u,
            160. + size,
            1.5,
            if u < now { s.accent } else { steel },
        );
    }
    p.round(now - 4., 156., 8., 8., 4., s.accent);
    let date = format!("{:02}   {}   {}", t.day, MONTHS[t.month], t.year);
    p.tracked(
        s.support(),
        &date,
        234.,
        174.,
        255.,
        28.,
        17.,
        500,
        1.7,
        secondary,
        -1,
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

    #[test]
    fn calendar_handles_leap_days_and_six_rows() {
        let mut t = Time {
            hour: 12,
            minute: 0,
            weekday: 4, // Thursday 29 February 2024
            day: 29,
            month: 1,
            year: 2024,
            use24: true,
        };
        assert_eq!(month_grid(&t), (3, 29));
        t.year = 2100;
        t.day = 1;
        t.weekday = 1;
        assert_eq!(month_grid(&t), (0, 28));
        t.year = 2000;
        t.weekday = 2;
        assert_eq!(month_grid(&t), (1, 29));
        t.year = 2026;
        t.month = 2;
        t.day = 31;
        t.weekday = 2;
        assert_eq!(month_grid(&t), (6, 31));
    }

    #[test]
    fn sun_and_moon_share_a_twelve_hour_arc() {
        let mut t = Time {
            hour: 6,
            minute: 0,
            weekday: 1,
            day: 1,
            month: 0,
            year: 2024,
            use24: false,
        };
        assert_eq!(sky(&t), (true, 389., 104.));
        t.hour = 12;
        assert_eq!(sky(&t), (true, 420., 68.));
        t.hour = 18;
        assert_eq!(sky(&t), (false, 389., 104.));
        t.hour = 0;
        assert_eq!(sky(&t), (false, 420., 68.));
    }
}
