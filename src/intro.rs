//! FORGE UI opening animation. Everything is a function of elapsed time so
//! dropped frames, window resizing and replaying all produce the same scene.
use crate::paint::Paint;
use std::f32::consts::TAU;

pub const DURATION: f32 = REEL + 10.;
const EYE: f32 = 104.;
const BACK: u32 = 0x090a0e;

// Original 11-unit capitals. Each lit cell becomes a separate, rotating cube.
// Offsets leave a wider interval before the two copper letters.
const TYPE: [(i32, [u8; 11]); 7] = [
    (
        0,
        [
            0xfe, 0xfe, 0xc0, 0xc0, 0xfc, 0xfc, 0xc0, 0xc0, 0xc0, 0xc0, 0xc0,
        ],
    ),
    (
        9,
        [
            0x7e, 0xff, 0xc3, 0xc3, 0xc3, 0xc3, 0xc3, 0xc3, 0xc3, 0xff, 0x7e,
        ],
    ),
    (
        19,
        [
            0xfc, 0xfe, 0xc6, 0xc6, 0xc6, 0xfc, 0xf8, 0xcc, 0xc6, 0xc6, 0xc3,
        ],
    ),
    (
        29,
        [
            0x7e, 0xff, 0xc3, 0xc0, 0xc0, 0xcf, 0xcf, 0xc3, 0xc3, 0xff, 0x7e,
        ],
    ),
    (
        39,
        [
            0xfe, 0xfe, 0xc0, 0xc0, 0xfc, 0xfc, 0xc0, 0xc0, 0xc0, 0xfe, 0xfe,
        ],
    ),
    (
        51,
        [
            0xc3, 0xc3, 0xc3, 0xc3, 0xc3, 0xc3, 0xc3, 0xc3, 0xc3, 0xff, 0x7e,
        ],
    ),
    (61, [0xc0; 11]),
];

fn ramp(a: f32, b: f32, x: f32) -> f32 {
    let u = ((x - a) / (b - a)).clamp(0., 1.);
    u * u * (3. - 2. * u)
}

fn tint(a: u32, b: u32, mix: f32) -> u32 {
    let m = (mix.clamp(0., 1.) * 256.) as u32;
    let ch = |s: u32| ((((a >> s) & 255) * (256 - m) + ((b >> s) & 255) * m) >> 8) << s;
    ch(16) | ch(8) | ch(0)
}

// The cell index is the seed. This stays deterministic without a global RNG.
fn noise(mut a: u32) -> f32 {
    a ^= a >> 16;
    a = a.wrapping_mul(0x7feb352d);
    a ^= a >> 15;
    a = a.wrapping_mul(0x846ca68b);
    (a ^ (a >> 16)) as f32 / u32::MAX as f32
}

#[derive(Clone, Copy)]
struct V(f32, f32, f32);
impl V {
    fn add(self, b: V) -> Self {
        V(self.0 + b.0, self.1 + b.1, self.2 + b.2)
    }
    fn mul(self, k: f32) -> Self {
        V(self.0 * k, self.1 * k, self.2 * k)
    }
    fn dot(self, b: V) -> f32 {
        self.0 * b.0 + self.1 * b.1 + self.2 * b.2
    }
}

// Camera coordinates: +x right, +y down, +z towards the lens. Each column
// of the rotation matrix is one of the six possible face normals.
struct Rotation([V; 3]);
impl Rotation {
    fn new(x: f32, y: f32, z: f32) -> Self {
        let (sx, cx) = x.sin_cos();
        let (sy, cy) = y.sin_cos();
        let (sz, cz) = z.sin_cos();
        Self([
            V(cz * cy, sz * cy, -sy),
            V(cz * sy * sx - sz * cx, sz * sy * sx + cz * cx, cy * sx),
            V(cz * sy * cx + sz * sx, sz * sy * cx - cz * sx, cy * cx),
        ])
    }
    fn apply(&self, v: V) -> V {
        self.0[0]
            .mul(v.0)
            .add(self.0[1].mul(v.1))
            .add(self.0[2].mul(v.2))
    }
}

