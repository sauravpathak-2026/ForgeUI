//! Live study countdown and daily checklist. The clock is monotonic while the
//! app is open. Only the gap between saving and reopening uses wall time.
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{ErrorKind, Write},
    path::Path,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use windows::Win32::System::SystemInformation::GetLocalTime;

const MINUTE: u64 = 60_000;

fn local_day() -> u32 {
    // YYYYMMDD, ordered by day in the user's time zone including DST.
    let date = unsafe { GetLocalTime() };
    u32::from(date.wYear) * 10_000 + u32::from(date.wMonth) * 100 + u32::from(date.wDay)
}

fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    pub goal: String,
    pub minutes: u32,
    pub tasks: Vec<(String, bool)>,
    day: u32,
    left_ms: u64,
    // Some only in a saved, running session. Cleared on load.
    running_at_ms: Option<u64>,
    #[serde(skip)]
    started: Option<Instant>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            goal: String::new(),
            minutes: 25,
            tasks: Vec::new(),
            day: local_day(),
            left_ms: 25 * MINUTE,
            running_at_ms: None,
            started: None,
        }
    }
}

impl Session {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let bytes = match fs::read(dir.join("session.json")) {
            Ok(v) => v,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(format!("Could not read session: {e}")),
        };
        Self::restore(&bytes, Instant::now(), wall_ms(), local_day())
    }

    fn restore(bytes: &[u8], now: Instant, wall: u64, day: u32) -> Result<Self, String> {
        let mut session: Self =
            serde_json::from_slice(bytes).map_err(|e| format!("Cannot open session.json: {e}"))?;
        if !(5..=180).contains(&session.minutes)
            || session.left_ms > u64::from(session.minutes) * MINUTE
        {
            return Err("Invalid study duration in session.json.".into());
        }
        if let Some(saved) = session.running_at_ms.take() {
            // A clock adjustment backwards must never add time. An expired
            // countdown still gets one completion event on the first tick.
            session.left_ms = session.left_ms.saturating_sub(wall.saturating_sub(saved));
            session.started = Some(now);
        }
        session.rollover(day);
        Ok(session)
    }

    fn snapshot(&self, now: Instant, wall: u64) -> Self {
        let mut state = self.clone();
        state.left_ms = self.left_at(now);
        state.running_at_ms = self.started.map(|_| wall);
        state.started = None;
        state
    }

    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let snapshot = self.snapshot(Instant::now(), wall_ms());
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(dir)?;
            let partial = dir.join(format!("session-{}.tmp", std::process::id()));
            {
                let mut file = File::create(&partial)?;
                file.write_all(&serde_json::to_vec_pretty(&snapshot)?)?;
                file.sync_all()?;
            }
            fs::rename(partial, dir.join("session.json"))
        };
        write().map_err(|e| format!("Failed to save session: {e}"))
    }

    fn left_at(&self, now: Instant) -> u64 {
        let elapsed = self.started.map_or(0, |start| {
            now.saturating_duration_since(start).as_millis() as u64
        });
        self.left_ms.saturating_sub(elapsed)
    }

    pub fn remaining(&self) -> u32 {
        self.left_at(Instant::now()).div_ceil(1000) as u32
    }

    pub fn running(&self) -> bool {
        self.started.is_some()
    }

    pub fn toggle(&mut self) {
        self.toggle_at(Instant::now());
    }

    fn toggle_at(&mut self, now: Instant) {
        if self.running() {
            self.left_ms = self.left_at(now);
            self.started = None;
        } else {
            if self.left_ms == 0 {
                self.reset();
            }
            self.started = Some(now);
        }
    }

    pub fn reset(&mut self) {
        self.started = None;
        self.left_ms = u64::from(self.minutes) * MINUTE;
    }

    pub fn adjust(&mut self, delta: i32) {
        let next = self.minutes.saturating_add_signed(delta).clamp(5, 180);
        if self.minutes != next {
            self.minutes = next;
            self.reset();
        }
    }

    fn rollover(&mut self, day: u32) {
        if day > self.day {
            self.tasks.retain(|(_, done)| !done);
            self.day = day;
        }
    }

    pub fn tick(&mut self) -> bool {
        self.tick_at(Instant::now(), local_day())
    }

    fn tick_at(&mut self, now: Instant, day: u32) -> bool {
        self.rollover(day);
        if self.running() && self.left_at(now) == 0 {
            self.left_ms = 0;
            self.started = None;
            return true;
        }
        false
    }

    pub fn add(&mut self, s: &str) {
        let text = s.trim();
        if !text.is_empty() {
            self.tasks.push((text.to_owned(), false));
        }
    }

    pub fn check(&mut self, i: usize) {
        if let Some((_, done)) = self.tasks.get_mut(i) {
            *done = !*done;
        }
    }

    pub fn remove(&mut self, i: usize) {
        if i < self.tasks.len() {
            self.tasks.remove(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn state_file_roundtrip_and_invalid_input() {
        let dir = std::env::temp_dir().join(format!(
            "forge-session-{}-{}",
            std::process::id(),
            wall_ms()
        ));
        fs::create_dir(&dir).unwrap();
        let mut initial = Session::load(&dir).unwrap();
        initial.goal = "Review calculus".into();
        initial.add("Exercises");
        initial.save(&dir).unwrap();
        initial.adjust(5);
        initial.save(&dir).unwrap();
        let reopened = Session::load(&dir).unwrap();
        assert_eq!(reopened.goal, initial.goal);
        assert_eq!(reopened.tasks, initial.tasks);
        assert_eq!(reopened.remaining(), 1_800);
        let path = dir.join("session.json");
        fs::write(&path, b"{").unwrap();
        assert!(Session::load(&dir).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"{");
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn pause_keeps_subsecond_progress_and_expiry_fires_once() {
        let mut s = Session::default();
        let t = Instant::now();
        s.adjust(i32::MIN);
        s.toggle_at(t);
        s.adjust(-5);
        assert!(s.running());
        s.toggle_at(t + Duration::from_millis(299_750));
        assert_eq!(s.remaining(), 1);
        let resume = t + Duration::from_secs(900);
        s.toggle_at(resume);
        assert!(!s.tick_at(resume + Duration::from_millis(249), s.day));
        assert!(s.tick_at(resume + Duration::from_millis(250), s.day));
        assert!(!s.tick_at(resume + Duration::from_secs(3), s.day));
        s.toggle_at(resume);
        assert_eq!(s.left_at(resume), 5 * MINUTE);
        s.adjust(i32::MAX);
        assert_eq!(s.remaining(), 180 * 60);
        assert!(!s.running());
    }

    #[test]
    fn restart_reconciles_downtime_and_backward_clocks() {
        let mut s = Session::default();
        let t = Instant::now();
        s.toggle_at(t);
        let bytes = serde_json::to_vec(&s.snapshot(t + Duration::from_secs(5), 8_000)).unwrap();
        let restore = |wall| Session::restore(&bytes, t, wall, s.day).unwrap();
        assert_eq!(restore(1).left_at(t), 1_495_000);
        assert_eq!(restore(13_000).left_at(t), 1_490_000);
        let mut expired = restore(2_000_000);
        assert!(expired.tick_at(t, s.day));
        let done = serde_json::to_vec(&expired.snapshot(t, 2_000_001)).unwrap();
        let mut reopened = Session::restore(&done, t, 2_000_002, s.day).unwrap();
        assert!(!reopened.tick_at(t, s.day));
        assert_eq!(reopened.remaining(), 0);
    }

    #[test]
    fn paused_session_survives_midnight_and_carries_unfinished_tasks() {
        let mut s = Session {
            day: 20261231,
            ..Session::default()
        };
        let t = Instant::now();
        s.add("   ");
        s.add("review");
        s.add("  write  ");
        s.check(0);
        s.remove(2);
        s.check(99);
        assert!(!s.tick_at(t, 20261230));
        assert_eq!(s.tasks.len(), 2);
        s.toggle_at(t);
        s.toggle_at(t + Duration::from_secs(1));
        let saved = serde_json::to_vec(&s.snapshot(t, 0)).unwrap();
        let reopened = Session::restore(&saved, t, 86_400_000, 20270101).unwrap();
        assert_eq!(reopened.tasks, vec![("write".to_owned(), false)]);
        assert_eq!(reopened.remaining(), 1499);
        assert!(!reopened.running());
    }
}
