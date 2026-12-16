//! The same folded mark appears in Studio and in the Windows icon.
use crate::paint::Paint;

// Clockwise facets of an italic F in a 64-unit design grid. The icon generator
// reads these coordinates as well, keeping both sizes on the same silhouette.
const FACETS: [(u32, [u8; 6]); 7] = [
    (0xff6331, [11, 54, 20, 12, 25, 38]),
    (0xe54227, [11, 54, 25, 38, 23, 47]),
    (0xff8946, [20, 12, 29, 23, 25, 38]),
    (0xffbc69, [20, 12, 56, 12, 29, 23]),
    (0xff8339, [29, 23, 56, 12, 46, 23]),
    (0xff9940, [27, 28, 46, 28, 36, 38]),
    (0xff5427, [27, 28, 36, 38, 25, 38]),
];

pub fn draw_logo(p: &mut Paint, x: f32, y: f32, size: f32) {
    let s = size / 64.;
    p.round(x, y, size, size, 14. * s, 0x23242b);
    let point = |u: u8, v: u8| (x + u as f32 * s, y + v as f32 * s);
    // Underpaint the seams between adjacent anti-aliased triangular faces.
    for shape in [
        [(11, 54), (20, 12), (29, 23), (23, 47)],
        [(20, 12), (56, 12), (46, 23), (29, 23)],
        [(27, 28), (46, 28), (36, 38), (25, 38)],
    ] {
        p.poly(&shape.map(|(u, v)| point(u, v)), 0xfd7134);
    }
    for (color, [a, b, c, d, e, f]) in FACETS {
        p.poly(&[point(a, b), point(c, d), point(e, f)], color);
    }
}