struct Cube {
    center: V,
    spin: V,
    radius: f32,
    light: f32,
    formed: f32,
    copper: bool,
    flash: f32,
}
struct Lens {
    x: f32,
    y: f32,
    zoom: f32,
    view: Rotation,
}
impl Lens {
    fn screen(&self, v: V) -> (f32, f32) {
        let k = self.zoom * EYE / (EYE - v.2);
        (self.x + v.0 * k, self.y + v.1 * k)
    }

    fn paint_cube(&self, p: &mut Paint, c: Cube) {
        let pos = c.center;
        let (x, y) = self.screen(pos);
        let radius = 2. * self.zoom * c.radius * EYE / (EYE - pos.2);
        if x < -radius || x > self.x * 2. + radius || y < -radius || y > self.y * 2.4 + radius {
            return;
        }
        let axes = Rotation::new(c.spin.0, c.spin.1, c.spin.2)
            .0
            .map(|v| self.view.apply(v));
        let eye = V(-pos.0, -pos.1, EYE - pos.2);
        let base = tint(0xb84914, 0xffb660, c.light);
        let metal = if c.copper {
            tint(0xed5b16, 0xffbc65, c.light)
        } else {
            tint(0xc39675, 0xfff8e8, c.light)
        };
        let face = tint(base, metal, c.formed);
        // Visible sides of a convex box meet along a shared edge. Projecting
        // all four corners per face maintains vanishing points during spins.
        for i in 0..3 {
            let d = eye.dot(axes[i]);
            if d.abs() < c.radius {
                continue;
            }
            let n = axes[i].mul(d.signum());
            let m = pos.add(n.mul(c.radius));
            let u = axes[(i + 1) % 3].mul(c.radius);
            let v = axes[(i + 2) % 3].mul(c.radius);
            let corners = [
                u.add(v),
                v.add(u.mul(-1.)),
                u.add(v).mul(-1.),
                u.add(v.mul(-1.)),
            ];
            let diffuse = n.dot(V(-0.44, -0.82, 0.34)).max(0.);
            let front = ramp(0.47, 0.98, n.2);
            let side = tint(0x58220e, 0xffbf72, diffuse);
            let specular = ramp(0.85, 1., n.dot(V(-0.29, -0.36, 0.886)));
            let color = tint(side, face, front);
            let color = tint(color, 0xfff2c9, specular * 0.78 + c.flash * 0.7);
            let color = tint(0x1b1010, color, ramp(-65., 4., pos.2));
            p.poly(&corners.map(|o| self.screen(m.add(o))), color);
        }
    }
}

fn assembly(camera: &Lens, t: f32) -> Vec<Cube> {
    let mut cubes = Vec::with_capacity(340);
    let sweep = -40. + 85. * (t - 2.14) / 1.21;
    for (origin, rows) in TYPE {
        for (row, bits) in rows.into_iter().enumerate() {
            for col in 0..8 {
                if bits & (128 >> col) == 0 {
                    continue;
                }
                let id = (row as u32 * 64 + (origin + col) as u32) * 16 + 1;
                let x = (origin + col - 31) as f32;
                let y = row as f32 - 5.;
                let fraction = (x + 31.) / 62.;
                let start = 0.16 + 0.47 * fraction + 0.51 * noise(id);
                let finish = 1.62 + 0.67 * fraction + 0.39 * noise(id + 1);
                let u = ((t - start) / (finish - start)).clamp(0., 1.);
                // Quintic interpolation leaves zero speed and acceleration at
                // contact, while the orbit continues underneath the blend.
                let settled = u * u * u * (10. + u * (-15. + 6. * u));
                let loose = 1. - settled;
                let radius = 15. + 49. * noise(id + 2);
                let angle = TAU * noise(id + 3) + t * (0.48 + 0.52 * noise(id + 4));
                let (sn, cs) = angle.sin_cos();
                let orbit = V(
                    radius * cs,
                    radius * (0.36 * sn - 0.22 * cs) + 12. * (noise(id + 5) - 0.5),
                    radius * sn,
                );
                let center = orbit.mul(loose).add(V(x, y, 0.).mul(settled));
                let spin = V(
                    noise(id + 6) - 0.5,
                    noise(id + 7) - 0.5,
                    noise(id + 8) - 0.5,
                )
                .mul((5. + t * 2.) * loose);
                let flash =
                    (1. - ramp(0., 8., (x + 0.4 * y - sweep).abs())) * (1. - ramp(1.85, LOCK, t));
                cubes.push(Cube {
                    center: camera.view.apply(center),
                    spin,
                    radius: (0.46 + loose * (noise(id + 9) - 0.25) * 0.52)
                        * ramp(-0.05, 0.32, t + noise(id + 10) * 0.23),
                    light: 0.70 - y * 0.044 + (noise(id + 11) - 0.5) * 0.21,
                    formed: ramp(0.54, 1., u),
                    copper: origin >= 51,
                    flash,
                });
            }
        }
    }
    // Painter's order for opaque cubes, including the oblique final grid.
    cubes.sort_unstable_by(|a, b| a.center.2.total_cmp(&b.center.2));
    cubes
}

