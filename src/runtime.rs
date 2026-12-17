//! Standalone widget process. The hidden host provides a single stable IPC
//! target, even when Studio replaces every widget in a layout.
#[path = "tray.rs"]
mod tray;

use crate::{model::Theme, paint, session::Session, widget};
use std::{
    mem::{size_of, zeroed},
    path::Path,
    process::Command,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime},
        UI::{
            Controls::WM_MOUSELEAVE, HiDpi::GetDpiForSystem, Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

const HOST: *const u16 = w!("ForgeRuntime05");
const TILE: *const u16 = w!("ForgeWidget05");
const RELOAD: u32 = WM_APP + 7;
const REDISPATCH: u32 = WM_APP + 8;
const FOCUS: usize = 1;
const GAMING: usize = 3;

fn win_error(action: &str) -> String {
    format!("{action}: {}", std::io::Error::last_os_error())
}

// Forward synchronous IPC to the outer event loop. This avoids holding any
// pointer to application state across a reentrant Windows callback.
unsafe extern "system" fn procedure(h: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_SETTINGCHANGE if a != SPI_SETWORKAREA as usize => DefWindowProcW(h, m, a, b),
            WM_CLOSE | RELOAD | WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => {
                PostMessageW(h, REDISPATCH, m as usize, 0);
                0
            }
            // Explorer also sends notifications synchronously. Hand them off
            // to the outer loop before showing a menu or changing the runtime.
            tray::CALLBACK if a == 1 && matches!(b as u32, WM_LBUTTONUP | WM_RBUTTONUP) => {
                PostMessageW(h, REDISPATCH, m as usize, b);
                0
            }
            _ if tray::explorer_restarted(m) => {
                PostMessageW(h, REDISPATCH, m as usize, 0);
                0
            }
            WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
            _ => DefWindowProcW(h, m, a, b),
        }
    }
}

struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
impl Window {
    fn new(class: *const u16, style: u32) -> Result<Self, String> {
        let h = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | style,
                class,
                w!("Forge UI"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        if h.is_null() {
            Err(win_error("Create widget window"))
        } else {
            Ok(Self(h))
        }
    }
}

#[derive(Clone, Copy)]
struct Bounds {
    left: i32,
    top: i32,
    dx: i32,
    dy: i32,
}
impl Bounds {
    fn origin(self, x: f32, y: f32) -> POINT {
        POINT {
            x: self.left + (self.dx as f32 * x.clamp(0., 1.)).round() as i32,
            y: self.top + (self.dy as f32 * y.clamp(0., 1.)).round() as i32,
        }
    }
    fn position(self, pt: POINT) -> (f32, f32) {
        (
            ((pt.x - self.left) as f32 / self.dx.max(1) as f32).clamp(0., 1.),
            ((pt.y - self.top) as f32 / self.dy.max(1) as f32).clamp(0., 1.),
        )
    }
}

struct Tile {
    window: Window,
    scale: f32,
    size: SIZE,
    bounds: Bounds,
    hover: bool,
}
impl Tile {
    fn create(i: usize, area: RECT, theme: &Theme) -> Result<Self, String> {
        let cfg = &theme.widgets[i];
        let scale = (unsafe { GetDpiForSystem() }.max(96) as f32 / 96.) * cfg.scale.clamp(0.7, 1.6);
        let (w, h) = widget::size(i, theme);
        let scale = scale
            .min((area.right - area.left) as f32 / w)
            .min((area.bottom - area.top) as f32 / h);
        let size = SIZE {
            cx: (w * scale).ceil() as i32,
            cy: (h * scale).ceil() as i32,
        };
        let bounds = Bounds {
            left: area.left,
            top: area.top,
            dx: (area.right - area.left - size.cx).max(0),
            dy: (area.bottom - area.top - size.cy).max(0),
        };
        let style = if i == GAMING && theme.hud.pass_through {
            WS_EX_TRANSPARENT
        } else {
            0
        };
        let window = Window::new(TILE, WS_EX_LAYERED | style)?;
        let pos = bounds.origin(cfg.x, cfg.y);
        if unsafe {
            SetWindowPos(
                window.0,
                z_order(cfg.pin),
                pos.x,
                pos.y,
                size.cx,
                size.cy,
                SWP_NOACTIVATE,
            )
        } == 0
        {
            return Err(win_error("Position widget"));
        }
        Ok(Self {
            window,
            scale,
            size,
            bounds,
            hover: false,
        })
    }

