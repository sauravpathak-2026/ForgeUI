//! Shared, DPI-aware game readout for Studio and the always-on-top overlay.
use crate::{
    model::Theme,
    paint::{Paint, mix},
    telemetry::{label, latest},
    widget::{progress, surface},
};

pub fn size(style: usize) -> (f32, f32) {
    match style {
        0 => (113., 39.),
        1 => (342., 44.),
        _ => (265., 186.),
    }
}
pub fn values() -> [String; 5] {
    let s = latest();
    [
        label(s.fps, ""),
        label(s.hardware.gpu, "%"),
        label(s.hardware.temp, "°C"),
        label(s.hardware.cpu, "%"),
        label(s.ram, "%"),
    ]
}

pub fn draw(p: &mut Paint, t: &Theme) {
    let st = t.style(3);
    let (w, h) = size(t.hud.style);
    let font = st.typeface();
    let ink = st.ink;
    let muted = mix(st.surface, ink, 0.80);
    let signal = mix(st.accent, ink, 0.27);
    let top = h.min(44.);
    surface(p, st, w, h);
    match st.look {
        0 => p.round(8., top * 0.25, 2., top * 0.5, 1., st.accent),
        1 => {
            p.alpha(4., top * 0.5 - 5.5, 11., 11., 5.5, st.accent, 0.25);
            p.round(6.5, top * 0.5 - 3., 6., 6., 3., st.accent);
        }
        _ => {
            for j in 0..3 {
                p.rect(7., top * 0.5 - 8. + 6. * j as f32, 4., 4., st.accent);
            }
        }
    }

    let vals = values();
    let display =
        |p: &mut Paint, value: &str, x: f32, y: f32, w: f32, h: f32, size: f32, align: i32| {
            let spacing = (size / 45.).min(1.) * st.tracking as f32;
            // Add an offset keyline when wallpaper or game art shows through.
            if st.opacity < 85 {
                p.tracked(
                    font,
                    value,
                    x + 0.5,
                    y + 1.,
                    w,
                    h,
                    size,
                    st.weight,
                    spacing,
                    st.surface,
                    align,
                );
            }
            p.tracked(
                font, value, x, y, w, h, size, st.weight, spacing, ink, align,
            );
        };
    let fps = if latest().failed { "N/A" } else { &vals[0] };
    match t.hud.style {
        0 => {
            display(p, fps, 14., 0., 58., h, 21., 0);
            p.text("FPS", 74., 0., 35., h, 12., 700, signal, -1);
        }
        1 => {
            for (j, (x, key, v)) in [
                (16., "FPS", fps),
                (118., "GPU", vals[1].as_str()),
                (226., "TEMP", vals[2].as_str()),
            ]
            .into_iter()
            .enumerate()
            {
                if j > 0 {
                    p.alpha(x - 8., 11., 1., 22., 0., ink, 0.23);
                }
                p.text(
                    key,
                    x,
                    0.,
                    40.,
                    h,
                    12.,
                    700,
                    if j == 0 { signal } else { muted },
                    0,
                );
                display(p, v, x + 39., 0., if j == 2 { 67. } else { 53. }, h, 17., 0);
            }
        }
        _ => {
            p.tracked(
                "Segoe UI",
                "PERFORMANCE",
                22.,
                0.,
                166.,
                44.,
                12.,
                700,
                1.6,
                ink,
                -1,
            );
            p.alpha(15., 43., w - 30., 1., 0., ink, 0.18);
            display(p, fps, 16., 48., 80., 52., 32., 0);
            p.text("FPS", 100., 53., 42., 45., 14., 700, signal, -1);
            display(p, &vals[2], 142., 49., 102., 52., 23., 1);
            let reading = latest();
            for (i, (name, amount, index)) in [
                ("GPU", reading.hardware.gpu, 1),
                ("CPU", reading.hardware.cpu, 3),
                ("RAM", reading.ram, 4),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 100. + i as f32 * 25.;
                p.text(name, 20., y, 45., 22., 12., 600, muted, -1);
                if let Some(v) = amount {
                    let mut meter = st;
                    meter.accent = mix(st.accent, ink, i as f32 * 0.21);
                    progress(p, meter, 68., y + 11., 117., v / 100.);
                } else {
                    p.alpha(68., y + 10., 117., 2., 1., ink, 0.10);
                }
                display(p, &vals[index], 188., y, 57., 22., 15., 1);
            }
        }
    }
}