// After the camera squares up to the grid a moving molten front replaces
// the individual cube faces with seven continuous, bevel-cut silhouettes.
// O and R trace their counters in reverse through a doubled bridge.
const CUTS: [&[(f32, f32)]; 7] = [
    &[
        (0., 0.),
        (7., 0.),
        (7., 2.),
        (2., 2.),
        (2., 4.),
        (6., 4.),
        (6., 6.),
        (2., 6.),
        (2., 11.),
        (0., 11.),
    ],
    &[
        (1., 0.),
        (7., 0.),
        (8., 1.),
        (8., 10.),
        (7., 11.),
        (1., 11.),
        (0., 10.),
        (0., 1.),
        (1., 0.),
        (2., 2.),
        (2., 9.),
        (6., 9.),
        (6., 2.),
        (2., 2.),
        (1., 0.),
    ],
    &[
        (0., 0.),
        (6., 0.),
        (7., 1.),
        (7., 5.6),
        (5.5, 7.),
        (8., 11.),
        (5.6, 11.),
        (3.2, 7.),
        (2., 7.),
        (2., 11.),
        (0., 11.),
        (0., 0.),
        (2., 2.),
        (2., 5.),
        (5., 5.),
        (5., 2.),
        (2., 2.),
        (0., 0.),
    ],
    &[
        (1., 0.),
        (7., 0.),
        (8., 1.),
        (8., 3.),
        (6., 3.),
        (6., 2.),
        (2., 2.),
        (2., 9.),
        (6., 9.),
        (6., 6.5),
        (4., 6.5),
        (4., 4.5),
        (8., 4.5),
        (8., 10.),
        (7., 11.),
        (1., 11.),
        (0., 10.),
        (0., 1.),
    ],
    &[
        (0., 0.),
        (7., 0.),
        (7., 2.),
        (2., 2.),
        (2., 4.),
        (6., 4.),
        (6., 6.),
        (2., 6.),
        (2., 9.),
        (7., 9.),
        (7., 11.),
        (0., 11.),
    ],
    &[
        (0., 0.),
        (2., 0.),
        (2., 9.),
        (6., 9.),
        (6., 0.),
        (8., 0.),
        (8., 10.),
        (7., 11.),
        (1., 11.),
        (0., 10.),
    ],
    &[(0., 0.), (2., 0.), (2., 11.), (0., 11.)],
];
const WIDTHS: [f32; 7] = [7., 8., 8., 8., 7., 8., 2.];
const IVORY: u32 = 0xffefdc;
const COPPER: u32 = 0xff833b;
const LOCK: f32 = 2.70;
const REEL: f32 = 4.45;

fn alloy(i: usize) -> u32 {
    if i < 5 { IVORY } else { COPPER }
}
fn slab(p: &Paint, i: usize, x: f32, y: f32, k: f32, shade: u32) {
    let mut path = [(0., 0.); 22];
    for (pt, &(u, v)) in path.iter_mut().zip(CUTS[i]) {
        *pt = (x + (u - WIDTHS[i] * 0.5) * k, y + (v - 5.5) * k);
    }
    p.poly(&path[..CUTS[i].len()], shade);
}

