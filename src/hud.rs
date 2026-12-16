//! Shared, DPI-aware game readout for Studio and the always-on-top overlay.
use crate::{
    design::Style,
    model::Theme,
    paint::{Paint, mix},
    telemetry::{Sample, label, latest},
    widget::{progress, ring, surface},
};

pub fn size(style: usize) -> (f32, f32) {
    match style {
        0 => (113., 39.),
        1 => (342., 44.),
        _ => (265., 186.),
    }
}

#[derive(Clone, Copy)]
enum Metric {
    Fps,
    Gpu,
    Temp,
    Cpu,
    Ram,
}
use Metric::*;

impl Metric {
    fn reading(self, s: Sample) -> Option<f32> {
        match self {
            Fps => s.fps,
            Gpu => s.hardware.gpu,
            Temp => s.hardware.temp,
            Cpu => s.hardware.cpu,
            Ram => s.ram,
        }
        .filter(|v| v.is_finite())
    }

    fn value(self, s: Sample) -> String {
        let unit = match self {
            Fps if s.failed => return "N/A".into(),
            Fps => "",
            Temp => "°C",
            _ => "%",
        };
        label(self.reading(s), unit)
    }

    // Each mark fits a 16 px box. Keep these independent of installed icon fonts.
    fn caption(self, p: &mut Paint, st: Style, x: f32, y: f32) {
        let c = mix(st.accent, st.ink, 0.18);
        let name = match self {
            Fps => {
                for i in 0..3 {
                    let dx = x + 4.5 * i as f32;
                    p.line(dx, y + 6., dx + 5., y - 6., 2.6, c);
                }
                "FPS"
            }
            Gpu => {
                p.outline(x, y - 5., 15., 10., 2., 1.5, c);
                p.outline(x + 2.5, y - 2.5, 5., 5., 2.5, 1.3, c);
                p.rect(x + 10., y - 2., 2., 4., c);
                p.rect(x + 2., y + 6., 8., 1.5, c);
                "GPU"
            }
            Temp => {
                p.outline(x + 4., y - 7., 5., 12., 2.5, 1.5, c);
                p.round(x + 2.5, y, 8., 8., 4., c);
                p.rect(x + 5.5, y - 3., 2., 5., c);
                for dy in [-5., -2.] {
                    p.rect(x + 11., y + dy, 3., 1.3, c);
                }
                "TEMP"
            }
            Cpu => {
                p.outline(x + 2., y - 5.5, 11., 11., 2., 1.5, c);
                p.rect(x + 5., y - 2.5, 5., 5., c);
                for o in [-2.5, 2.5] {
                    for sign in [-1., 1.] {
                        p.rect(x + 6.75 + o, y - 1. + sign * 7., 1.5, 2., c);
                        p.rect(x + 6.5 + sign * 7., y - 0.75 + o, 2., 1.5, c);
                    }
                }
                "CPU"
            }
            Ram => {
                p.outline(x, y - 5., 15., 9., 1., 1.5, c);
                for i in 0..3 {
                    let dx = x + 2.5 + 4. * i as f32;
                    p.rect(dx, y - 2.5, 2., 4., c);
                    p.rect(dx, y + 5., 2., 1.5, c);
                }
                "RAM"
            }
        };
        let title = mix(st.surface, st.ink, 0.84);
        if st.opacity < 85 {
            p.text(name, x + 21.5, y - 9., 36., 20., 11., 700, st.surface, -1);
        }
        p.text(name, x + 21., y - 10., 36., 20., 11., 700, title, -1);
    }
}

pub fn values() -> [String; 5] {
    let sample = latest();
    [Fps, Gpu, Temp, Cpu, Ram].map(|m| m.value(sample))
}

pub fn draw(p: &mut Paint, t: &Theme) {
    draw_widget(p, t, false);
}

