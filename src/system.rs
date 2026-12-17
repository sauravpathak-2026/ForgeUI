//! The only shell operations beyond wallpaper IPC. No elevated permissions.
use crate::model::Theme;
use std::{
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        UI::{Controls::Dialogs::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
    core::w,
};
use winreg::{RegKey, enums::*};
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub fn message(h: HWND, s: &str) {
    unsafe {
        MessageBoxW(
            h,
            wide(s).as_ptr(),
            w!("Forge UI"),
            MB_ICONINFORMATION | MB_OK,
        );
    }
}
pub fn confirm(h: HWND, title: &str, prompt: &str) -> bool {
    unsafe {
        MessageBoxW(
            h,
            wide(prompt).as_ptr(),
            wide(title).as_ptr(),
            MB_ICONQUESTION | MB_YESNO | MB_DEFBUTTON2,
        ) == IDYES
    }
}
pub fn choose(h: HWND) -> Vec<PathBuf> {
    let mut buf = [0u16; 32768];
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = std::mem::size_of_val(&o) as u32;
    o.hwndOwner = h;
    o.lpstrFilter = w!("Image files\0*.jpg;*.jpeg;*.png;*.webp;*.bmp\0\0");
    o.lpstrFile = buf.as_mut_ptr();
    o.nMaxFile = buf.len() as u32;
    o.Flags = OFN_PATHMUSTEXIST
        | OFN_FILEMUSTEXIST
        | OFN_NOCHANGEDIR
        | OFN_EXPLORER
        | OFN_ALLOWMULTISELECT;
    if unsafe { GetOpenFileNameW(&mut o) } == 0 {
        return vec![];
    }
    let mut parts = buf
        .split(|&n| n == 0)
        .take_while(|s| !s.is_empty())
        .map(|s| PathBuf::from(std::ffi::OsString::from_wide(s)));
    let Some(dir) = parts.next() else {
        return vec![];
    };
    let mut files: Vec<_> = parts.map(|s| dir.join(s)).collect();
    if files.is_empty() {
        files.push(dir)
    }
    files
}
/// Let the Windows shell handle network locations, long paths and keyboard navigation.
pub fn choose_folder(owner: HWND) -> Result<Option<PathBuf>, String> {
    use windows::{
        Win32::{
            Foundation::{ERROR_CANCELLED, HWND as Window},
            System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
            UI::Shell::{
                FOS_DONTADDTORECENT, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog,
                IFileOpenDialog, SIGDN_FILESYSPATH,
            },
        },
        core::{HRESULT, w},
    };
    fn pick(owner: HWND) -> windows::core::Result<PathBuf> {
        unsafe {
            let picker: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            picker.SetOptions(
                picker.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_DONTADDTORECENT,
            )?;
            picker.SetTitle(w!("Choose a wallpaper folder"))?;
            picker.Show(Some(Window(owner)))?;
            let ptr = picker.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = PathBuf::from(std::ffi::OsString::from_wide(ptr.as_wide()));
            CoTaskMemFree(Some(ptr.0.cast()));
            Ok(path)
        }
    }
    match pick(owner) {
        Ok(path) => Ok(Some(path)),
        Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => Ok(None),
        Err(e) => Err(format!("Unable to open this folder: {e}")),
    }
}

pub fn link_folders(owner: HWND) -> Option<bool> {
    let choice = unsafe {
        MessageBoxW(
            owner,
            w!(
                "Link the pictures in the selected folders?\n\nYes — Keep originals in place to save space. They must stay available. Add the folder again to pick up new images.\n\nNo — Copy the originals into the local library for offline use.\n\nOnly pictures directly in each folder are included. Individually selected files are always copied."
            ),
            w!("Add folders to ForgeUI"),
            MB_YESNOCANCEL | MB_ICONQUESTION | MB_DEFBUTTON2,
        )
    };
    match choice {
        IDYES => Some(true),
        IDNO => Some(false),
        _ => None,
    }
}

/// Consumes the HDROP from WM_DROPFILES and returns owned paths.
pub fn dropped_files(hdrop: usize) -> Vec<PathBuf> {
    use windows_sys::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP};
    let mut paths = Vec::new();
    unsafe {
        let drop = hdrop as HDROP;
        let count = DragQueryFileW(drop, u32::MAX, null_mut(), 0);
        for i in 0..count {
            let len = DragQueryFileW(drop, i, null_mut(), 0);
            let mut name = vec![0u16; len as usize + 1];
            if len > 0 && DragQueryFileW(drop, i, name.as_mut_ptr(), len + 1) == len {
                paths.push(PathBuf::from(std::ffi::OsString::from_wide(
                    &name[..len as usize],
                )));
            }
        }
        DragFinish(drop);
    }
    paths
}