fn join(p: &Paint, cx: f32, cy: f32, k: f32, t: f32) {
    let beam = -39. + 78. * ((t - 2.63) / 1.46);
    let flare = ramp(LOCK, LOCK + 0.14, t) * (1. - ramp(29., 41., beam.abs()));
    let line = cx + k * beam;
    for n in (1..=35).rev() {
        let r = k * n as f32 * 0.20;
        p.alpha(
            line - r,
            cy - 4.5 * k - r,
            r * 2.,
            9. * k + r * 2.,
            r,
            0xff6921,
            0.016 * flare,
        );
    }
    for (i, (origin, rows)) in TYPE.iter().enumerate() {
        let left = *origin as f32 - 31.5;
        let center = cx + (left + WIDTHS[i] * 0.5) * k;
        // Seal the contours behind the bright front. The mask never passes
        // through a counter twice, so the interiors remain completely clear.
        let sealed = beam - left;
        if sealed > 0. {
            p.clip(cx + left * k - 2., cy - 7. * k, sealed * k + 2., 14. * k);
            slab(p, i, center, cy, k, alloy(i));
            p.unclip();
        }
        if sealed > WIDTHS[i] + 8. {
            continue;
        }
        for (row, &mask) in rows.iter().enumerate() {
            for col in 0..8 {
                if mask & (128 >> col) == 0 {
                    continue;
                }
                let id = (row as u32 * 64 + *origin as u32 + col) * 16 + 1;
                let x = left + col as f32 + 0.5;
                let y = row as f32 - 5.;
                let dx = x - beam;
                let px = cx + k * x;
                let py = cy + k * y;
                let light = 0.70 - y * 0.044 + (noise(id + 11) - 0.5) * 0.21;
                let raw = if i >= 5 {
                    tint(0xed5b16, 0xffbc65, light)
                } else {
                    tint(0xc39675, 0xfff8e8, light)
                };
                let heat = 1. - ramp(0., 4., (dx + y * 0.06).abs());
                if dx >= -0.5 {
                    let size = k * (0.92 + 0.09 * heat);
                    let ink = tint(raw, 0xfffae2, heat);
                    p.rect(px - size * 0.5, py - size * 0.5, size, size, ink);
                }
                // Each shared seam incandesces and then disappears as the metal cools.
                if dx.abs() < 4. {
                    let color = tint(if dx < 0. { alloy(i) } else { 0x281211 }, 0xff6a23, heat);
                    let length = 0.5 * k;
                    let stroke = k * (0.046 + 0.138 * heat);
                    if col < 7 && mask & (64 >> col) != 0 {
                        p.line(
                            px + length,
                            py - length,
                            px + length,
                            py + length,
                            stroke,
                            color,
                        );
                    }
                    if row < 10 && rows[row + 1] & (128 >> col) != 0 {
                        p.line(
                            px - length,
                            py + length,
                            px + length,
                            py + length,
                            stroke,
                            color,
                        );
                    }
                }
                // Ballistic trails originate at the weld, rather than in empty space.
                let age = -dx;
                if (0.0..7.).contains(&age) && noise(id + 3) > 0.40 {
                    let vel = (noise(id + 9) - 0.5) * 2.2;
                    let sx = px + age * k * vel;
                    let sy = py + k * age * (0.17 * age - 1.4 - noise(id + 10) * 1.3);
                    let radius = k * (0.12 + noise(id + 4) * 0.10) * (1. - age / 7.);
                    p.alpha(
                        sx - radius,
                        sy - radius,
                        radius * 2.,
                        radius * 2.,
                        radius,
                        0xffb15b,
                        (1. - age / 7.) * 0.94,
                    );
                }
            }
        }
    }
}

