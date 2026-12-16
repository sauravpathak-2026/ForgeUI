//! One-level undo for static Windows backgrounds. No shell restart, registry
//! writes, or changes to the desktop until a recoverable snapshot is on disk.
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::{COLORREF, RPC_E_CHANGED_MODE},
        System::Com::{
            CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
            CoUninitialize,
        },
        UI::Shell::{
            DESKTOP_WALLPAPER_POSITION, DSS_DISABLED_BY_REMOTE_SESSION, DSS_SLIDESHOW,
            DWPOS_CENTER, DWPOS_FILL, DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH, DWPOS_TILE,
            DesktopWallpaper, IDesktopWallpaper,
        },
    },
    core::{HSTRING, PCWSTR, PWSTR},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fit {
    Fill,
    Fit,
    Stretch,
    Center,
    Tile,
    Span,
}

impl Fit {
    fn native(self) -> DESKTOP_WALLPAPER_POSITION {
        match self {
            Self::Fill => DWPOS_FILL,
            Self::Fit => DWPOS_FIT,
            Self::Stretch => DWPOS_STRETCH,
            Self::Center => DWPOS_CENTER,
            Self::Tile => DWPOS_TILE,
            Self::Span => DWPOS_SPAN,
        }
    }
    fn from_native(position: DESKTOP_WALLPAPER_POSITION) -> Result<Self, String> {
        match position {
            DWPOS_FILL => Ok(Self::Fill),
            DWPOS_FIT => Ok(Self::Fit),
            DWPOS_STRETCH => Ok(Self::Stretch),
            DWPOS_CENTER => Ok(Self::Center),
            DWPOS_TILE => Ok(Self::Tile),
            DWPOS_SPAN => Ok(Self::Span),
            _ => Err("Windows returned an unknown picture position.".into()),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq, Clone)]
pub(crate) struct Snapshot {
    fit: Fit,
    color: u32,
    // Windows device paths, not display indices. Indices can change on reboot.
    monitors: BTreeMap<String, PathBuf>,
}

impl Snapshot {
    pub(crate) fn with_picture(&self, file: &Path, fit: Fit) -> Self {
        let mut target = self.clone();
        target.fit = fit;
        for path in target.monitors.values_mut() {
            *path = file.to_owned();
        }
        target
    }

    fn validate(&self) -> Result<(), String> {
        if self.monitors.is_empty() {
            return Err("Windows found no active displays.".into());
        }
        for file in self.monitors.values() {
            if !file.is_absolute() || !file.is_file() {
                return Err(
                    "Undo needs the original picture. Select a local picture in Windows first."
                        .into(),
                );
            }
        }
        Ok(())
    }
}

trait Background {
    fn read(&self) -> Result<Snapshot, String>;
    fn set(&self, target: &Snapshot) -> Result<(), String>;
}

struct Apartment(bool);
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}

// Each shell object must be released before CoUninitialize on its calling thread.
fn shell<T>(action: impl FnOnce(&IDesktopWallpaper) -> Result<T, String>) -> Result<T, String> {
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if hr != RPC_E_CHANGED_MODE {
        hr.ok().map_err(shell_error)?;
    }
    let _apartment = Apartment(hr.is_ok());
    let api =
        unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }.map_err(shell_error)?;
    action(&api)
}

fn shell_error(e: windows::core::Error) -> String {
    format!("Windows wallpaper service: {e}")
}

// Both GetMonitorDevicePathAt and GetWallpaper return task-allocator strings.
unsafe fn take_string(ptr: PWSTR) -> Result<String, String> {
    if ptr.is_null() {
        return Err("Windows returned an empty path.".into());
    }
    let result = unsafe { ptr.to_string() };
    unsafe { CoTaskMemFree(Some(ptr.0.cast())) };
    result.map_err(|_| "Windows returned an invalid picture or display path.".into())
}