    fn paint(&self, i: usize, theme: &Theme, session: &Session) -> Result<(), String> {
        let (w, h) = (self.size.cx, self.size.cy);
        let pixels = paint::layer(w as u32, h as u32, self.scale, |p| {
            widget::draw(p, theme, i, session, self.hover)
        })
        .map_err(|e| format!("Render widget {i}: {e}"))?;
        if pixels.len() != w as usize * h as usize * 4 {
            return Err("Unexpected widget bitmap size".into());
        }
        // A negative DIB height keeps the premultiplied BGRA rows top-down.
        unsafe {
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..zeroed()
            };
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err(win_error("Create widget surface"));
            }
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bmp.is_null() {
                let err = win_error("Create widget bitmap");
                DeleteDC(dc);
                return Err(err);
            }
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast(), pixels.len());
            let old = SelectObject(dc, bmp);
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let ok = UpdateLayeredWindow(
                self.window.0,
                null_mut(),
                null(),
                &self.size,
                dc,
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            );
            let result = if ok == 0 {
                Err(win_error("Present widget"))
            } else {
                Ok(())
            };
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            result
        }
    }
}
fn z_order(pin: bool) -> HWND {
    if pin { HWND_TOPMOST } else { HWND_NOTOPMOST }
}

struct Drag {
    start: POINT,
    offset: POINT,
    moved: bool,
}
fn layout(theme: &Theme, s: &Session) -> Result<Vec<Option<Tile>>, String> {
    let mut area: RECT = unsafe { zeroed() };
    if unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0) } == 0
    {
        return Err(win_error("Read desktop work area"));
    }
    let mut tiles = Vec::new();
    for (i, cfg) in theme.widgets.iter().enumerate() {
        tiles.push(if cfg.enabled {
            let tile = Tile::create(i, area, theme)?;
            tile.paint(i, theme, s)?;
            Some(tile)
        } else {
            None
        });
    }
    for tile in tiles.iter().flatten() {
        unsafe {
            ShowWindow(tile.window.0, SW_SHOWNOACTIVATE);
        }
    }
    Ok(tiles)
}

fn minute() -> ((u16, u16, u16), u16) {
    unsafe {
        let mut t = zeroed();
        GetLocalTime(&mut t);
        ((t.wYear, t.wMonth, t.wDay), t.wHour * 60 + t.wMinute)
    }
}

fn open_studio(owner: HWND) {
    let result = std::env::current_exe().and_then(|exe| Command::new(exe).arg("--skip").spawn());
    if let Err(e) = result {
        crate::system::message(owner, &format!("Could not open ForgeUI. {e}"));
    }
}

