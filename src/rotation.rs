//! One event-driven slideshow process per user session. The launcher publishes
//! frame zero itself, after the worker is waiting. No polling while idle and
//! no automatic restart at sign-in.
use crate::desktop::{self, Fit, Snapshot};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{
            CloseHandle, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, GetLastError, HANDLE,
            WAIT_OBJECT_0, WAIT_TIMEOUT,
        },
        System::Threading::{
            CreateEventW, EVENT_MODIFY_STATE, OpenEventW, SYNCHRONIZATION_SYNCHRONIZE, SetEvent,
            WaitForMultipleObjects, WaitForSingleObject,
        },
    },
    core::HSTRING,
};

const LAUNCH: &str = "FORGE_UI_SLIDESHOW_PLAN";
const LAST: &str = "slideshow-stopped.json";
const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Serialize, Deserialize)]
struct Plan {
    paths: Vec<PathBuf>,
    fit: Fit,
    seconds: u32,
    first: Snapshot,
}

fn validate(paths: &[PathBuf], seconds: u32) -> Result<(), String> {
    if !matches!(seconds, 10 | 15) {
        return Err("Choose a 10 or 15 second interval.".into());
    }
    if paths.iter().collect::<HashSet<_>>().len() < 2 {
        return Err("Select at least two different pictures.".into());
    }
    if paths.iter().any(|p| !p.is_absolute() || !p.is_file()) {
        return Err("A slideshow picture is unavailable. Check your selection.".into());
    }
    Ok(())
}

