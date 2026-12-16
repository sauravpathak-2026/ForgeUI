//! Read-only telemetry for the GPU driving the primary display. No elevation,
//! GPU-specific DLLs, driver installs, sensor daemons, or graphics hooks.
//!
//! Construct and sample on the same worker, normally once per second. PDH
//! primes its counters on open, then reports rates over each sample interval.

use std::{
    collections::HashMap,
    ffi::c_void,
    mem::size_of,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Default, Debug)]
pub struct Reading {
    /// Windows Task Manager convention: percentage of the busiest GPU engine.
    pub gpu: Option<f32>,
    /// Main adapter temperature in degrees Celsius. No hotspot substitution.
    pub temp: Option<f32>,
    /// System-wide busy CPU time as a percentage of elapsed processor time.
    pub cpu: Option<f32>,
}

pub struct Metrics {
    previous: Option<CpuTimes>,
    adapter: Option<Adapter>,
    counters: Option<Counters>,
    checked_display: Instant,
}

impl Metrics {
    pub fn new() -> Self {
        Self {
            previous: CpuTimes::read(),
            adapter: Adapter::open(),
            counters: Counters::open(),
            checked_display: Instant::now(),
        }
    }

    pub fn sample(&mut self) -> Reading {
        let current = CpuTimes::read();
        let cpu = self
            .previous
            .zip(current)
            .and_then(|(a, b)| a.busy_until(b));
        self.previous = current;
        // A monitor can move to another adapter, including after a driver reset.
        if self.checked_display.elapsed() >= Duration::from_secs(10) {
            self.adapter = Adapter::open();
            if self.counters.is_none() {
                self.counters = Counters::open();
            }
            self.checked_display = Instant::now();
        }
        let temp = self.adapter.as_ref().and_then(Adapter::temperature);
        let gpu = self
            .adapter
            .as_ref()
            .zip(self.counters.as_mut())
            .and_then(|(a, c)| c.busiest(&a.engine_prefix));
        Reading { gpu, temp, cpu }
    }
}

#[derive(Clone, Copy)]
struct CpuTimes {
    idle: u64,
    kernel: u64,
    user: u64,
}

impl CpuTimes {
    fn read() -> Option<Self> {
        let (mut idle, mut kernel, mut user) = (0, 0, 0);
        // FILETIME occupies two consecutive 32-bit words, low word first.
        let valid = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
        (valid != 0).then_some(Self { idle, kernel, user })
    }
    fn busy_until(self, now: Self) -> Option<f32> {
        // Kernel time returned by GetSystemTimes already includes idle time.
        let elapsed = now
            .kernel
            .checked_sub(self.kernel)?
            .checked_add(now.user.checked_sub(self.user)?)?;
        let busy = elapsed.checked_sub(now.idle.checked_sub(self.idle)?)?;
        (elapsed != 0).then(|| 100. * busy as f32 / elapsed as f32)
    }
}

struct Adapter {
    raw: OpenAdapter,
    engine_prefix: String,
}
impl Adapter {
    fn open() -> Option<Self> {
        let dc = unsafe { GetDC(0) };
        if dc == 0 {
            return None;
        }
        let mut raw = OpenAdapter {
            dc,
            ..Default::default()
        };
        let status = unsafe { D3DKMTOpenAdapterFromHdc(&mut raw) };
        unsafe {
            ReleaseDC(0, dc);
        }
        if status < 0 || raw.handle == 0 {
            return None;
        }
        // The hardware query and engine counts must refer to the same LUID
        // and physical device, even if Windows also exposes integrated graphics.
        let engine_prefix = format!("0x{:08x}_0x{:08x}_phys_0_eng_", raw.high, raw.low);
        Some(Self { raw, engine_prefix })
    }
    fn temperature(&self) -> Option<f32> {
        let mut data = PerfData::default();
        let mut q = Query {
            adapter: self.raw.handle,
            kind: 62, // KMTQAITYPE_ADAPTERPERFDATA
            data: (&mut data as *mut PerfData).cast(),
            size: size_of::<PerfData>() as u32,
        };
        // D3DKMT_ADAPTER_PERFDATA::Temperature is expressed in tenths of °C.
        let status = unsafe { D3DKMTQueryAdapterInfo(&mut q) };
        (status >= 0 && (1..=1500).contains(&data.temperature))
            .then(|| data.temperature as f32 / 10.)
    }
}
impl Drop for Adapter {
    fn drop(&mut self) {
        unsafe {
            D3DKMTCloseAdapter(&self.raw.handle);
        }
    }
}

