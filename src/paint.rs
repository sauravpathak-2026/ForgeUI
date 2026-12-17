//! Direct2D rendering and device-dependent resource caches, owned by the UI thread.
#[path = "fonts.rs"]
pub mod fonts;
use std::{collections::HashMap, mem::ManuallyDrop, path::Path};
use windows::{
    Win32::{
        Foundation::HWND,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Imaging::*,
        },
        System::Com::*,
    },
    core::{HSTRING, Interface, Result, w},
};
use windows_numerics::{Matrix3x2, Vector2};

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0., 1.);
    [0, 8, 16]
        .into_iter()
        .map(|s| {
            ((((a >> s) & 255) as f32 * (1. - t) + ((b >> s) & 255) as f32 * t).round() as u32) << s
        })
        .sum()
}
fn rgba(c: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((c >> 16) & 255) as f32 / 255.,
        g: ((c >> 8) & 255) as f32 / 255.,
        b: (c & 255) as f32 / 255.,
        a,
    }
}
fn bounds(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
fn rr(x: f32, y: f32, w: f32, h: f32, r: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: bounds(x, y, w, h),
        radiusX: r,
        radiusY: r,
    }
}
fn v(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn matrix(s: f32, x: f32, y: f32) -> Matrix3x2 {
    Matrix3x2 {
        M11: s,
        M12: 0.,
        M21: 0.,
        M22: s,
        M31: x,
        M32: y,
    }
}
fn props() -> D2D1_RENDER_TARGET_PROPERTIES {
    D2D1_RENDER_TARGET_PROPERTIES {
        dpiX: 96.,
        dpiY: 96.,
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_IGNORE,
        },
        ..Default::default()
    }
}
type FormatKey = (String, u16, u16, i32);
pub struct Paint {
    f: ID2D1Factory,
    rt: ID2D1RenderTarget,
    dw: IDWriteFactory,
    brush: ID2D1SolidColorBrush,
    formats: HashMap<FormatKey, IDWriteTextFormat>,
    images: HashMap<String, ID2D1Bitmap>,
    pub scale: f32,
}
impl Paint {
    pub fn window(hwnd: HWND, w: u32, h: u32, software: bool) -> Result<Self> {
        unsafe {
            let f: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let mut pr = props();
            if software {
                pr.r#type = D2D1_RENDER_TARGET_TYPE_SOFTWARE;
            }
            let rt = f.CreateHwndRenderTarget(
                &pr,
                &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd,
                    pixelSize: D2D_SIZE_U {
                        width: w,
                        height: h,
                    },
                    ..Default::default()
                },
            )?;
            Self::new(f, rt.cast()?)
        }
    }
    fn new(f: ID2D1Factory, rt: ID2D1RenderTarget) -> Result<Self> {
        unsafe {
            let brush = rt.CreateSolidColorBrush(&rgba(0, 1.), None)?;
            let dw = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Self {
                f,
                rt,
                dw,
                brush,
                formats: HashMap::new(),
                images: HashMap::new(),
                scale: 1.,
            })
        }
    }
    pub fn resize(&self, w: u32, h: u32) -> Result<()> {
        unsafe {
            self.rt
                .cast::<ID2D1HwndRenderTarget>()?
                .Resize(&D2D_SIZE_U {
                    width: w,
                    height: h,
                })
        }
    }
    pub fn begin(&mut self, s: f32) {
        unsafe {
            self.rt.BeginDraw();
            self.rt.Clear(Some(&rgba(0x101115, 1.)));
            self.scale = s;
            self.transform(s, 0., 0.);
        }
    }
    pub fn transform(&self, s: f32, x: f32, y: f32) {
        unsafe { self.rt.SetTransform(&matrix(s, x, y)) }
    }
    pub fn end(&self) -> Result<()> {
        unsafe { self.rt.EndDraw(None, None) }
    }
    fn color(&self, c: u32, a: f32) -> &ID2D1SolidColorBrush {
        unsafe {
            self.brush.SetColor(&rgba(c, a));
        }
        &self.brush
    }
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.alpha(x, y, w, h, 0., c, 1.)
    }
    pub fn round(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32) {
        self.alpha(x, y, w, h, r, c, 1.)
    }
    pub fn alpha(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32, a: f32) {
        unsafe {
            if r == 0. {
                self.rt.FillRectangle(&bounds(x, y, w, h), self.color(c, a))
            } else {
                self.rt
                    .FillRoundedRectangle(&rr(x, y, w, h, r), self.color(c, a))
            }
        }
    }
    pub fn outline(&self, x: f32, y: f32, w: f32, h: f32, r: f32, t: f32, c: u32) {
        unsafe {
            self.rt
                .DrawRoundedRectangle(&rr(x, y, w, h, r), self.color(c, 1.), t, None)
        }
    }
    // One continuous wash and edge instead of stacking dozens of translucent fills.
    // Paint directly to the rounded geometry so corners stay transparent at any DPI.
    pub fn tint_panel(&self, w: f32, h: f32, r: f32, tint: u32, opacity: f32, edge: f32, ink: u32) {
        unsafe {
            if opacity > 0. {
                let stops = [
                    D2D1_GRADIENT_STOP {
                        position: 0.,
                        color: rgba(tint, opacity),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 0.68,
                        color: rgba(tint, 0.),
                    },
                ];
                if let Ok(collection) = self.rt.CreateGradientStopCollection(
                    &stops,
                    D2D1_GAMMA_2_2,
                    D2D1_EXTEND_MODE_CLAMP,
                ) && let Ok(brush) = self.rt.CreateLinearGradientBrush(
                    &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: v(0., 0.),
                        endPoint: v(w, h),
                    },
                    None,
                    &collection,
                ) {
                    self.rt.FillRoundedRectangle(&rr(0., 0., w, h, r), &brush);
                }
            }
            if edge > 0. {
                self.rt.DrawRoundedRectangle(
                    &rr(0.6, 0.6, w - 1.2, h - 1.2, (r - 0.6).max(0.)),
                    self.color(ink, edge),
                    1.2,
                    None,
                );
            }
        }
    }
    // A single path keeps round gauges smooth without a draw call for each degree.
    pub fn arc(&self, x: f32, y: f32, r: f32, turn: f32, thickness: f32, c: u32) {
        if turn <= 0. {
            return;
        }
        if turn >= 1. {
            self.outline(x - r, y - r, r * 2., r * 2., r, thickness, c);
            return;
        }
        unsafe {
            let Ok(g) = self.f.CreatePathGeometry() else {
                return;
            };
            let Ok(s) = g.Open() else { return };
            let (sin, cos) = (std::f32::consts::TAU * turn).sin_cos();
            s.BeginFigure(v(x, y - r), D2D1_FIGURE_BEGIN_HOLLOW);
            s.AddArc(&D2D1_ARC_SEGMENT {
                point: v(x + r * sin, y - r * cos),
                size: D2D_SIZE_F {
                    width: r,
                    height: r,
                },
                rotationAngle: 0.,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if turn > 0.5 {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            s.EndFigure(D2D1_FIGURE_END_OPEN);
            if s.Close().is_ok() {
                self.rt.DrawGeometry(&g, self.color(c, 1.), thickness, None);
            }
        }
    }
    pub fn line(&self, x: f32, y: f32, u: f32, vv: f32, t: f32, c: u32) {
        unsafe {
            self.rt
                .DrawLine(v(x, y), v(u, vv), self.color(c, 1.), t, None)
        }
    }
    pub fn poly(&self, points: &[(f32, f32)], color: u32) {
        unsafe {
            if points.len() < 3 {
                return;
            }
            let Ok(g) = self.f.CreatePathGeometry() else {
                return;
            };
            let Ok(s) = g.Open() else { return };
            s.BeginFigure(v(points[0].0, points[0].1), D2D1_FIGURE_BEGIN_FILLED);
            for &(x, y) in &points[1..] {
                s.AddLine(v(x, y))
            }
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            if s.Close().is_ok() {
                self.rt.FillGeometry(&g, self.color(color, 1.), None);
            }
        }
    }
    pub fn text(
        &mut self,
        s: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        sz: f32,
        weight: u16,
        c: u32,
        align: i32,
    ) {
        self.font("Segoe UI", s, x, y, w, h, sz, weight, c, align)
    }
    pub fn font(
        &mut self,
        name: &str,
        s: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        sz: f32,
        weight: u16,
        c: u32,
        align: i32,
    ) {
        let Some(f) = self.format(name, sz, weight, align) else {
            return;
        };
        unsafe {
            self.rt.DrawText(
                &s.encode_utf16().collect::<Vec<_>>(),
                &f,
                &bounds(x, y, w, h),
                self.color(c, 1.),
                D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
    fn format(
        &mut self,
        name: &str,
        sz: f32,
        weight: u16,
        align: i32,
    ) -> Option<IDWriteTextFormat> {
        unsafe {
            let key = (name.to_owned(), (sz * 4.).round() as u16, weight, align);
            if !self.formats.contains_key(&key) {
                let private = fonts::collection(&self.dw, name);
                let family = private
                    .as_ref()
                    .map_or_else(|| HSTRING::from(name), |f| f.name.clone());
                let Ok(f) = self.dw.CreateTextFormat(
                    &family,
                    private.as_ref().map(|f| &f.collection),
                    DWRITE_FONT_WEIGHT(weight as i32),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    sz,
                    w!("en-us"),
                ) else {
                    return None;
                };
                let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _ = f.SetTextAlignment(match align {
                    -1 => DWRITE_TEXT_ALIGNMENT_LEADING,
                    0 => DWRITE_TEXT_ALIGNMENT_CENTER,
                    _ => DWRITE_TEXT_ALIGNMENT_TRAILING,
                });
                if self.formats.len() > 150 {
                    self.formats.clear()
                }
                self.formats.insert(key.clone(), f);
            }
            self.formats.get(&key).cloned()
        }
    }
    // Shape the whole run so DirectWrite retains ligatures, kerning and fallback.
    // Centre on the visible glyph bounds to keep very different faces aligned.
    pub fn tracked(
        &mut self,
        name: &str,
        s: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        weight: u16,
        spacing: f32,
        c: u32,
        align: i32,
    ) {
        if s.trim().is_empty() || w <= 0. || h <= 0. {
            return;
        }
        let Some(format) = self.format(name, size, weight, -1) else {
            return;
        };
        let text: Vec<u16> = s.encode_utf16().collect();
        let range = DWRITE_TEXT_RANGE {
            startPosition: 0,
            length: text.len() as u32,
        };
        unsafe {
            let Ok(layout) = self.dw.CreateTextLayout(&text, &format, 2048., 512.) else {
                return;
            };
            let mut factor = 1.;
            let mut offset = (x, y);
            for _ in 0..3 {
                if let Ok(spaced) = layout.cast::<IDWriteTextLayout1>() {
                    let value = spacing * factor * 0.5;
                    let _ = spaced.SetCharacterSpacing(value, value, 0., range);
                }
                let Ok(over) = layout.GetOverhangMetrics() else {
                    return;
                };
                let width = 2048. + over.left + over.right;
                let height = 512. + over.top + over.bottom;
                if width <= 0. || height <= 0. {
                    return;
                }
                let gap = match align {
                    -1 => 0.,
                    0 => (w - width) * 0.5,
                    _ => w - width,
                };
                offset = (x + gap + over.left, y + (h - height) * 0.5 + over.top);
                let fit = (w / width).min(h / height);
                if fit >= 0.999 {
                    break;
                }
                factor *= fit * 0.995;
                let _ = layout.SetFontSize((size * factor).max(1.), range);
            }
            self.clip(x - 0.8, y - 0.8, w + 1.6, h + 1.6);
            self.rt.DrawTextLayout(
                v(offset.0, offset.1),
                &layout,
                self.color(c, 1.),
                D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
            );
            self.unclip();
        }
    }
    pub fn put(&mut self, id: &str, img: &image::RgbaImage) -> Result<()> {
        let mut pixels = img.clone().into_raw();
        for p in pixels.chunks_exact_mut(4) {
            p.swap(0, 2);
            p[3] = 255
        }
        let (width, height) = img.dimensions();
        let bmp = unsafe {
            self.rt.CreateBitmap(
                D2D_SIZE_U { width, height },
                Some(pixels.as_ptr().cast()),
                width * 4,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: props().pixelFormat,
                    dpiX: 96.,
                    dpiY: 96.,
                },
            )?
        };
        if self.images.len() >= 14 {
            self.images.clear();
        }
        self.images.insert(id.to_owned(), bmp);
        Ok(())
    }
    pub fn has(&self, id: &str) -> bool {
        self.images.contains_key(id)
    }
    pub fn photo(
        &self,
        id: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        mode: usize,
        opacity: f32,
    ) {
        self.positioned_photo(id, x, y, w, h, r, mode, opacity, 0.5)
    }
    pub fn positioned_photo(
        &self,
        id: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        mode: usize,
        opacity: f32,
        anchor: f32,
    ) {
        let Some(b) = self.images.get(id) else { return };
        unsafe {
            let sz = b.GetPixelSize();
            let (iw, ih) = (sz.width as f32, sz.height as f32);
            let Ok(g) = self.f.CreateRoundedRectangleGeometry(&rr(x, y, w, h, r)) else {
                return;
            };
            let Ok(layer) = self.rt.CreateLayer(None) else {
                return;
            };
            let mut opts = D2D1_LAYER_PARAMETERS {
                contentBounds: bounds(x, y, w, h),
                geometricMask: ManuallyDrop::new(g.cast().ok()),
                maskTransform: matrix(1., 0., 0.),
                opacity: 1.,
                ..Default::default()
            };
            self.rt.PushLayer(&opts, &layer);
            let (mut dw, mut dh) = (w, h);
            if mode != 2 {
                let s = if mode == 1 {
                    (w / iw).min(h / ih)
                } else {
                    (w / iw).max(h / ih)
                };
                dw = iw * s;
                dh = ih * s;
            }
            self.rt.DrawBitmap(
                b,
                Some(&bounds(
                    x + (w - dw) * anchor,
                    y + (h - dh) * anchor,
                    dw,
                    dh,
                )),
                opacity,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
            self.rt.PopLayer();
            ManuallyDrop::drop(&mut opts.geometricMask);
        }
    }
}
// Exercise the same drawing commands against an offscreen WIC target.
pub fn snapshot(path: &Path, w: u32, h: u32, draw: impl FnOnce(&mut Paint)) -> Result<()> {
    unsafe {
        let f: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bm = wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let mut pr = props();
        pr.pixelFormat.alphaMode = D2D1_ALPHA_MODE_PREMULTIPLIED;
        let target = f.CreateWicBitmapRenderTarget(&bm, &pr)?;
        let mut p = Paint::new(f, target)?;
        p.begin(1.);
        draw(&mut p);
        p.end()?;
        drop(p);
        let mut data = vec![0; (w * h * 4) as usize];
        bm.CopyPixels(std::ptr::null(), w * 4, &mut data)?;
        for c in data.chunks_exact_mut(4) {
            c.swap(0, 2)
        }
        image::save_buffer(path, &data, w, h, image::ColorType::Rgba8).expect("write preview");
        Ok(())
    }
}

/// Render a transparent surface for UpdateLayeredWindow. WIC returns premultiplied BGRA.
pub fn layer(w: u32, h: u32, scale: f32, draw: impl FnOnce(&mut Paint)) -> Result<Vec<u8>> {
    unsafe {
        let f: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bm = wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let mut pr = props();
        pr.pixelFormat.alphaMode = D2D1_ALPHA_MODE_PREMULTIPLIED;
        let mut p = Paint::new(f.clone(), f.CreateWicBitmapRenderTarget(&bm, &pr)?)?;
        p.begin(scale);
        p.rt.Clear(None);
        draw(&mut p);
        p.end()?;
        drop(p);
        let mut data = vec![0; (w * h * 4) as usize];
        bm.CopyPixels(std::ptr::null(), w * 4, &mut data)?;
        Ok(data)
    }
}
impl Paint {
    pub fn clip(&self, x: f32, y: f32, w: f32, h: f32) {
        unsafe {
            self.rt
                .PushAxisAlignedClip(&bounds(x, y, w, h), D2D1_ANTIALIAS_MODE_ALIASED)
        }
    }
    pub fn unclip(&self) {
        unsafe { self.rt.PopAxisAlignedClip() }
    }
}
