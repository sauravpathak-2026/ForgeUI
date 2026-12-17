//! Studio, startup and Windows use one 64-unit silhouette. The 45° gap
//! separates the pale upper bevel from the apricot spine, even at 16 px.
//! The Windows icon generator reads these constants directly.
use crate::paint::Paint;

pub const APRICOT: u32 = 0xff9868;
pub const PALE: u32 = 0xffd3a7;

const SPINE: [(u8, u8); 4] = [(6, 5), (21, 20), (21, 46), (6, 61)];
const CROSS: [(u8, u8); 4] = [(19, 24), (48, 24), (34, 38), (19, 38)];
const CROWN: [(u8, u8); 4] = [(11, 4), (62, 4), (48, 18), (25, 18)];

pub fn draw_logo(p: &Paint, x: f32, y: f32, size: f32) {
    draw_parts(p, x, y, size, [(0., 0.); 3], [APRICOT, APRICOT, PALE]);
}

pub(super) fn draw_parts(
    p: &Paint,
    x: f32,
    y: f32,
    size: f32,
    offsets: [(f32, f32); 3],
    colours: [u32; 3],
) {
    let s = size / 64.;
    for (i, shape) in [SPINE, CROSS, CROWN].into_iter().enumerate() {
        let (dx, dy) = offsets[i];
        p.poly(
            &shape.map(|(u, v)| (x + (u as f32 + dx) * s, y + (v as f32 + dy) * s)),
            colours[i],
        );
    }
}