fn pictures(api: &IDesktopWallpaper) -> Result<Vec<(String, PathBuf)>, String> {
    let mut screens = Vec::new();
    unsafe {
        for i in 0..api.GetMonitorDevicePathCount().map_err(shell_error)? {
            let id = take_string(api.GetMonitorDevicePathAt(i).map_err(shell_error)?)?;
            let wide = HSTRING::from(&id);
            let rect = api.GetMonitorRECT(&wide).map_err(shell_error)?;
            // A disconnected monitor can be enumerated with an empty rectangle.
            if rect.left >= rect.right || rect.top >= rect.bottom {
                continue;
            }
            let file = take_string(api.GetWallpaper(&wide).map_err(shell_error)?)?;
            let item = (id, PathBuf::from(file));
            if rect.left == 0 && rect.top == 0 {
                screens.insert(0, item);
            } else {
                screens.push(item);
            }
        }
    }
    Ok(screens)
}

/// Reading the preview never changes the wallpaper or creates undo files.
pub fn current() -> Result<PathBuf, String> {
    shell(|api| {
        pictures(api)?
            .into_iter()
            .next()
            .map(|(_, file)| file)
            .filter(|file| file.is_file())
            .ok_or_else(|| "The primary display has no available picture.".into())
    })
}

impl Background for IDesktopWallpaper {
    fn read(&self) -> Result<Snapshot, String> {
        let mode = unsafe { self.GetStatus() }.map_err(shell_error)?;
        // The shell API doesn't always report Spotlight as a slideshow. Treat an
        // explicit non-picture choice in Personalization as an extra safeguard.
        let background = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers")
            .and_then(|k| k.get_value::<u32, _>("BackgroundType"));
        if mode.0 & (DSS_SLIDESHOW.0 | DSS_DISABLED_BY_REMOTE_SESSION.0) != 0
            || matches!(background, Ok(1..=3))
        {
            return Err("Switch Windows Background to Picture first. Dynamic backgrounds cannot be restored safely.".into());
        }
        Ok(Snapshot {
            fit: Fit::from_native(unsafe { self.GetPosition() }.map_err(shell_error)?)?,
            color: unsafe { self.GetBackgroundColor() }.map_err(shell_error)?.0,
            monitors: pictures(self)?.into_iter().collect(),
        })
    }

    fn set(&self, target: &Snapshot) -> Result<(), String> {
        unsafe {
            if self.GetPosition().map_err(shell_error)? != target.fit.native() {
                self.SetPosition(target.fit.native()).map_err(shell_error)?;
            }
            if let Some(first) = target.monitors.values().next()
                && target.monitors.values().all(|v| v == first)
            {
                self.SetWallpaper(PCWSTR::null(), &HSTRING::from(first.as_path()))
                    .map_err(shell_error)?;
            } else {
                for (id, path) in &target.monitors {
                    self.SetWallpaper(&HSTRING::from(id), &HSTRING::from(path.as_path()))
                        .map_err(shell_error)?;
                }
            }
            if self.GetBackgroundColor().map_err(shell_error)?.0 != target.color {
                self.SetBackgroundColor(COLORREF(target.color))
                    .map_err(shell_error)?;
            }
        }
        Ok(())
    }
}

fn record(dir: &Path) -> PathBuf {
    dir.join("wallpaper-undo.json")
}

fn save(dir: &Path, snapshot: &Snapshot) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let pending = dir.join(format!("wallpaper-undo-{}.tmp", std::process::id()));
    let bytes = serde_json::to_vec(snapshot)?;
    {
        let mut file = File::create(&pending)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
    }
    fs::rename(pending, record(dir))
}

fn load(dir: &Path) -> Result<Option<Snapshot>, String> {
    match fs::read(record(dir)) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| "The saved wallpaper history is unreadable.".into()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Could not read wallpaper history: {e}")),
    }
}

pub fn can_undo(state_dir: &Path) -> bool {
    record(state_dir).is_file()
}