pub(crate) fn draw_widget(p: &mut Paint, t: &Theme, hover: bool) {
    let st = t.style(3);
    let (w, h) = size(t.hud.style);
    surface(p, st, w, h);
    let sample = latest();
    let display =
        |p: &mut Paint, metric: Metric, x: f32, y: f32, width: f32, sz: f32, align: i32| {
            let text = metric.value(sample);
            let spacing = (sz / 45.).min(1.) * st.tracking as f32;
            let mut run = |dx, dy, color| {
                p.tracked(
                    st.typeface(),
                    &text,
                    x + dx,
                    y + dy - sz * 0.5,
                    width,
                    sz,
                    sz,
                    st.weight,
                    spacing,
                    color,
                    align,
                );
            };
            // A fine keyline keeps readings legible over changing game art.
            if st.opacity < 85 {
                run(0.5, 1., st.surface);
            }
            run(0., 0., st.ink);
        };

    if t.hud.style < 2 {
        let cy = h * 0.5;
        let single = t.hud.style == 0;
        // The live hover menu uses the rightmost 62 px. Keep the FPS value
        // visible and collapse the labels while those controls are present.
        if hover {
            if single {
                display(p, Fps, 6., cy, 39., 18., 0);
            } else {
                for (i, metric) in [Fps, Gpu, Temp].into_iter().enumerate() {
                    let x = 12. + i as f32 * 88.;
                    metric.caption(p, st, x, 11.);
                    display(p, metric, x + 2., 30., 68., 15., -1);
                }
            }
            return;
        }
        let cells = [(Fps, 0., 105.), (Gpu, 105., 113.), (Temp, 218., 124.)];
        for (metric, left, width) in cells.into_iter().take(if single { 1 } else { 3 }) {
            let right = if single { w } else { left + width };
            if left > 0. {
                p.alpha(left, 10., 1., h - 20., 0., st.ink, 0.22);
            }
            metric.caption(p, st, left + 12., cy);
            let x = left
                + match metric {
                    Fps => 59.,
                    Temp => 70.,
                    _ => 62.,
                };
            let sz = if single { 22. } else { 19. };
            display(p, metric, x, cy, right - x - 12., sz, 1);
        }
        return;
    }

    // Paired readouts above the three utilisation meters. The upper-right
    // corner stays empty so the runtime's pin and close buttons fit on hover.
    if st.look == 1 {
        p.alpha(9., 9., w - 18., 72., st.radius.min(24.), st.ink, 0.07);
    } else {
        p.alpha(18., 81., w - 36., 1., 0., st.ink, 0.18);
    }
    p.alpha(132., 20., 1., 50., 0., st.ink, 0.18);
    Fps.caption(p, st, 20., 24.);
    Temp.caption(p, st, 148., 24.);
    display(p, Fps, 20., 54., 102., 40., -1);
    display(p, Temp, 150., 54., 96., 33., -1);

    for (i, metric) in [Gpu, Cpu, Ram].into_iter().enumerate() {
        let mut meter = st;
        meter.accent = mix(st.accent, st.ink, i as f32 * 0.22);
        let fraction = metric.reading(sample).map(|v| v / 100.);
        if st.look == 1 {
            let x = w / 2. + (i as f32 - 1.) * 81.;
            metric.caption(p, st, x - 22., 165.);
            if let Some(f) = fraction {
                ring(p, meter, x, 121., 28., 3.5, f);
            }
            display(p, metric, x - 23., 121., 46., 16., 0);
        } else {
            let y = 101. + i as f32 * 29.;
            metric.caption(p, st, 19., y);
            if let Some(f) = fraction {
                progress(p, meter, 76., y, 110., f);
            } else {
                // No reading must look different from a measured zero.
                for n in 0..14 {
                    p.alpha(76. + 8. * n as f32, y - 1., 5., 2., 1., st.ink, 0.25);
                }
            }
            display(p, metric, 192., y, 54., 16., 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguish_capture_failure_from_no_sample_and_real_zero() {
        let mut s = Sample::default();
        assert_eq!(Fps.value(s), "—");
        s.fps = Some(144.);
        assert_eq!(Fps.value(s), "144");
        s.failed = true;
        assert_eq!(Fps.value(s), "N/A");
        s.hardware.gpu = Some(0.);
        s.hardware.cpu = Some(f32::NAN);
        s.hardware.temp = Some(68.);
        assert_eq!(Gpu.value(s), "0%");
        assert!(Cpu.reading(s).is_none());
        assert_eq!(Cpu.value(s), "—");
        assert_eq!(Temp.value(s), "68°C");
        assert_eq!(Ram.value(s), "—");
    }
}