pub fn run(dir: &Path) -> Result<(), String> {
    unsafe {
        let old = FindWindowW(HOST, null());
        if !old.is_null() {
            PostMessageW(old, RELOAD, 0, 0);
            return Ok(());
        }
        for class in [HOST, TILE] {
            let wc = WNDCLASSW {
                hInstance: GetModuleHandleW(null()),
                lpfnWndProc: Some(procedure),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: class,
                ..zeroed()
            };
            if RegisterClassW(&wc) == 0 {
                return Err(win_error("Register Forge widget class"));
            }
        }
    }
    let host = Window::new(HOST, 0)?;
    // Earlier 0.5 hosts left this field empty. Studio checks it only on publish
    // so an old runtime won't silently render a new layout with fallback fonts.
    unsafe {
        SetWindowLongPtrW(host.0, GWLP_USERDATA, 507);
    }
    let mut theme = Theme::load_live(dir)?;
    let mut session = Session::load(dir)?;
    theme.design.screen = crate::system::screen();
    let mut tiles = layout(&theme, &session)?;
    if tiles.iter().all(Option::is_none) {
        return Ok(());
    }
    let tray = tray::Tray::new(host.0);
    let mut drag: Option<Drag> = None;
    let mut last_minute = minute();
    let mut last_memory = std::time::Instant::now();
    let mut last_remaining = session.remaining();
    let mut monitor = crate::telemetry::Monitor::default();
    monitor.update(tiles[GAMING].is_some(), true);
    if unsafe { SetTimer(host.0, 1, 500, None) } == 0 {
        return Err(win_error("Start widget timer"));
    }
    while tiles.iter().any(Option::is_some) {
        let mut msg: MSG = unsafe { zeroed() };
        match unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } {
            0 => break,
            -1 => return Err(win_error("Read widget event")),
            _ => {}
        }
        let h = msg.hwnd;
        let event = if msg.message == REDISPATCH {
            msg.wParam as u32
        } else {
            msg.message
        };
        if h == host.0 {
            match event {
                WM_CLOSE => break,
                tray::CALLBACK => {
                    match tray.click(msg.lParam as u32) {
                        Some(tray::Action::Open) => open_studio(h),
                        Some(tray::Action::Stop) => break,
                        None => {}
                    }
                    continue;
                }
                _ if tray::explorer_restarted(event) => {
                    tray.add();
                    continue;
                }
                RELOAD | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                    if event == RELOAD {
                        theme = Theme::load_live(dir)?;
                    }
                    drag = None;
                    theme.design.screen = crate::system::screen();
                    tiles = layout(&theme, &session)?;
                    continue;
                }
                WM_TIMER => {
                    let last_count = session.tasks.len();
                    let finished = session.tick();
                    let rolled = last_count != session.tasks.len();
                    if finished || rolled {
                        session.save(dir)?;
                        if finished {
                            unsafe {
                                windows_sys::Win32::System::Diagnostics::Debug::MessageBeep(MB_OK);
                            }
                        }
                    }
                    let left = session.remaining();
                    let time = minute();
                    let ram_due = last_memory.elapsed().as_secs() >= 4;
                    if ram_due {
                        last_memory = std::time::Instant::now();
                    }
                    let hud_due = monitor.update(tiles[GAMING].is_some(), true);
                    for (i, tile) in tiles.iter().enumerate() {
                        let refresh = match i {
                            0 => time != last_minute,
                            FOCUS => left != last_remaining || finished,
                            GAMING => hud_due,
                            4 => ram_due || time != last_minute,
                            2 => rolled || time.0 != last_minute.0,
                            _ => false,
                        };
                        if refresh && let Some(t) = tile {
                            t.paint(i, &theme, &session)?;
                        }
                    }
                    last_minute = time;
                    last_remaining = left;
                    continue;
                }
                _ => {}
            }
        }
        if let Some(i) = tiles
            .iter()
            .position(|t| t.as_ref().is_some_and(|t| t.window.0 == h))
        {
            let tile = tiles[i].as_mut().unwrap();
            match event {
                WM_RBUTTONUP => {
                    open_studio(h);
                    continue;
                }
                WM_MOUSEMOVE => {
                    if !tile.hover {
                        tile.hover = true;
                        unsafe {
                            TrackMouseEvent(&mut TRACKMOUSEEVENT {
                                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                                dwFlags: TME_LEAVE,
                                hwndTrack: h,
                                dwHoverTime: 0,
                            });
                        }
                        tile.paint(i, &theme, &session)?;
                    }
                    if let Some(d) = drag.as_mut()
                        && unsafe { GetCapture() } == h
                    {
                        let pt = msg.pt;
                        d.moved |= (pt.x - d.start.x).abs().max((pt.y - d.start.y).abs()) >= 4;
                        if d.moved {
                            let cfg = &mut theme.widgets[i];
                            (cfg.x, cfg.y) = tile.bounds.position(POINT {
                                x: pt.x - d.offset.x,
                                y: pt.y - d.offset.y,
                            });
                            let pos = tile.bounds.origin(cfg.x, cfg.y);
                            unsafe {
                                SetWindowPos(
                                    h,
                                    null_mut(),
                                    pos.x,
                                    pos.y,
                                    0,
                                    0,
                                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                                );
                            }
                        }
                    }
                    continue;
                }
                WM_MOUSELEAVE => {
                    tile.hover = false;
                    tile.paint(i, &theme, &session)?;
                    continue;
                }
                WM_LBUTTONDOWN => {
                    let offset = POINT {
                        x: msg.lParam as i16 as i32,
                        y: (msg.lParam >> 16) as i16 as i32,
                    };
                    drag = Some(Drag {
                        start: msg.pt,
                        offset,
                        moved: false,
                    });
                    unsafe {
                        SetCapture(h);
                    }
                    continue;
                }
                WM_LBUTTONUP => {
                    if unsafe { GetCapture() } != h {
                        continue;
                    }
                    unsafe {
                        ReleaseCapture();
                    }
                    let Some(d) = drag.take() else { continue };
                    if d.moved {
                        tile.paint(i, &theme, &session)?;
                        theme.save_live(dir)?;
                        continue;
                    }
                    let (x, y) = (
                        d.offset.x as f32 / tile.scale,
                        d.offset.y as f32 / tile.scale,
                    );
                    let width = widget::size(i, &theme).0;
                    if (y - 18.).abs() <= 13. && (x - width + 19.).abs() <= 13. {
                        theme.widgets[i].enabled = false;
                        theme.save_live(dir)?;
                        tiles[i] = None;
                    } else if (y - 18.).abs() <= 13. && (x - width + 47.).abs() <= 13. {
                        let pin = !theme.widgets[i].pin;
                        theme.widgets[i].pin = pin;
                        unsafe {
                            SetWindowPos(
                                h,
                                z_order(pin),
                                0,
                                0,
                                0,
                                0,
                                SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
                            );
                        }
                        theme.save_live(dir)?;
                        tile.paint(i, &theme, &session)?;
                    } else {
                        widget::click(i, x, y, &mut session);
                        session.save(dir)?;
                        tile.paint(i, &theme, &session)?;
                    }
                    continue;
                }
                WM_CLOSE => {
                    tiles[i] = None;
                    continue;
                }
                _ => {}
            }
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

// Windows smoke test. Never shows a window, writes a startup key or sets a wallpaper.
#[cfg(test)]
#[test]
fn hidden_native_surfaces() {
    use windows::Win32::System::Com::*;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        let class = WNDCLASSW {
            hInstance: GetModuleHandleW(null()),
            lpfnWndProc: Some(procedure),
            lpszClassName: TILE,
            ..zeroed()
        };
        assert_ne!(RegisterClassW(&class), 0);
        {
            let mut theme = Theme::default();
            let session = Session::default();
            let bounds = RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            };
            for i in 0..theme.widgets.len() {
                let mut tile = Tile::create(i, bounds, &theme).unwrap();
                for look in 0..3 {
                    theme.choose_look(i, look);
                    theme.design.layers[i].tracking = Some([8, 0, -3][look]);
                    tile.paint(i, &theme, &session).unwrap();
                }
                tile.hover = true;
                tile.paint(i, &theme, &session).unwrap();
                assert_eq!(IsWindowVisible(tile.window.0), 0);
            }
            // Exercise both compact HUDs at their original sizes with the
            // hover toolbar and render a full checklist at fractional scale.
            for style in [0, 2] {
                theme.hud.style = style;
                let mut hud = Tile::create(GAMING, bounds, &theme).unwrap();
                for look in 0..3 {
                    theme.choose_look(GAMING, look);
                    for hover in [false, true] {
                        hud.hover = hover;
                        hud.paint(GAMING, &theme, &session).unwrap();
                    }
                }
            }
            let mut study = session.clone();
            for i in 0..6 {
                study.add("Review differential equations");
                if i % 2 == 0 {
                    study.check(i);
                }
            }
            study.adjust(155);
            for i in [FOCUS, 2] {
                theme.widgets[i].scale = 0.75;
                let mut tile = Tile::create(i, bounds, &theme).unwrap();
                tile.hover = true;
                for look in 0..3 {
                    theme.choose_look(i, look);
                    tile.paint(i, &theme, &study).unwrap();
                }
            }
            let win = Window::new(TILE, 0).unwrap();
            let mut p =
                paint::Paint::window(windows::Win32::Foundation::HWND(win.0), 1280, 820, false)
                    .unwrap();
            p.begin(1.);
            crate::intro::draw(&mut p, 1280., 820., 0.8);
            p.end().unwrap();
            p.resize(1080, 700).unwrap();
            let mut ui = crate::studio::StudioWindow::open(
                std::env::temp_dir().join("forge-ui-empty-test"),
                true,
            )
            .unwrap();
            for page in 0..=8 {
                ui.page = page;
                p.begin(0.84);
                ui.draw(&mut p, 1280., 820., false);
                p.end().unwrap();
            }
            crate::studio::test_surfaces(&mut ui, &mut p);
        }
        UnregisterClassW(TILE, GetModuleHandleW(null()));
        CoUninitialize();
    }
}
