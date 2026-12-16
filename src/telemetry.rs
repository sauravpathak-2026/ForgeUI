//! The UI only reads a small cached snapshot. No counter sampling in the drawing path.
use crate::{
    frames::Capture,
    metrics::{Metrics, Reading},
};
use std::{
    cell::Cell,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::Duration,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
#[derive(Debug, Clone, Copy, Default)]
pub struct Sample {
    pub hardware: Reading,
    pub ram: Option<f32>,
    pub fps: Option<f32>,
    pub failed: bool,
    pub sequence: usize,
}
thread_local! {static LATEST:Cell<Sample>=Cell::new(Sample::default());}
pub fn latest() -> Sample {
    LATEST.get()
}
pub fn label(value: Option<f32>, unit: &str) -> String {
    value
        .filter(|x| x.is_finite())
        .map_or_else(|| "—".to_string(), |x| format!("{x:.0}{unit}"))
}
struct Poller {
    stop: mpsc::Sender<()>,
    thread: Option<thread::JoinHandle<()>>,
    data: Arc<Mutex<Sample>>,
}
impl Poller {
    fn new(fps: bool) -> Self {
        let data = Arc::new(Mutex::new(Sample::default()));
        let shared = data.clone();
        let (stop, rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            let mut capture = if fps { Capture::start(None) } else { None };
            let mut adapter = Metrics::new();
            let mut sequence = 0;
            loop {
                let hardware = adapter.sample();
                let ram = memory();
                let failed = fps && capture.as_mut().is_none_or(|reader| reader.failed());
                sequence += 1;
                *shared.lock().unwrap() = Sample {
                    hardware,
                    ram,
                    failed,
                    sequence,
                    fps: capture.as_ref().and_then(Capture::fps),
                };
                if !matches!(
                    rx.recv_timeout(Duration::from_millis(980)),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    break;
                }
            }
        });
        Self {
            stop,
            thread: Some(handle),
            data,
        }
    }
}
impl Drop for Poller {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
#[derive(Default)]
pub struct Monitor {
    poll: Option<Poller>,
}
impl Monitor {
    pub fn update(&mut self, enabled: bool, fps: bool) -> bool {
        if !enabled {
            self.poll = None;
            LATEST.set(Sample::default());
            return false;
        }
        let p = self.poll.get_or_insert_with(|| Poller::new(fps));
        if let Ok(d) = p.data.lock() {
            let old = LATEST.get();
            LATEST.set(*d);
            return d.sequence != old.sequence;
        }
        false
    }
}
pub fn memory() -> Option<f32> {
    memory_status().map(|m| m.load)
}

#[derive(Clone, Copy)]
pub struct MemoryStatus {
    pub load: f32,
    pub used_gb: f64,
    pub total_gb: f64,
}

pub fn memory_status() -> Option<MemoryStatus> {
    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut mem) }
        .ok()
        .map(|_| MemoryStatus {
            load: mem.dwMemoryLoad as f32,
            used_gb: mem.ullTotalPhys.saturating_sub(mem.ullAvailPhys) as f64 / 1_073_741_824.,
            total_gb: mem.ullTotalPhys as f64 / 1_073_741_824.,
        })
}
