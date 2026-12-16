//! Exercise the real worker, stop events and playback clock against a fake desktop.
//! No calls to the Windows wallpaper API. Run with cargo run --example rotation_probe.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
mod desktop {
    use super::*;
    use serde::{Deserialize, Serialize};
    #[derive(Serialize, Deserialize, Clone, Copy, Debug, Eq, PartialEq)]
    pub enum Fit {
        Fill,
    }
    #[derive(Serialize, Deserialize, Clone, Debug, Eq, PartialEq)]
    pub struct Snapshot(pub PathBuf);
    impl Snapshot {
        pub fn with_picture(&self, file: &Path, _: Fit) -> Self {
            Self(file.into())
        }
    }
    pub fn inspect() -> Result<Snapshot, String> {
        Ok(Snapshot(fs::read_to_string("fake-current").unwrap().into()))
    }
    pub fn rotate(
        dir: &Path,
        before: &Snapshot,
        target: &Snapshot,
        new_series: bool,
    ) -> Result<bool, String> {
        if inspect()?.0 != before.0 {
            return Ok(false);
        }
        if new_series {
            fs::write(dir.join("fake-undo"), before.0.to_str().unwrap()).unwrap()
        }
        fs::write(dir.join("fake-tmp"), target.0.to_str().unwrap()).unwrap();
        fs::rename(dir.join("fake-tmp"), dir.join("fake-current")).unwrap();
        Ok(true)
    }
}
#[path = "../src/rotation.rs"]
mod rotation;
fn main() {
    if std::env::args().any(|a| a == "--slideshow") {
        rotation::run(&std::env::current_dir().unwrap()).unwrap();
        return;
    }
    let previous = std::env::current_dir().unwrap();
    let dir = std::env::temp_dir().join(format!("forge-rotation-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    std::env::set_current_dir(&dir).unwrap();
    let files = ["test0", "test1", "test2"].map(|n| dir.join(n));
    for f in &files {
        fs::write(f, []).unwrap();
    }
    fs::write("fake-current", "original").unwrap();
    for (seconds, choices) in [
        (10, vec![files[0].clone(), files[1].clone()]),
        (15, vec![files[2].clone(), files[0].clone()]),
    ] {
        let t = Instant::now();
        rotation::start(&dir, choices.clone(), desktop::Fit::Fill, seconds).unwrap();
        assert!(rotation::running(&dir));
        assert_eq!(desktop::inspect().unwrap().0, choices[0]);
        while t.elapsed() < Duration::from_secs(seconds as u64 + 2)
            && desktop::inspect().unwrap().0 == choices[0]
        {
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(t.elapsed().as_secs() >= seconds as u64);
        assert_eq!(desktop::inspect().unwrap().0, choices[1]);
        assert_eq!(fs::read_to_string("fake-undo").unwrap(), "original");
        println!("frame advance after {:?}", t.elapsed());
    }
    rotation::stop(&dir).unwrap();
    assert!(!rotation::running(&dir));
    assert_eq!(desktop::inspect().unwrap().0, files[0]);
    println!("stop preserves final frame, active playlist replacement preserves original");
    std::env::set_current_dir(previous).unwrap();
    for path in &files {
        fs::remove_file(path).unwrap();
    }
    for file in ["fake-undo", "fake-current", "slideshow-stopped.json"] {
        fs::remove_file(dir.join(file)).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}
