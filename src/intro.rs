//! Short, time-based opening. At rest the mark exactly matches the Studio sidebar.
use crate::{
    logo::{self, APRICOT, PALE},
    paint::{Paint, mix},
};

pub const DURATION: f32 = 1.60;
pub const REVEAL: f32 = 1.36;
const GRAPHITE: u32 = 0x111215;

fn ease(t: f32, start: f32, end: f32) -> f32 {
    let u = ((t - start) / (end - start)).clamp(0., 1.);
    u * u * (3. - 2. * u)
}

fn pose(w: f32, h: f32, t: f32) -> (f32, f32, f32) {
    let mark = (h * 0.148).min(w * 0.19).min(158.);
    let open = ease(t, 0.18, 0.64);
    let travel = ease(t, 0.98, REVEAL);
    let x = w * 0.5 - mark * (0.5 + 1.42 * open);
    let y = (h - mark) * 0.5;
    // Slightly bowed path. Reach the sidebar before revealing the live page,
    // so the Studio logo never doubles up with the travelling mark.
    (
        19. + (x - 19.) * (1. - travel),
        20. + (y - 20.) * (1. - travel).powi(2),
        40. + (mark - 40.) * (1. - travel),
    )
}

pub fn draw(p: &mut Paint, w: f32, h: f32, t: f32) {
    if t >= DURATION {
        return;
    }
    let (x, y, size) = pose(w, h, t);
    p.alpha(0., 0., w, h, 0., GRAPHITE, 1. - ease(t, REVEAL, DURATION));
    if t >= REVEAL {
        logo::draw_logo(p, x, y, size);
        return;
    }

    let spine = ease(t, 0., 0.33);
    let cross = ease(t, 0.15, 0.47);
    let crown = ease(t, 0.24, 0.59);
    logo::draw_parts(
        p,
        x,
        y,
        size,
        [
            (0., 18. * (1. - spine)),
            (19. * (1. - cross), 0.),
            (27. * (1. - crown), 0.),
        ],
        [
            mix(GRAPHITE, APRICOT, ease(t, 0., 0.18)),
            mix(GRAPHITE, APRICOT, cross),
            mix(GRAPHITE, PALE, crown),
        ],
    );

    // A glint travels down the diagonal cut, entirely within the upper face.
    let trace = ease(t, 0.57, 0.91);
    if trace > 0. && trace < 1. {
        let s = size / 64.;
        let u = (trace * 22. - 8.).max(0.);
        let v = (trace * 22.).min(14.);
        let intensity = (v - u) / 8.;
        p.poly(
            &[
                (x + (11. + u) * s, y + (4. + u) * s),
                (x + (13. + u) * s, y + (4. + u) * s),
                (x + (11. + v) * s, y + (4. + v) * s),
            ],
            mix(PALE, 0xffffff, intensity),
        );
    }

    let title = ease(t, 0.46, 0.68) * (1. - ease(t, 0.89, 1.06));
    if title > 0. {
        p.tracked(
            "Space Grotesk",
            "ForgeUI",
            x + 1.08 * size,
            y + (0.10 + 0.09 * (1. - title)) * size,
            2.76 * size,
            0.8 * size,
            0.82 * size,
            600,
            -0.033 * size,
            mix(GRAPHITE, 0xf8f6f2, title),
            -1,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_settles_in_the_sidebar_at_every_size() {
        for (w, h) in [(956., 626.), (1280., 820.), (1440., 900.), (2560., 1440.)] {
            for frame in 0..=96 {
                let (x, y, size) = pose(w, h, frame as f32 / 60.);
                assert!(x >= 0. && y >= 0. && size > 0. && x + size <= w && y + size <= h);
            }
            for t in [REVEAL, DURATION, DURATION + 3.] {
                assert_eq!(pose(w, h, t), (19., 20., 40.));
            }
        }
    }
}