fn change(
    backend: &impl Background,
    dir: &Path,
    selection: Option<(&Path, Fit)>,
) -> Result<(), String> {
    let before = backend.read()?;
    let (target, history) = match selection {
        Some((file, fit)) => {
            let target = before.with_picture(file, fit);
            if target == before {
                return Ok(());
            }
            (target, History::Save)
        }
        None => (
            load(dir)?.ok_or("No previous wallpaper saved.")?,
            History::Consume,
        ),
    };
    commit(backend, dir, &before, &target, history)
}

#[derive(Clone, Copy, PartialEq)]
enum History {
    Save,
    Keep,
    Consume,
}

// Use the same rollback policy for a manual change and each slideshow frame.
// Save even when a slideshow starts on the existing picture. Its second frame
// must still undo to the actual original, never to an unrelated older entry.
fn commit(
    backend: &impl Background,
    dir: &Path,
    before: &Snapshot,
    target: &Snapshot,
    history: History,
) -> Result<(), String> {
    before.validate()?;
    target.validate()?;
    if !before.monitors.keys().eq(target.monitors.keys()) {
        return Err("Reconnect the original displays to restore their wallpapers.".into());
    }
    let previous = load(dir)?;
    if history == History::Save {
        save(dir, before).map_err(|e| format!("Could not save the previous wallpaper: {e}"))?;
    } else if history == History::Keep {
        previous
            .as_ref()
            .ok_or("Wallpaper backup is missing.")?
            .validate()?;
    }

    if target != before
        && let Err(e) = backend.set(target)
    {
        if let Err(rollback) = backend.set(before) {
            return Err(format!("{e} Restore failed: {rollback}"));
        }
        if history == History::Save {
            let restored = match previous {
                Some(snapshot) => save(dir, &snapshot),
                None => fs::remove_file(record(dir)),
            };
            restored.map_err(|_| format!("{e} Desktop restored, undo history unavailable."))?;
        }
        return Err(e);
    }
    if history == History::Consume {
        fs::remove_file(record(dir)).map_err(|_| "Desktop restored. Could not clear history.")?;
    }
    Ok(())
}

pub(crate) fn inspect() -> Result<Snapshot, String> {
    shell(|api| {
        let current = api.read()?;
        current.validate()?;
        Ok(current)
    })
}

fn frame(
    backend: &impl Background,
    dir: &Path,
    expected: &Snapshot,
    next: &Snapshot,
    new_series: bool,
) -> Result<bool, String> {
    // An external wallpaper or topology change supersedes Forge's playlist.
    if backend.read()? != *expected {
        return Ok(false);
    }
    let history = if new_series {
        History::Save
    } else {
        History::Keep
    };
    commit(backend, dir, expected, next, history)?;
    Ok(true)
}

pub(crate) fn rotate(
    dir: &Path,
    expected: &Snapshot,
    next: &Snapshot,
    new_series: bool,
) -> Result<bool, String> {
    shell(|api| frame(api, dir, expected, next, new_series))
}

/// Apply a static local image to all screens. Keep this file at a stable path.
pub fn apply(image: &Path, fit: Fit, state_dir: &Path) -> Result<(), String> {
    crate::rotation::stop(state_dir)?;
    shell(|api| change(api, state_dir, Some((image, fit))))
}