struct Counters {
    query: usize,
    engine: usize,
    // PDH returns a variable-length array followed by the UTF-16 name pool.
    // A u64 backing store guarantees native double/pointer alignment.
    buffer: Vec<u64>,
}
impl Counters {
    fn open() -> Option<Self> {
        let mut query = 0;
        if unsafe { PdhOpenQueryW(null(), 0, &mut query) } != 0 {
            return None;
        }
        let mut c = Self {
            query,
            engine: 0,
            buffer: vec![],
        };
        let path: Vec<_> = r"\GPU Engine(*)\Utilization Percentage"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        if unsafe { PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut c.engine) } != 0 {
            return None;
        }
        unsafe {
            PdhCollectQueryData(query);
        }
        Some(c)
    }
    fn busiest(&mut self, prefix: &str) -> Option<f32> {
        const FMT_DOUBLE: u32 = 0x200;
        const MORE_DATA: u32 = 0x800007d2;
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return None;
        }
        let (mut bytes, mut count) = (0, 0);
        if unsafe {
            PdhGetFormattedCounterArrayW(
                self.engine,
                FMT_DOUBLE,
                &mut bytes,
                &mut count,
                null_mut(),
            )
        } != MORE_DATA
            || !(1..=16_777_216).contains(&bytes)
        {
            return None;
        }
        self.buffer.resize((bytes as usize).div_ceil(8), 0);
        let base = self.buffer.as_mut_ptr().cast::<CounterItem>();
        let result = unsafe {
            PdhGetFormattedCounterArrayW(self.engine, FMT_DOUBLE, &mut bytes, &mut count, base)
        };
        if result != 0 || count as usize > self.buffer.len() * 8 / size_of::<CounterItem>() {
            return None;
        }
        let mut totals = HashMap::new();
        // Buffer storage remains unchanged until every name has been consumed.
        for i in 0..count as usize {
            let item = unsafe { base.add(i).read() };
            if item.status > 1 || !item.value.is_finite() || item.value < 0. {
                continue;
            }
            let Some(offset) = (item.name as usize).checked_sub(base as usize) else {
                continue;
            };
            let Some(max_len) = (self.buffer.len() * 8).checked_sub(offset) else {
                continue;
            };
            if offset % 2 != 0 || max_len < 2 {
                continue;
            }
            let units = unsafe { std::slice::from_raw_parts(item.name, (max_len / 2).min(1024)) };
            let Some(end) = units.iter().position(|v| *v == 0) else {
                continue;
            };
            let mut name = String::from_utf16_lossy(&units[..end]);
            name.make_ascii_lowercase();
            accumulate(&mut totals, &name, prefix, item.value);
        }
        // Multiple processes share one engine. Sum those percentages, then
        // select the largest engine instead of adding concurrent engines.
        totals
            .into_values()
            .reduce(f64::max)
            .map(|v| v.min(100.) as f32)
    }
}
impl Drop for Counters {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

fn accumulate(totals: &mut HashMap<u32, f64>, name: &str, prefix: &str, value: f64) {
    let Some((_, suffix)) = name.split_once("_luid_") else {
        return;
    };
    let Some(engine) = suffix
        .strip_prefix(prefix)
        .and_then(|s| s.split('_').next()?.parse::<u32>().ok())
    else {
        return;
    };
    *totals.entry(engine).or_default() += value;
}

// ABI mirrors d3dkmthk.h and pdh.h. Keep these private to this module.
#[repr(C)]
#[derive(Default)]
struct OpenAdapter {
    dc: usize,
    handle: u32,
    low: u32,
    high: u32,
    source: u32,
}
#[repr(C)]
struct Query {
    adapter: u32,
    kind: u32,
    data: *mut c_void,
    size: u32,
}
#[repr(C)]
#[derive(Default)]
struct PerfData {
    phys: u32,
    clocks_and_bandwidth: [u64; 5],
    rpm: u32,
    power: u32,
    temperature: u32,
    override_state: u8,
}
#[repr(C)]
struct CounterItem {
    name: *const u16,
    status: u32,
    value: f64,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemTimes(idle: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn GetDC(hwnd: usize) -> usize;
    fn ReleaseDC(hwnd: usize, dc: usize) -> i32;
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn D3DKMTOpenAdapterFromHdc(info: *mut OpenAdapter) -> i32;
    fn D3DKMTCloseAdapter(adapter: *const u32) -> i32;
    fn D3DKMTQueryAdapterInfo(info: *mut Query) -> i32;
}
#[link(name = "pdh", kind = "raw-dylib")]
unsafe extern "system" {
    fn PdhOpenQueryW(source: *const u16, user: usize, out: *mut usize) -> u32;
    fn PdhAddEnglishCounterW(query: usize, path: *const u16, user: usize, out: *mut usize) -> u32;
    fn PdhCollectQueryData(query: usize) -> u32;
    fn PdhGetFormattedCounterArrayW(
        counter: usize,
        fmt: u32,
        bytes: *mut u32,
        count: *mut u32,
        data: *mut CounterItem,
    ) -> u32;
    fn PdhCloseQuery(query: usize) -> u32;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu_counts_idle_only_once() {
        let a = CpuTimes {
            idle: 0,
            kernel: 0,
            user: 0,
        };
        assert_eq!(
            a.busy_until(CpuTimes {
                idle: 75,
                kernel: 80,
                user: 20
            }),
            Some(25.)
        );
        assert_eq!(a.busy_until(a), None);
    }
    #[test]
    fn isolate_display_and_aggregate_per_engine() {
        let mut engines = HashMap::new();
        let prefix = "0x00000000_0x0000f61c_phys_0_eng_";
        for (n, v) in [(0, 20.), (1, 6.), (0, 15.)] {
            accumulate(
                &mut engines,
                &format!("pid_1_luid_{prefix}{n}_engtype_3d"),
                prefix,
                v,
            );
        }
        accumulate(
            &mut engines,
            "pid_9_luid_0x00000000_0x00001234_phys_0_eng_0_engtype_3d",
            prefix,
            93.,
        );
        assert_eq!(engines[&0], 35.);
        assert_eq!(engines[&1], 6.);
    }
}