// Optical advances are specified in the 1280-wide artboard. Giving every
// glyph its own track allows a narrow 'I' and a wide 'O' to trade faces
// independently without distorting a glyph's proportions.
struct Face {
    family: &'static str,
    weight: u16,
    em: f32,
    baseline: f32,
    advance: [f32; 7],
    spacing: f32,
    gap: f32,
}
const FACES: [Face; 7] = [
    Face {
        family: "Bahnschrift",
        weight: 700,
        em: 184.,
        baseline: -5.,
        advance: [110., 126., 124., 126., 115., 125., 52.],
        spacing: 10.,
        gap: 48.,
    },
    Face {
        family: "Georgia",
        weight: 400,
        em: 170.,
        baseline: 0.,
        advance: [102., 126., 119., 123., 112., 129., 66.],
        spacing: 7.,
        gap: 48.,
    },
    Face {
        family: "Consolas",
        weight: 700,
        em: 198.,
        baseline: -1.,
        advance: [109.; 7],
        spacing: 5.,
        gap: 60.,
    },
    Face {
        family: "Impact",
        weight: 400,
        em: 200.,
        baseline: 0.,
        advance: [80., 109., 107., 110., 83., 110., 58.],
        spacing: 17.,
        gap: 60.,
    },
    Face {
        family: "Segoe UI",
        weight: 300,
        em: 184.,
        baseline: -9.,
        advance: [85., 140., 103., 123., 92., 120., 41.],
        spacing: 17.,
        gap: 51.,
    },
    Face {
        family: "Cambria",
        weight: 700,
        em: 180.,
        baseline: -5.,
        advance: [99., 125., 119., 116., 104., 122., 63.],
        spacing: 11.,
        gap: 57.,
    },
    Face {
        family: "Segoe UI",
        weight: 700,
        em: 186.,
        baseline: -10.,
        advance: [96., 141., 121., 132., 99., 135., 59.],
        spacing: 7.,
        gap: 45.,
    },
];
const LETTERS: [&str; 7] = ["F", "O", "R", "G", "E", "U", "I"];
fn positions(index: usize) -> [f32; 7] {
    if index == 0 {
        return std::array::from_fn(|i| (TYPE[i].0 as f32 - 31.5 + WIDTHS[i] * 0.5) * 14.47);
    }
    let face = &FACES[index - 1];
    let mut x = -0.5 * (face.advance.iter().sum::<f32>() + 6. * face.spacing + face.gap);
    std::array::from_fn(|i| {
        if i == 5 {
            x += face.gap;
        }
        let mid = x + 0.5 * face.advance[i];
        x += face.advance[i] + face.spacing;
        mid
    })
}
fn letter(p: &mut Paint, index: usize, i: usize, x: f32, y: f32, k: f32, shade: u32) {
    if index == 0 {
        slab(p, i, x, y, 14.47 * k, shade);
        return;
    }
    let face = &FACES[index - 1];
    p.font(
        face.family,
        LETTERS[i],
        x - k * 120.,
        y + (face.baseline - 155.) * k,
        k * 240.,
        310. * k,
        face.em * k,
        face.weight,
        shade,
        0,
    );
}
fn typeset(p: &mut Paint, cx: f32, cy: f32, unit: f32, time: f32, h: f32) {
    let cue = (time - REEL) * FACES.len() as f32 / 10.;
    let index = (cue as usize).min(FACES.len() - 1);
    let seconds = (cue - index as f32) * 10. / FACES.len() as f32;
    let flip = if index % 2 == 0 { 1. } else { -1. };
    let from = positions(index);
    let to = positions(index + 1);
    let u = unit;
    p.clip(0., cy - 101. * u, cx * 2., 202. * u);
    for i in 0..7 {
        let delay = 0.046 * if flip > 0. { i as f32 } else { (6 - i) as f32 };
        let a = ramp(delay, delay + 0.5, seconds);
        let x = cx + u * (from[i] + (to[i] - from[i]) * a);
        let y = cy - flip * u * 205. * a;
        if a < 1. {
            letter(p, index, i, x, y, u, tint(alloy(i), BACK, a * 0.85))
        }
        if a > 0. {
            letter(
                p,
                index + 1,
                i,
                x,
                y + flip * u * 205.,
                u,
                tint(BACK, alloy(i), 0.2 + 0.8 * a),
            )
        }
    }
    p.unclip();
    // Restrained type specimen legend, aligned with the skip hint.
    let legend = ramp(0.1, 0.65, seconds) * (1. - ramp(1.17, 1.43, seconds));
    let name = FACES[index].family.to_uppercase();
    let code = format!("0{}   /   {}", index + 1, name);
    p.text(
        &code,
        32.,
        h - 56.,
        260.,
        30.,
        11.,
        600,
        tint(BACK, 0xb4a69f, legend),
        -1,
    );
}