pub fn undo(state_dir: &Path) -> Result<(), String> {
    crate::rotation::stop(state_dir)?;
    shell(|api| change(api, state_dir, None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    struct Fake {
        active: RefCell<Snapshot>,
        fail: Cell<bool>,
        writes: Cell<u32>,
    }
    impl Background for Fake {
        fn read(&self) -> Result<Snapshot, String> {
            Ok(self.active.borrow().clone())
        }
        fn set(&self, target: &Snapshot) -> Result<(), String> {
            self.writes.set(self.writes.get() + 1);
            *self.active.borrow_mut() = target.clone();
            if self.fail.replace(false) {
                return Err("Partial failure".into());
            }
            Ok(())
        }
    }

    #[test]
    fn static_wallpaper_transaction() {
        // This test touches only its own directory and an in-memory desktop.
        let dir = std::env::temp_dir().join(format!(
            "forge-undo-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let files = ["first.jpg", "second.jpg", "shared.jpg"].map(|name| {
            let file = dir.join(name);
            File::create(&file).unwrap();
            file
        });
        let original = Snapshot {
            fit: Fit::Tile,
            color: 0x343838,
            monitors: BTreeMap::from([
                ("a".to_owned(), files[0].clone()),
                ("b".to_owned(), files[1].clone()),
            ]),
        };
        let api = Fake {
            active: RefCell::new(original.clone()),
            fail: Cell::new(false),
            writes: Cell::new(0),
        };
        let apply = |fit| change(&api, &dir, Some((&files[2], fit)));
        let undo = || change(&api, &dir, None);
        // Fail before any writes if history cannot be recorded.
        assert!(change(&api, &files[0], Some((&files[2], Fit::Fill))).is_err());
        assert_eq!(api.writes.get(), 0);
        apply(Fit::Fill).unwrap();
        assert!(can_undo(&dir));
        let shared = api.read().unwrap();
        assert!(shared.monitors.values().all(|file| file == &files[2]));
        apply(Fit::Fill).unwrap(); // no-op must preserve history
        assert_eq!(api.writes.get(), 1);
        // A failed change must restore both desktop and previous history.
        api.fail.set(true);
        assert!(apply(Fit::Span).is_err());
        assert_eq!(api.read().unwrap(), shared);
        assert_eq!(load(&dir).unwrap(), Some(original.clone()));
        // Avoid applying a restore to a different physical monitor.
        api.active.borrow_mut().monitors.remove("b");
        assert!(undo().is_err());
        *api.active.borrow_mut() = shared.clone();
        api.fail.set(true);
        assert!(undo().is_err());
        assert!(can_undo(&dir));
        assert_eq!(api.read().unwrap(), shared);
        undo().unwrap();
        assert_eq!(api.read().unwrap(), original);
        assert!(!can_undo(&dir));
        for file in files {
            fs::remove_file(file).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn playlist_preserves_original_and_yields_to_external_changes() {
        let dir = std::env::temp_dir().join(format!(
            "forge-rotation-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let paths = ["one.png", "two.png", "three.png"].map(|n| {
            let f = dir.join(n);
            File::create(&f).unwrap();
            f
        });
        let original = Snapshot {
            fit: Fit::Fill,
            color: 0x773828,
            monitors: BTreeMap::from([("display".into(), paths[0].clone())]),
        };
        let api = Fake {
            active: RefCell::new(original.clone()),
            fail: Cell::new(false),
            writes: Cell::new(0),
        };
        let second = original.with_picture(&paths[1], Fit::Fit);
        let third = original.with_picture(&paths[2], Fit::Stretch);
        // The first frame is identical to the current background.
        assert!(frame(&api, &dir, &original, &original, true).unwrap());
        assert_eq!(api.writes.get(), 0);
        assert_eq!(load(&dir).unwrap(), Some(original.clone()));
        assert!(frame(&api, &dir, &original, &second, false).unwrap());
        api.fail.set(true);
        assert!(frame(&api, &dir, &second, &third, false).is_err());
        assert_eq!(api.read().unwrap(), second);
        assert!(frame(&api, &dir, &second, &third, false).unwrap());
        assert_eq!(load(&dir).unwrap(), Some(original.clone()));
        // A user's action takes precedence even between repeated playlists.
        *api.active.borrow_mut() = second.clone();
        let writes = api.writes.get();
        assert!(!frame(&api, &dir, &third, &original, false).unwrap());
        assert_eq!(api.writes.get(), writes);
        change(&api, &dir, None).unwrap();
        assert_eq!(api.read().unwrap(), original);
        for f in paths {
            fs::remove_file(f).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn positions_roundtrip() {
        for mode in [
            Fit::Fill,
            Fit::Stretch,
            Fit::Fit,
            Fit::Center,
            Fit::Span,
            Fit::Tile,
        ] {
            assert_eq!(Fit::from_native(mode.native()), Ok(mode));
        }
    }
}
