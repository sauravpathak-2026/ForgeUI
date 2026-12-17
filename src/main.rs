#![windows_subsystem = "windows"]
//! ForgeUI. Studio and runtime are independent processes in one binary.
mod clock;
mod design;
mod desktop;
mod dialog;
mod frames;
mod hud;
mod intro;
mod logo;
mod metrics;
mod model;
mod paint;
mod palette;
mod rotation;
mod runtime;
mod session;
mod studio;
mod system;
mod telemetry;
mod widget;
use paint::Paint;
use std::{
    mem::zeroed,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    time::Instant,
};
use studio::{Action, StudioWindow};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};
const CLASS: *const u16 = w!("ForgeStudio05");
const FRAME: u32 = WM_APP + 20;
const CONTROLS: u32 = WM_APP + 21;
const ENTER: u32 = WM_APP + 22;
fn layout(w: i32, h: i32) -> (f32, f32, f32) {
    let s = (w as f32 / 1260.).min(h as f32 / 812.);
    (s, w as f32 / s, h as f32 / s)
}
fn pointer(b: isize) -> (i32, i32) {
    (b as i16 as i32, (b >> 16) as i16 as i32)
}
unsafe extern "system" fn procedure(hwnd: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            WM_GETMINMAXINFO => {
                let p = &mut *(b as *mut MINMAXINFO);
                p.ptMinTrackSize = POINT { x: 956, y: 626 };
                0
            }
            WM_NCCALCSIZE if a != 0 => {
                if IsZoomed(hwnd) != 0 {
                    let mut info = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..zeroed()
                    };
                    if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info)
                        != 0
                    {
                        (*(b as *mut NCCALCSIZE_PARAMS)).rgrc[0] = info.rcWork;
                    }
                }
                0
            }
            WM_NCHITTEST => {
                let mut r = zeroed();
                GetWindowRect(hwnd, &mut r);
                let (mx, my) = pointer(b);
                let (x, y) = (mx - r.left, my - r.top);
                let (w, h) = (r.right - r.left, r.bottom - r.top);
                let (s, _, _) = layout(w, h);
                if IsZoomed(hwnd) == 0 {
                    let edge = match (x < 6, x > w - 7, y < 6, y > h - 7) {
                        (true, _, true, _) => HTTOPLEFT,
                        (_, true, true, _) => HTTOPRIGHT,
                        (true, _, _, true) => HTBOTTOMLEFT,
                        (_, true, _, true) => HTBOTTOMRIGHT,
                        (true, _, _, _) => HTLEFT,
                        (_, true, _, _) => HTRIGHT,
                        (_, _, true, _) => HTTOP,
                        (_, _, _, true) => HTBOTTOM,
                        _ => HTCLIENT,
                    };
                    if edge != HTCLIENT {
                        return edge as isize;
                    }
                }
                if (y as f32) < 49. * s && x as f32 > 170. * s && ((w - x) as f32) > 139. * s {
                    HTCAPTION as isize
                } else {
                    HTCLIENT as isize
                }
            }
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                let mut ps = zeroed();
                BeginPaint(hwnd, &mut ps);
                EndPaint(hwnd, &ps);
                PostMessageW(hwnd, FRAME, 0, 0);
                0
            }
            WM_SIZE => {
                PostMessageW(hwnd, FRAME, 0, 0);
                0
            }
            WM_ACTIVATE if (a & 65535) != 0 => {
                PostMessageW(hwnd, ENTER, 0, 0);
                0
            }
            WM_SETCURSOR if b & 0xffff == HTCLIENT as isize => {
                SetCursor(LoadCursorW(
                    null_mut(),
                    if GetWindowLongPtrW(hwnd, GWLP_USERDATA) != 0 {
                        IDC_HAND
                    } else {
                        IDC_ARROW
                    },
                ));
                1
            }
            _ => DefWindowProcW(hwnd, m, a, b),
        }
    }
}
fn snapshot(dir: &Path) -> Result<(), String> {
    let mut ui = StudioWindow::open(dir.to_owned(), true)?;
    if std::env::var_os("FORGE_INTRO_FRAMES").is_some() {
        for n in 0..(intro::DURATION * 30.).ceil() as usize {
            let t = n as f32 / 30.;
            paint::snapshot(&dir.join(format!("frame-{n:03}.png")), 1280, 820, |p| {
                if t >= intro::REVEAL {
                    ui.draw(p, 1280., 820., false);
                }
                intro::draw(p, 1280., 820., t)
            })
            .map_err(|e| e.to_string())?;
        }
    }
    for i in [2, 4, 6, 8, 10, 12, 15] {
        paint::snapshot(&dir.join(format!("intro-{i}.png")), 1280, 820, |p| {
            if i as f32 / 10. >= intro::REVEAL {
                ui.draw(p, 1280., 820., false);
            }
            intro::draw(p, 1280., 820., i as f32 / 10.)
        })
        .map_err(|e| e.to_string())?;
    }
    paint::snapshot(&dir.join("clock-studies.png"), 1710, 722, |p| {
        p.rect(0., 0., 1710., 722., 0x101115);
        for (j, wall) in [6, 7].into_iter().enumerate() {
            ui.data.select(wall);
            ui.data.resolve_design(dir, (1920., 1080.));
            let key = ui.data.preview(p, dir, wall, true).unwrap();
            for k in 0..3 {
                ui.data.theme.choose_look(0, k);
                let x = 16. + 565. * k as f32;
                let y = 16. + 353. * j as f32;
                p.photo(&key, x, y, 548., 336., 20., 0, 1.);
                p.transform(1., x + 14., y + 53.);
                clock::draw(p, ui.data.theme.style(0), true, false);
                p.transform(1., 0., 0.);
            }
        }
    })
    .map_err(|e| e.to_string())?;
    ui.data.theme = model::Theme::default();
    ui.page = 7;
    for (i, wall) in [7, 4, 6].into_iter().enumerate() {
        ui.data.select(wall);
        ui.data.theme.choose_look(0, i);
        ui.data.resolve_design(dir, (1920., 1080.));
        paint::snapshot(&dir.join(format!("designer-{i}.png")), 1280, 820, |p| {
            ui.draw(p, 1280., 820., false)
        })
        .map_err(|e| e.to_string())?;
    }
    ui.data.theme = model::Theme::preset(1);
    ui.data.theme.hud.style = 2;
    let mut study = session::Session::default();
    study.goal = "Differential equations".into();
    for task in [
        "Organise lecture notes",
        "Review matrices",
        "Practice problems",
        "Send project outline",
        "Prepare for tomorrow",
    ] {
        study.add(task);
    }
    study.check(0);
    study.check(1);
    let mut monitor = telemetry::Monitor::default();
    // Take two readings for counters based on a delta. Do not start FPS capture.
    for _ in 0..30 {
        monitor.update(true, false);
        if telemetry::latest().sequence >= 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    // Compare the actual widget renderer on three backgrounds without publishing a layout.
    for (look, wall) in [0, 4, 7].into_iter().enumerate() {
        ui.data.select(wall);
        ui.data.resolve_design(dir, (1920., 1080.));
        paint::snapshot(&dir.join(format!("widgets-{look}.png")), 1280, 720, |p| {
            let key = ui.data.preview(p, dir, wall, true).unwrap();
            p.photo(&key, 0., 0., 1280., 720., 0., 0, 1.);
            monitor.update(true, false);
            let theme = &mut ui.data.theme;
            let positions = [
                (52., 64.),
                (52., 384.),
                (869., 298.),
                (958., 64.),
                (498., 517.),
            ];
            for (i, (x, y)) in positions.into_iter().enumerate() {
                theme.choose_look(i, look);
                let (w, h) = widget::size(i, theme);
                theme.design.screen = (1280., 720.);
                theme.widgets[i].x = x / (1280. - w);
                theme.widgets[i].y = y / (720. - h);
                p.transform(1., x, y);
                widget::draw(p, theme, i, &study, false);
            }
            p.transform(1., 0., 0.);
        })
        .map_err(|e| e.to_string())?;
    }
    ui.data.theme = model::Theme::default();

    for i in [0, 3, 2, 4, 1, 8, 6, 5] {
        ui.page = i;
        if i == 1 {
            ui.data.theme = model::Theme::preset(1);
            ui.selected = 1;
            ui.session = study.clone();
            ui.data.resolve_design(dir, (1920., 1080.));
            ui.page = 7;
            for j in [1, 2, 3, 4] {
                ui.selected = j;
                paint::snapshot(&dir.join(format!("layer-{j}.png")), 1280, 820, |p| {
                    ui.draw(p, 1280., 820., false)
                })
                .map_err(|e| e.to_string())?;
            }
            ui.selected = 1;
            ui.page = 1;
        }
        if i == 6 {
            ui.data.theme = model::Theme::default();
            ui.data.theme.rotation = vec![0, 1, 3];
        }
        if i == 5 {
            ui.data.theme = model::Theme::preset(3);
            ui.selected = 3;
            for _ in 0..23 {
                if monitor.update(true, false) {
                    ui.history.push_back(telemetry::latest());
                }
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
        }
        ui.data.resolve_design(dir, (1920., 1080.));
        paint::snapshot(&dir.join(format!("screen-{i}.png")), 1280, 820, |p| {
            ui.draw(p, 1280., 820., false)
        })
        .map_err(|e| e.to_string())?;
        if i == 1 {
            ui.workspace.gallery_open = true;
            paint::snapshot(&dir.join("gallery.png"), 1280, 820, |p| {
                ui.draw(p, 1280., 820., false)
            })
            .map_err(|e| e.to_string())?;
            ui.workspace.gallery_open = false;
        }
        if i == 0 {
            ui.act(null_mut(), Action::Types)?;
            paint::snapshot(&dir.join("typefaces.png"), 1280, 820, |p| {
                ui.draw(p, 1280., 820., false)
            })
            .map_err(|e| e.to_string())?;
            ui.close_overlay();
            ui.act(null_mut(), Action::Review)?;
            paint::snapshot(&dir.join("apply.png"), 1280, 820, |p| {
                ui.draw(p, 1280., 820., false)
            })
            .map_err(|e| e.to_string())?;
            ui.close_overlay();
            paint::snapshot(&dir.join("portrait.png"), 1260, 1010, |p| {
                ui.draw(p, 1260., 1010., false)
            })
            .map_err(|e| e.to_string())?;
        }
        if i == 5 {
            for style in [0, 2] {
                ui.data.theme.hud.style = style;
                paint::snapshot(&dir.join(format!("hud-{style}.png")), 1280, 820, |p| {
                    ui.draw(p, 1280., 820., false)
                })
                .map_err(|e| e.to_string())?;
            }
            ui.page = 6;
            ui.gallery = 1;
            ui.data.theme.rotation = vec![4, 5, 6, 7];
            paint::snapshot(&dir.join("collection.png"), 1280, 820, |p| {
                ui.draw(p, 1280., 820., false)
            })
            .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
fn open(dir: PathBuf, skip: bool) -> Result<(), String> {
    unsafe {
        let prev = FindWindowW(CLASS, null());
        if !prev.is_null() {
            if IsIconic(prev) != 0 {
                ShowWindow(prev, SW_RESTORE);
            }
            SetForegroundWindow(prev);
            return Ok(());
        }
        let first_open = !dir.join("studio.json").is_file();
        model::Studio::migrate(&dir)?;
        let mut ui = StudioWindow::open(dir, false)?;
        if first_open {
            ui.page = 0;
            ui.data.save(&ui.dir)?;
        }
        let mut monitor = telemetry::Monitor::default();
        let mut check_slides = Instant::now();
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hIcon: LoadIconW(instance, 1usize as *const _),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: CLASS,
            ..zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            return Err("Could not register the Studio window.".into());
        }
        let mut work: RECT = zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0);
        let (sw, sh) = (work.right - work.left, work.bottom - work.top);
        let factor = (sw as f32 / 1370.)
            .min(sh as f32 / 890.)
            .min(GetDpiForSystem() as f32 / 96. * 1.07);
        let (mut w, mut h) = ((1280. * factor) as i32, (820. * factor) as i32);
        let hwnd = CreateWindowExW(
            WS_EX_ACCEPTFILES,
            CLASS,
            w!("ForgeUI 0.5.7   •   Desktop studio"),
            WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU,
            work.left + (sw - w) / 2,
            work.top + (sh - h) / 2,
            w,
            h,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let dark = 1i32;
        DwmSetWindowAttribute(hwnd, 20, (&dark as *const i32).cast(), 4);
        let rounded = 2i32;
        DwmSetWindowAttribute(hwnd, 33, (&rounded as *const i32).cast(), 4);
        let new_target = |w: i32, h: i32| {
            Paint::window(
                windows::Win32::Foundation::HWND(hwnd),
                w as u32,
                h as u32,
                false,
            )
            .or_else(|_| {
                Paint::window(
                    windows::Win32::Foundation::HWND(hwnd),
                    w as u32,
                    h as u32,
                    true,
                )
            })
            .map_err(|e| e.to_string())
        };
        let mut p = new_target(w, h)?;
        let mut splash = (!skip && ui.data.intro && system::motion_enabled()).then(Instant::now);
        SetTimer(hwnd, 1, if splash.is_some() { 16 } else { 500 }, None);
        let mut drag: Option<(usize, f32, f32)> = None;
        let mut press = Action::None;
        let mut pan_start = (0., 0., 0.);
        let mut last = Instant::now();

        ShowWindow(hwnd, SW_SHOWNORMAL);
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let (scale, ww, _) = layout(w, h);
            let (px, py) = pointer(msg.lParam);
            let (x, y) = (px as f32 / scale, py as f32 / scale);
            let mut dirty = true;
            match msg.message {
                WM_KEYDOWN
                    if matches!(msg.wParam, 89 | 90)
                        && GetKeyState(VK_CONTROL as i32) < 0
                        && press == Action::None
                        && !ui.workspace.comparing
                        && splash.is_none() =>
                {
                    let redo = msg.wParam == 89 || GetKeyState(VK_SHIFT as i32) < 0;
                    if let Err(e) = ui.act(
                        hwnd,
                        if redo {
                            Action::RedoEdit
                        } else {
                            Action::UndoEdit
                        },
                    ) {
                        system::message(hwnd, &e);
                    }
                }
                WM_KEYDOWN if msg.wParam == 27 => {
                    if splash.take().is_some() {
                        SetTimer(hwnd, 1, 500, None);
                    } else {
                        ui.escape();
                    }
                }
                WM_DROPFILES => {
                    let files = system::dropped_files(msg.wParam);
                    if let Err(e) = ui.import_files(hwnd, files) {
                        system::message(hwnd, &e);
                    }
                }
                WM_KEYDOWN
                    if msg.wParam == 32
                        && splash.is_none()
                        && press == Action::None
                        && ui.can_compare() =>
                {
                    ui.workspace.comparing = true
                }
                WM_KEYUP if msg.wParam == 32 && press != Action::Compare => {
                    ui.workspace.comparing = false
                }
                WM_KEYDOWN
                    if msg.wParam == 122
                        && splash.is_none()
                        && (msg.lParam & (1 << 30)) == 0
                        && press == Action::None
                        && (ui.can_compare() || ui.preview) =>
                {
                    ui.workspace.comparing = false;
                    ui.preview = !ui.preview;
                }
                WM_KEYDOWN if splash.is_some() => {
                    splash = None;
                    SetTimer(hwnd, 1, 500, None);
                }
                WM_TIMER => {
                    let live = system::live();
                    dirty = splash.is_some() || ui.dissolve.is_some() || ui.live != live;
                    if ui.busy() {
                        dirty = true;
                        if let Err(e) = ui.poll_import() {
                            system::message(hwnd, &e);
                        }
                    }
                    ui.live = live;
                    let enabled = splash.is_none()
                        && IsIconic(hwnd) == 0
                        && (ui.page == 5
                            || (ui.page == 7 && ui.selected == 3)
                            || (ui.page == 1 && ui.workspace.gallery_open)
                            || ((ui.page <= 1 || ui.page == 8 || ui.preview)
                                && ui.data.theme.widgets[3].enabled));
                    if monitor.update(enabled, false) {
                        if ui.history.len() >= 32 {
                            ui.history.pop_front();
                        }
                        ui.history.push_back(telemetry::latest());
                        dirty = true;
                    } else if !enabled {
                        ui.history.clear();
                    }
                    if splash.is_none() && check_slides.elapsed().as_secs() >= 1 {
                        check_slides = Instant::now();
                        let playing = rotation::running(&ui.dir);
                        dirty |= playing != ui.rotating;
                        ui.rotating = playing;
                    }
                    if !ui.message.is_empty() && ui.message_time.elapsed().as_secs_f32() > 3.6 {
                        ui.message.clear();
                        dirty = true
                    }
                    if last.elapsed().as_secs()
                        >= if (ui.data.theme.widgets[1].enabled || ui.page == 7 && ui.selected == 1)
                            && ui.session.running()
                        {
                            1
                        } else {
                            5
                        }
                    {
                        last = Instant::now();
                        dirty = true;
                        if live {
                            if let Ok(s) = session::Session::load(&ui.dir) {
                                ui.session = s;
                            }
                        }
                    }
                }
                ENTER => {
                    ui.workspace.comparing = false;
                    ui.live = system::live();
                    if let Ok(s) = session::Session::load(&ui.dir) {
                        ui.session = s;
                    }
                }
                WM_LBUTTONDOWN => {
                    if splash.take().is_some() {
                        SetTimer(hwnd, 1, 500, None);
                    } else if !ui.preview && y < 49. && x > ww - 138. {
                        PostMessageW(hwnd, CONTROLS, ((ww - x) / 46.) as usize, 0);
                    } else {
                        if ui.workspace.comparing {
                            continue;
                        }
                        press = ui.hit(x, y);
                        if press == Action::Compare {
                            ui.workspace.comparing = true;
                        }
                        if press == Action::Reframe {
                            ui.begin_move();
                            pan_start = (x, y, ui.data.theme.anchor());
                        }
                        if press == Action::DimSlider {
                            ui.begin_move();
                            ui.dim_at(x);
                        }
                        if let Action::Move(i) = press {
                            ui.begin_move();
                            drag = Some((i, x, y))
                        }
                        SetCapture(hwnd);
                    }
                }
                WM_MOUSEMOVE => {
                    if press == Action::Reframe && GetCapture() == hwnd {
                        ui.reframe(pan_start, x, y);
                    } else if press == Action::DimSlider && GetCapture() == hwnd {
                        ui.dim_at(x);
                    } else if let Some((i, l, t)) = drag {
                        if GetCapture() == hwnd {
                            ui.move_widget(i, x - l, y - t);
                            drag = Some((i, x, y));
                        } else {
                            drag = None;
                        }
                    } else {
                        let over = ui.hit(x, y);
                        dirty = ui.hot != over;
                        ui.hot = over;
                        let link =
                            over != Action::None || (!ui.preview && y < 49. && x > ww - 138.);
                        SetWindowLongPtrW(hwnd, GWLP_USERDATA, link as isize);
                        SetCursor(LoadCursorW(
                            null_mut(),
                            if link { IDC_HAND } else { IDC_ARROW },
                        ));
                    }
                }
                WM_LBUTTONUP => {
                    if GetCapture() == hwnd {
                        ReleaseCapture();
                        ui.workspace.comparing = false;
                        let moving = drag.take().is_some();
                        let a = press;
                        press = Action::None;
                        if moving
                            || matches!(a, Action::DimSlider | Action::Reframe)
                            || a == ui.hit(x, y)
                        {
                            if a == Action::Replay {
                                splash = Some(Instant::now());
                                SetTimer(hwnd, 1, 16, None);
                            } else if let Err(e) = ui.act(hwnd, a) {
                                system::message(hwnd, &e);
                            }
                            if ui.dissolve.is_some() {
                                SetTimer(hwnd, 1, 16, None);
                            }
                            ui.hot = Action::None;
                        }
                    }
                }
                CONTROLS => match msg.wParam {
                    0 => {
                        DestroyWindow(hwnd);
                        continue;
                    }
                    1 => {
                        ShowWindow(
                            hwnd,
                            if IsZoomed(hwnd) != 0 {
                                SW_RESTORE
                            } else {
                                SW_MAXIMIZE
                            },
                        );
                    }
                    _ => {
                        ShowWindow(hwnd, SW_MINIMIZE);
                    }
                },
                FRAME => {}
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                    continue;
                }
            }
            if !dirty || IsIconic(hwnd) != 0 {
                continue;
            }
            let mut r: RECT = zeroed();
            GetClientRect(hwnd, &mut r);
            if r.right <= 0 || r.bottom <= 0 {
                continue;
            }
            if w != r.right || h != r.bottom {
                w = r.right;
                h = r.bottom;
                if p.resize(w as u32, h as u32).is_err() {
                    p = new_target(w, h)?;
                }
            }
            let (scale, width, height) = layout(w, h);
            p.begin(scale);
            if let Some(start) = splash {
                let t = start.elapsed().as_secs_f32();
                if t >= intro::REVEAL {
                    ui.draw(&mut p, width, height, IsZoomed(hwnd) != 0);
                }
                intro::draw(&mut p, width, height, t);
                if t >= intro::DURATION {
                    splash = None;
                    SetTimer(hwnd, 1, 500, None);
                    PostMessageW(hwnd, FRAME, 0, 0);
                }
            } else {
                let blending = ui.dissolve.is_some();
                if ui.page != 0 || ui.preview || ui.workspace.comparing {
                    ui.dissolve = None;
                }
                ui.draw(&mut p, width, height, IsZoomed(hwnd) != 0);
                if blending && ui.dissolve.is_none() {
                    SetTimer(hwnd, 1, 500, None);
                }
            }
            if p.end().is_err() {
                p = new_target(w, h)?;
                PostMessageW(hwnd, FRAME, 0, 0);
            }
        }
        Ok(())
    }
}
fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_some_and(|s| s == "--preview-dir") {
        let path = PathBuf::from(args.get(2).ok_or("Provide a preview directory.")?);
        return snapshot(&path);
    }
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Missing local app data")?)
        .join("ForgeUI")
        .join("v0.5");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    if args.iter().any(|a| a == "--slideshow") {
        rotation::run(&dir)
    } else if args.iter().any(|a| a == "--runtime") {
        runtime::run(&dir)
    } else {
        open(dir, args.iter().any(|a| a == "--skip"))
    }
}
fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
    }
    use windows::Win32::System::Com::*;
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    if let Err(e) = run() {
        system::message(null_mut(), &e);
    }
    if com {
        unsafe { CoUninitialize() }
    }
}