pub fn draw(p: &mut Paint, w: f32, h: f32, elapsed: f32) {
    let t = elapsed.clamp(0., DURATION);
    let unit = (w / 1280.).min(h / 720.);
    let still = ramp(0.30, LOCK, t);
    let flat = ramp(1.85, LOCK, t);
    let camera = Lens {
        x: w * 0.5,
        y: h * 0.5 - unit * 29. * still,
        zoom: unit * (14.15 + 1.6 * (1. - still) + 0.25 * ramp(1.8, LOCK, t)),
        view: Rotation::new(
            (-0.155 + 0.21 * (1. - still)) * (1. - flat),
            (-0.083 + 0.34 * (1. - still)) * (1. - flat),
            0.08 * (1. - still),
        ),
    };
    p.rect(0., 0., w, h, BACK);
    // A slow pulse of reflected light behind the word as the cubes converge.
    let heat = 0.54 + 0.46 * (1. - ramp(0., 1.2, (t - 2.08).abs()));
    for i in (1..=30).rev() {
        let k = i as f32 / 30.;
        let r = unit * 680. * k;
        let ink = tint(BACK, 0x4c2111, heat * (1. - k) * (1. - k));
        p.round(camera.x - r, camera.y - r, r * 2., r * 2., r, ink);
    }
    for i in 0..112 {
        let id = i * 4;
        let x = noise(id + 1) * w;
        let y = (noise(id + 2) - t * (noise(id + 3) + 0.35) * 0.024).rem_euclid(1.) * h;
        let size = unit * (0.85 + noise(id + 4) * 1.65);
        let intensity = (t * 2.9 + id as f32).sin() * 0.17 + 0.38;
        p.round(
            x,
            y,
            size,
            size,
            size * 0.5,
            tint(BACK, 0xf69c59, intensity),
        );
    }
    if t < LOCK {
        for cube in assembly(&camera, t) {
            camera.paint_cube(p, cube)
        }
    } else if t < REEL {
        join(p, camera.x, camera.y, camera.zoom * EYE / (EYE - 0.46), t)
    } else {
        typeset(p, camera.x, camera.y, unit, t, h)
    }

    // One soft impulse as the weld completes. Limit the bloom to the wordmark.
    let pulse = ramp(3.80, 4.01, t) * (1. - ramp(4.01, 4.38, t));
    if pulse > 0. {
        for n in 1..=20 {
            let r = unit * n as f32 * 5.;
            let hw = unit * 432. + r;
            let hh = unit * 45. + r;
            p.alpha(
                camera.x - hw,
                camera.y - hh,
                hw * 2.,
                hh * 2.,
                hh,
                0xff9645,
                pulse * 0.007,
            );
        }
    }
    let appear = ramp(2.28, 3.05, t);
    if appear > 0. {
        let mid = w * 0.5;
        let y = camera.y + (139. + 10. * (1. - appear)) * unit;
        let ink = tint(0x201311, 0xd9c6b7, appear);
        p.text(
            "D E S K T O P     S T U D I O",
            0.,
            y - unit * 18.,
            w,
            36. * unit,
            16. * unit,
            600,
            ink,
            0,
        );
        for s in [-1., 1.] {
            p.line(
                mid + s * 138. * unit,
                y,
                mid + s * (138. + 54. * appear) * unit,
                y,
                unit,
                tint(BACK, 0xec7941, appear),
            );
        }
    }
    p.text(
        "ESC   /   SKIP",
        w - 174.,
        h - 56.,
        144.,
        30.,
        11.,
        600,
        0x99938e,
        1,
    );
}