// The stop event exists only as long as the worker holds its handle.
// The separate gate guarantees an orphaned worker cannot begin a slideshow.
struct Event(HANDLE);
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
impl Event {
    fn name(dir: &Path, suffix: &str) -> HSTRING {
        let mut hash = DefaultHasher::new();
        dir.hash(&mut hash);
        HSTRING::from(format!(
            r"Local\ForgeUI.Wallpaper.{:x}.{suffix}",
            hash.finish()
        ))
    }
    fn create(dir: &Path, suffix: &str) -> Result<Self, String> {
        let name = Self::name(dir, suffix);
        let event =
            Self(unsafe { CreateEventW(None, true, false, &name) }.map_err(|e| e.to_string())?);
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            return Err("A Forge slideshow is already starting.".into());
        }
        Ok(event)
    }
    fn open(dir: &Path, suffix: &str) -> Result<Option<Self>, String> {
        let name = Self::name(dir, suffix);
        match unsafe {
            OpenEventW(
                EVENT_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE,
                false,
                &name,
            )
        } {
            Ok(event) => Ok(Some(Self(event))),
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
    fn signal(&self) -> Result<(), String> {
        unsafe { SetEvent(self.0) }.map_err(|e| e.to_string())
    }
}

pub fn running(dir: &Path) -> bool {
    matches!(Event::open(dir, "stop"), Ok(Some(_)))
}

pub fn stop(dir: &Path) -> Result<(), String> {
    if let Some(event) = Event::open(dir, "stop")? {
        event.signal()?;
        drop(event);
        let end = Instant::now() + TIMEOUT;
        while Event::open(dir, "stop")?.is_some() {
            if Instant::now() >= end {
                return Err("Slideshow is still stopping. Try again shortly.".into());
            }
            thread::sleep(Duration::from_millis(15));
        }
    }
    Ok(())
}

pub fn start(dir: &Path, paths: Vec<PathBuf>, fit: Fit, seconds: u32) -> Result<(), String> {
    validate(&paths, seconds)?;
    let previous = running(dir);
    stop(dir)?;
    let before = desktop::inspect()?;
    let replacing = previous
        && fs::read(dir.join(LAST))
            .ok()
            .and_then(|json| serde_json::from_slice::<Snapshot>(&json).ok())
            .is_some_and(|last| last == before);
    let first = before.with_picture(&paths[0], fit);
    let plan = Plan {
        paths,
        fit,
        seconds,
        first,
    };
    // No persistent playback request. Calling --slideshow without Studio's
    // ephemeral environment and gate cannot apply a wallpaper.
    let data = serde_json::to_string(&plan).map_err(|e| e.to_string())?;
    if data.encode_utf16().count() > 32000 {
        return Err("This slideshow is too large. Choose fewer pictures.".into());
    }
    let gate = Event::create(dir, "start")?;
    let mut child = Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
        .arg("--slideshow")
        .env(LAUNCH, data)
        .spawn()
        .map_err(|e| format!("Could not launch slideshow: {e}"))?;
    let deadline = Instant::now() + TIMEOUT;
    while !running(dir) {
        if child.try_wait().map_err(|e| e.to_string())?.is_some() || Instant::now() >= deadline {
            return Err("The slideshow worker did not start.".into());
        }
        thread::sleep(Duration::from_millis(15));
    }
    match desktop::rotate(dir, &before, &plan.first, !replacing) {
        Ok(true) => gate.signal(),
        result => {
            stop(dir)?;
            result?;
            Err("The Windows wallpaper changed during launch. Try again.".into())
        }
    }
}

pub fn run(dir: &Path) -> Result<(), String> {
    let Ok(data) = std::env::var(LAUNCH) else {
        return Ok(());
    };
    let Some(gate) = Event::open(dir, "start")? else {
        return Ok(());
    };
    let Plan {
        paths,
        fit,
        seconds,
        first,
    } = serde_json::from_str(&data).map_err(|e| e.to_string())?;
    validate(&paths, seconds)?;
    let cancel = Event::create(dir, "stop")?;
    // Wait for Studio to save undo history and apply the first frame.
    let ready = unsafe { WaitForMultipleObjects(&[cancel.0, gate.0], false, 15000) };
    if ready.0 != WAIT_OBJECT_0.0 + 1 {
        return Ok(());
    }
    drop(gate);
    let mut last = first;
    let mut index = 1;
    loop {
        match unsafe { WaitForSingleObject(cancel.0, seconds * 1000) } {
            WAIT_OBJECT_0 => {
                // A replacement playlist inherits undo history only when the
                // screen still matches our last successful frame.
                let bytes = serde_json::to_vec(&last).map_err(|e| e.to_string())?;
                fs::write(dir.join(LAST), bytes).map_err(|e| e.to_string())?;
                break;
            }
            WAIT_TIMEOUT => {
                let next = last.with_picture(&paths[index], fit);
                if !desktop::rotate(dir, &last, &next, false)? {
                    break;
                }
                last = next;
                index = (index + 1) % paths.len();
            }
            _ => return Err("Lost the slideshow stop signal.".into()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timing_and_gallery_validation() {
        let app = std::env::current_exe().unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        assert!(validate(&[app.clone(), app.clone()], 10).is_err());
        assert!(validate(&[source.clone(), app.clone()], 7).is_err());
        assert!(validate(&[source.clone(), app.clone()], 10).is_ok());
        assert!(validate(&[source, app], 15).is_ok());
    }

    #[test]
    fn cancel_during_startup_and_while_waiting() {
        let dir = std::env::temp_dir().join(format!("forge-signals-{}", std::process::id()));
        assert!(!running(&dir));
        stop(&dir).unwrap();
        for start in [false, true] {
            let gate = Event::create(&dir, "start").unwrap();
            let (tx, rx) = std::sync::mpsc::channel();
            let path = dir.clone();
            let worker = thread::spawn(move || {
                let ready = Event::open(&path, "start").unwrap().unwrap();
                let cancel = Event::create(&path, "stop").unwrap();
                assert!(Event::create(&path, "stop").is_err());
                tx.send(()).unwrap();
                let r = unsafe { WaitForMultipleObjects(&[cancel.0, ready.0], false, 3000) };
                if start {
                    assert_eq!(r.0, WAIT_OBJECT_0.0 + 1);
                    tx.send(()).unwrap();
                    assert_eq!(
                        unsafe { WaitForSingleObject(cancel.0, 3000) },
                        WAIT_OBJECT_0
                    );
                } else {
                    assert_eq!(r, WAIT_OBJECT_0);
                }
            });
            rx.recv_timeout(TIMEOUT).unwrap();
            assert!(running(&dir));
            if start {
                gate.signal().unwrap();
                rx.recv_timeout(TIMEOUT).unwrap();
            }
            stop(&dir).unwrap();
            worker.join().unwrap();
            assert!(!running(&dir));
        }
    }
}
