//! Foreground application present rate. PresentMon consumes Windows ETW events.
//! A pipe carries CSV rows in memory. No process names or frames are logged.
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, VecDeque},
    io::{BufRead, BufReader},
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{JobObjects::*, Threading::CREATE_NO_WINDOW},
    UI::WindowsAndMessaging::*,
};

const SHA: &str = "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a";
fn helper() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let path = exe.parent()?.join("PresentMon/PresentMon.exe");
    #[cfg(any(test, debug_assertions))]
    let path = if path.exists() {
        path
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vendor/PresentMon/PresentMon.exe")
    };
    let file = std::fs::read(&path).ok()?;
    (format!("{:x}", Sha256::digest(&file)) == SHA).then_some(path)
}
fn foreground() -> u32 {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        pid
    }
}
/// Parse Intel's pinned --v1_metrics layout from the end. Commas in the application name are harmless.
fn event(line: &str) -> Option<(u32, u64, f64)> {
    let mut r = line.trim_end().rsplit(',');
    let t: f64 = r.nth(3)?.parse().ok()?;
    let chain = u64::from_str_radix(r.nth(4)?.trim_start_matches("0x"), 16).ok()?;
    let pid = r.next()?.parse().ok()?;
    (t.is_finite() && t >= 0.).then_some((pid, chain, t))
}
#[derive(Default)]
struct Window {
    pid: u32,
    chains: HashMap<u64, VecDeque<f64>>,
}
impl Window {
    fn push(&mut self, pid: u32, chain: u64, t: f64) -> Option<f32> {
        if self.pid != pid {
            self.pid = pid;
            self.chains.clear()
        }
        if self.chains.len() > 64 {
            self.chains.clear()
        }
        let q = self.chains.entry(chain).or_default();
        if q.back().is_some_and(|v| *v > t || t - *v > 1.5) {
            q.clear()
        }
        q.push_back(t);
        while q.len() > 3000 || q.front().is_some_and(|v| t - *v > 1.0) {
            q.pop_front();
        }
        // Prefer the busiest swapchain; adding rates would double count multi-window applications.
        let main = self
            .chains
            .iter()
            .filter(|(_, q)| q.back().is_some_and(|v| t - *v < 0.45))
            .max_by_key(|(_, q)| q.len())?
            .1;
        let span = main.back()? - main.front()?;
        (span >= 0.32 && main.len() >= 3).then(|| ((main.len() - 1) as f64 / span) as f32)
    }
}
struct Job(HANDLE);
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
impl Job {
    fn new() -> Option<Self> {
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let handle = Self(job);
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of_val(&info) as u32,
            ) == 0
            {
                return None;
            }
            Some(handle)
        }
    }
}
pub struct Capture {
    child: Child,
    _job: Job,
    name: String,
    latest: Arc<Mutex<Option<(u32, Instant, f32)>>>,
    target: Option<u32>,
}
impl Capture {
    pub fn start(target: Option<u32>) -> Option<Self> {
        let path = helper()?;
        // Keep overlapping stop/start operations isolated, even within one process.
        use std::sync::atomic::{AtomicUsize, Ordering};
        static ID: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "ForgeUI-FPS-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        );
        let job = Job::new()?;
        let mut child = Command::new(&path)
            .args([
                "--session_name",
                &name,
                "--output_stdout",
                "--no_console_stats",
                "--v1_metrics",
                "--no_track_display",
                "--no_track_gpu",
            ])
            .current_dir(path.parent()?)
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .spawn()
            .ok()?;
        if unsafe { AssignProcessToJobObject(job.0, child.as_raw_handle()) } == 0 {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        let pipe = child.stdout.take()?;
        let latest = Arc::new(Mutex::new(None));
        let dest = latest.clone();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(pipe);
            let mut buf = Vec::with_capacity(384);
            let mut window = Window::default();
            loop {
                buf.clear();
                if !matches!(reader.read_until(b'\n', &mut buf), Ok(1..)) {
                    break;
                }
                // The application field may use a non-UTF8 Windows code page.
                let Some((pid, chain, t)) = event(&String::from_utf8_lossy(&buf)) else {
                    continue;
                };
                if pid == 0 || pid != target.unwrap_or_else(foreground) {
                    continue;
                }
                if let Some(rate) = window.push(pid, chain, t) {
                    *dest.lock().unwrap() = Some((pid, Instant::now(), rate));
                }
            }
        });
        Some(Self {
            child,
            _job: job,
            name,
            latest,
            target,
        })
    }
    pub fn fps(&self) -> Option<f32> {
        let (pid, when, rate) = (*self.latest.lock().ok()?)?;
        (pid == self.target.unwrap_or_else(foreground)
            && when.elapsed() < Duration::from_millis(1700))
        .then_some(rate)
    }
    pub fn failed(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        if self.failed() {
            return;
        }
        // Ending an ETW session makes its owner exit. A rapid toggle can reach
        // this point before PresentMon has created the session, so retry briefly.
        let path = helper();
        let stop = || {
            let Some(path) = &path else { return false };
            Command::new(path)
                .args(["--session_name", &self.name, "--terminate_existing_session"])
                .creation_flags(CREATE_NO_WINDOW)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        };
        let mut stopped = stop();
        for attempt in 0..25 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
            if !stopped && (attempt == 2 || attempt == 9) {
                stopped = stop();
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        // A forced process exit alone leaves any ETW session alive.
        if !stopped {
            stop();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse() {
        assert_eq!(
            event("sim,test.exe,128,0x000000001a,DXGI,0,0,0,3.25,0.2,14.0,0"),
            Some((128, 26, 3.25))
        );
        assert!(event("warning").is_none())
    }
    #[test]
    fn swapchains_and_gaps() {
        let mut a = Window::default();
        let mut fps = None;
        for n in 0..=120 {
            fps = a.push(4, 1, n as f64 / 120.);
            if n % 4 == 0 {
                a.push(4, 2, n as f64 / 120.);
            }
        }
        assert!((fps.unwrap() - 120.).abs() < 0.01);
        assert_eq!(a.push(4, 1, 8.), None);
        assert_eq!(a.push(5, 1, 8.1), None);
    }
}

#[cfg(test)]
mod integration {
    use super::*;
    use crate::paint::Paint;
    use std::ptr::{null, null_mut};
    use windows::Win32::System::Com::*;
    use windows_sys::core::w;

    struct Surface(HWND);
    impl Surface {
        fn new() -> Self {
            unsafe {
                CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
                let hwnd = CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    w!("STATIC"),
                    w!("Forge FPS test"),
                    WS_POPUP,
                    0,
                    0,
                    256,
                    128,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null(),
                );
                assert!(!hwnd.is_null());
                Self(hwnd)
            }
        }
    }
    impl Drop for Surface {
        fn drop(&mut self) {
            unsafe {
                DestroyWindow(self.0);
                CoUninitialize();
            }
        }
    }

    #[test]
    #[ignore = "requires permission to capture ETW and use logman"]
    fn presentmon_quick_shutdown() {
        for ms in [0, 10, 50, 150] {
            let capture = Capture::start(Some(std::process::id())).unwrap();
            let name = capture.name.clone();
            std::thread::sleep(Duration::from_millis(ms));
            let begin = Instant::now();
            drop(capture);
            eprintln!("disabled after {ms}ms, shutdown in {:?}", begin.elapsed());
            let query = Command::new("logman")
                .args(["query", &name, "-ets"])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .unwrap();
            assert!(!query.status.success(), "ETW session {name} still active");
        }
    }

    // A hidden window cannot take foreground focus. Select its PID explicitly
    // so an unrelated foreground application cannot affect this measurement.
    #[test]
    #[ignore = "requires a hardware-accelerated desktop and permission to capture ETW"]
    fn presentmon_live_fps() {
        let surface = Surface::new();
        let mut painter =
            Paint::window(windows::Win32::Foundation::HWND(surface.0), 256, 128, false).unwrap();
        let mut capture =
            Capture::start(Some(std::process::id())).expect("failed to start bundled PresentMon");
        let start = Instant::now();
        let mut renders = 0;
        let mut measured = Vec::new();
        let mut next = Duration::from_millis(1500);
        while start.elapsed() < Duration::from_secs(6) {
            painter.begin(1.);
            painter.rect((renders % 200) as f32, 40., 50., 50., 0xff854e);
            painter.end().unwrap();
            renders += 1;
            if start.elapsed() >= next {
                assert!(!capture.failed(), "PresentMon exited while sampling");
                let fps = capture.fps();
                eprintln!(
                    "{:.2}s  rendered {:.1} fps  measured {fps:?}",
                    start.elapsed().as_secs_f32(),
                    renders as f32 / start.elapsed().as_secs_f32()
                );
                measured.extend(fps);
                next += Duration::from_millis(500);
            }
            let next_frame = Duration::from_secs_f64(renders as f64 / 30.);
            std::thread::sleep(next_frame.saturating_sub(start.elapsed()));
        }
        let rate = renders as f32 / start.elapsed().as_secs_f32();
        drop(capture);
        assert!(measured.len() >= 6, "insufficient samples");
        measured.sort_by(f32::total_cmp);
        let median = measured[measured.len() / 2];
        assert!(
            (rate - median).abs() < rate * 0.2,
            "rendered {rate:.1} fps, median measurement {median:.1}"
        );
    }
}