pub fn open_windows() -> Result<(), String> {
    let r = unsafe {
        ShellExecuteW(
            null_mut(),
            w!("open"),
            w!("ms-settings:personalization"),
            null(),
            null(),
            SW_SHOW,
        )
    };
    if r as isize <= 32 {
        Err("Could not open Windows Settings.".into())
    } else {
        Ok(())
    }
}
fn host() -> HWND {
    unsafe { FindWindowW(w!("ForgeRuntime05"), null()) }
}
pub fn live() -> bool {
    !host().is_null()
}
pub fn stop() {
    let h = host();
    if !h.is_null() {
        unsafe {
            PostMessageW(h, WM_CLOSE, 0, 0);
        }
    }
}
pub fn publish(dir: &Path, t: &Theme) -> Result<(), String> {
    t.save_live(dir)?;
    if !t.widgets.iter().any(|w| w.enabled) {
        stop();
        return Ok(());
    }
    let h = host();
    if !h.is_null() {
        if unsafe { PostMessageW(h, WM_APP + 7, 0, 0) } == 0 {
            return Err("Could not reload the runtime.".into());
        }
    } else {
        Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
            .arg("--runtime")
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
pub fn startup(enable: Option<bool>) -> Result<bool, String> {
    fn inner(enable: Option<bool>) -> std::io::Result<bool> {
        const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
        const NAME: &str = "ForgeUIWidgets05";
        let root = RegKey::predef(HKEY_CURRENT_USER);
        let cmd = format!("\"{}\" --runtime", std::env::current_exe()?.display());
        if let Some(on) = enable {
            let key = root.open_subkey_with_flags(KEY, KEY_SET_VALUE)?;
            if on {
                key.set_value(NAME, &cmd)?
            } else {
                key.delete_value(NAME)?
            }
        }
        Ok(root
            .open_subkey(KEY)?
            .get_value::<String, _>(NAME)
            .unwrap_or_default()
            == cmd)
    }
    inner(enable).map_err(|e| e.to_string())
}

/// Physical screen in system-DPI logical units, matching the widget host.
pub fn screen() -> (f32, f32) {
    unsafe {
        let s = windows_sys::Win32::UI::HiDpi::GetDpiForSystem().max(96) as f32 / 96.;
        (
            GetSystemMetrics(SM_CXSCREEN).max(1) as f32 / s,
            GetSystemMetrics(SM_CYSCREEN).max(1) as f32 / s,
        )
    }
}

/// The OS chooser lists installed families. Text size is controlled by the widget's scale.
pub fn family(owner: HWND, name: &str) -> Option<String> {
    use windows_sys::Win32::Graphics::Gdi::LOGFONTW;
    unsafe {
        let mut font: LOGFONTW = std::mem::zeroed();
        for (dst, unit) in font.lfFaceName.iter_mut().take(31).zip(name.encode_utf16()) {
            *dst = unit;
        }
        font.lfWeight = 400;
        font.lfHeight = -18;
        let mut req: CHOOSEFONTW = std::mem::zeroed();
        req.lStructSize = std::mem::size_of::<CHOOSEFONTW>() as u32;
        req.hwndOwner = owner;
        req.Flags = CF_SCREENFONTS
            | CF_INITTOLOGFONTSTRUCT
            | CF_FORCEFONTEXIST
            | CF_NOVERTFONTS
            | CF_NOSIZESEL
            | CF_NOSTYLESEL;
        req.lpLogFont = &mut font;
        if ChooseFontW(&mut req) == 0 {
            return None;
        }
        let n = font.lfFaceName.iter().position(|&u| u == 0).unwrap_or(31);
        let out = String::from_utf16_lossy(&font.lfFaceName[..n]);
        (!out.is_empty()).then_some(out)
    }
}
pub fn pick_color(owner: HWND, color: u32, swatches: [u32; 6]) -> Option<u32> {
    let bgr = |c: u32| (c & 0xff00) | ((c & 0xff) << 16) | ((c >> 16) & 0xff);
    let mut custom = [0xffffffu32; 16];
    for (dst, c) in custom.iter_mut().zip(swatches) {
        *dst = bgr(c);
    }
    unsafe {
        let mut req: CHOOSECOLORW = std::mem::zeroed();
        req.lStructSize = std::mem::size_of::<CHOOSECOLORW>() as u32;
        req.hwndOwner = owner;
        req.Flags = CC_FULLOPEN | CC_RGBINIT;
        req.rgbResult = bgr(color);
        req.lpCustColors = custom.as_mut_ptr();
        (ChooseColorW(&mut req) != 0).then(|| bgr(req.rgbResult))
    }
}

/// Only offer closing the previous release during a user-initiated publication.
/// Opening a draft or browsing the designer never touches an existing runtime.
pub struct Handoff {
    legacy: HWND,
    previous: HWND,
}
impl Handoff {
    pub fn prepare(owner: HWND, dir: &Path) -> Result<Option<Self>, String> {
        let previous = unsafe { FindWindowW(w!("ForgeRuntime05"), w!("Forge UI")) };
        let previous = if !previous.is_null()
            && unsafe { GetWindowLongPtrW(previous, GWLP_USERDATA) } == 0
        {
            if !confirm(
                owner,
                "Update running widgets?",
                "An earlier ForgeUI version is showing widgets. Restart them with this version and your new layout? Your sign-in settings will stay unchanged.",
            ) {
                return Ok(None);
            }
            previous
        } else {
            null_mut()
        };
        let old = unsafe { FindWindowW(w!("ForgeRuntime04"), w!("Forge UI")) };
        if old.is_null() {
            return Ok(Some(Self {
                legacy: old,
                previous,
            }));
        }
        if !confirm(
            owner,
            "Switch widget versions?",
            "Forge 0.4 widgets are running. Show this 0.5 layout and close the old widgets? Your 0.4 files and sign-in setting will stay as they are.",
        ) {
            return Ok(None);
        }
        // Before the first live publish, capture any edits made since Studio opened.
        if !dir.join("live.json").exists()
            && let Some(parent) = dir.parent()
        {
            let legacy = parent.join("v0.4");
            if legacy.join("session.json").is_file() {
                crate::session::Session::load(&legacy)?.save(dir)?;
            }
        }
        Ok(Some(Self {
            legacy: old,
            previous,
        }))
    }
    pub fn publish(self, dir: &Path, t: &Theme) -> Result<(), String> {
        // The 0.5 family has a single shared host. Wait for the old instance
        // to exit before launching the replacement under that same class.
        if !self.previous.is_null() && host() == self.previous {
            if unsafe { PostMessageW(self.previous, WM_CLOSE, 0, 0) } == 0 {
                return Err("Could not stop the previous widget runtime.".into());
            }
            for _ in 0..100 {
                if host() != self.previous {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            if host() == self.previous {
                return Err("The previous widgets are still closing. Try again shortly.".into());
            }
        }
        publish(dir, t)?;
        if !self.legacy.is_null() {
            // A failed launch must leave the old widgets available.
            for _ in 0..50 {
                if live() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            if !live() {
                return Err(
                    "The new widgets did not start. The old widgets are still running.".into(),
                );
            }
            unsafe {
                if self.legacy == FindWindowW(w!("ForgeRuntime04"), w!("Forge UI")) {
                    PostMessageW(self.legacy, WM_CLOSE, 0, 0);
                }
            }
        }
        Ok(())
    }
}

pub fn motion_enabled() -> bool {
    let mut enabled = 1i32;
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        );
    }
    enabled != 0
}
