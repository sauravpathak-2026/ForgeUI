//! Imports run on one short-lived worker so a large folder never blocks Studio.
//! Original bytes live separately from generated wallpaper and preview files.
use super::{BUILTINS, Custom, Studio, Theme};
use crate::design::Scene;
use image::{DynamicImage, ImageDecoder, ImageReader};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, BufReader, Seek},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread::JoinHandle,
    time::{SystemTime, UNIX_EPOCH},
};

fn digest(file: &mut File) -> Result<String, String> {
    let mut hash = Sha256::new();
    io::copy(file, &mut hash)
        .and_then(|_| file.rewind())
        .map_err(|e| e.to_string())?;
    Ok(format!("{:x}", hash.finalize()))
}

fn decode(file: File) -> Result<DynamicImage, String> {
    let mut reader = ImageReader::new(BufReader::new(file))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(320 * 1024 * 1024);
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let (w, h) = decoder.dimensions();
    if u64::from(w) * u64::from(h) > 50_000_000 {
        return Err("Select a picture under 50 megapixels.".into());
    }
    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    if let Some(o) = orientation {
        image.apply_orientation(o);
    }
    Ok(image)
}

impl Custom {
    fn original(&self, dir: &Path) -> PathBuf {
        if let Some(source) = &self.link {
            source.clone()
        } else if self.digest.is_empty() {
            dir.join(format!("{}.png", self.id))
        } else {
            dir.join(format!("{}.source", self.id))
        }
    }
    pub(super) fn thumbnail(&self, dir: &Path) -> PathBuf {
        dir.join(format!("{}.thumb.jpg", self.id))
    }
    pub(super) fn open_original(&self, dir: &Path) -> Result<File, String> {
        let mut file = File::open(self.original(dir)).map_err(|_| {
            format!(
                "{} is unavailable. Reconnect the drive or import the picture again.",
                self.name
            )
        })?;
        if self.link.is_some() && digest(&mut file)? != self.digest {
            return Err(format!(
                "{} changed on disk. Add the folder again to import the new picture.",
                self.name
            ));
        }
        Ok(file)
    }
    pub(super) fn image(&self, dir: &Path) -> Result<DynamicImage, String> {
        decode(self.open_original(dir)?)
    }
}

// If the user cancels during decoding, the worker finishes the current file
// and discards all of its new assets. Never remove an existing library file.
#[derive(Default)]
struct Pending(Vec<PathBuf>);
impl Drop for Pending {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = fs::remove_file(path);
        }
    }
}
impl Pending {
    fn create(&mut self, path: PathBuf) -> Result<File, String> {
        let file = File::create_new(&path).map_err(|e| e.to_string())?;
        self.0.push(path);
        Ok(file)
    }
}

impl Studio {
    fn add_picture(
        &mut self,
        dir: &Path,
        path: &Path,
        linked: bool,
        assets: &mut Pending,
    ) -> Result<bool, String> {
        let mut file = File::open(path).map_err(|e| e.to_string())?;
        let hash = digest(&mut file)?;
        let prior = self.images.iter().position(|item| item.digest == hash);
        if let Some(i) = prior {
            let item = &self.images[i];
            // An explicit file import may promote an existing link to a local copy.
            let reusable = match item.link.as_deref() {
                Some(source) => linked && (source == path || item.open_original(dir).is_ok()),
                None => item.original(dir).is_file(),
            };
            if reusable {
                self.select(BUILTINS + i);
                return Ok(false);
            }
        }
        let mut image = decode(file.try_clone().map_err(|e| e.to_string())?)?;
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
            .to_string();
        let scene = Scene::from_image(&image);
        let item = Custom {
            name: path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .chars()
                .take(64)
                .collect(),
            id,
            accent: scene.palette.accent,
            digest: hash,
            link: linked.then(|| path.to_path_buf()),
        };
        let mut pending = Pending::default();
        if !linked {
            file.rewind().map_err(|e| e.to_string())?;
            let mut target = pending.create(item.original(dir))?;
            io::copy(&mut file, &mut target)
                .and_then(|_| target.sync_all())
                .map_err(|e| e.to_string())?;
        }
        if image.width() > 400 || image.height() > 400 {
            image = image.thumbnail(400, 400);
        }
        let mut preview = pending.create(item.thumbnail(dir))?;
        image
            .to_rgb8()
            .write_to(&mut preview, image::ImageFormat::Jpeg)
            .map_err(|e| e.to_string())?;
        assets.0.append(&mut pending.0);
        let i = if let Some(i) = prior {
            self.images[i] = item;
            i
        } else {
            self.images.push(item);
            self.images.len() - 1
        };
        self.select(BUILTINS + i);
        self.theme.attach(scene);
        Ok(true)
    }

    #[cfg(test)]
    pub fn import(&mut self, dir: &Path, path: &Path) -> Result<(), String> {
        let mut pending = Pending::default();
        self.add_picture(dir, path, false, &mut pending)?;
        pending.0.clear();
        Ok(())
    }

    pub fn begin_import(
        &self,
        dir: &Path,
        files: Vec<PathBuf>,
        link_folders: bool,
        queue: bool,
    ) -> Result<ImportJob, String> {
        let draft = Studio {
            theme: self.theme.clone(),
            images: self.images.clone(),
            ..Default::default()
        };
        let dir = dir.to_owned();
        let progress = Arc::new(Progress::default());
        let state = progress.clone();
        let worker = std::thread::Builder::new()
            .name("Wallpaper import".into())
            .spawn(move || load(draft, &dir, files, link_folders, queue, &state))
            .map_err(|e| e.to_string())?;
        Ok(ImportJob {
            progress,
            worker: Some(worker),
        })
    }
}

struct Batch {
    images: Vec<Custom>,
    theme: Theme,
    pending: Pending,
    message: String,
}
#[derive(Default)]
struct Progress {
    done: AtomicUsize,
    total: AtomicUsize,
    cancel: AtomicBool,
}
pub struct ImportJob {
    progress: Arc<Progress>,
    worker: Option<JoinHandle<Result<Batch, String>>>,
}
impl ImportJob {
    pub fn cancel(&self) {
        self.progress.cancel.store(true, Ordering::Relaxed);
    }
    pub fn progress(&self) -> (usize, usize) {
        (
            self.progress.done.load(Ordering::Relaxed),
            self.progress.total.load(Ordering::Relaxed),
        )
    }
    pub fn poll(&mut self, studio: &mut Studio, dir: &Path) -> Option<Result<String, String>> {
        if !self.worker.as_ref()?.is_finished() {
            return None;
        }
        let result = self.worker.take()?.join();
        // Cancel wins even if the last picture finished just before the UI polled.
        if self.progress.cancel.load(Ordering::Relaxed) {
            return Some(Err("Import cancelled".into()));
        }
        let mut batch = match result {
            Ok(Ok(batch)) => batch,
            Ok(Err(message)) => return Some(Err(message)),
            Err(_) => return Some(Err("The import was interrupted.".into())),
        };
        std::mem::swap(&mut batch.images, &mut studio.images);
        std::mem::swap(&mut batch.theme, &mut studio.theme);
        if let Err(e) = studio.save(dir) {
            std::mem::swap(&mut batch.images, &mut studio.images);
            std::mem::swap(&mut batch.theme, &mut studio.theme);
            return Some(Err(e));
        }
        batch.pending.0.clear();
        Some(Ok(batch.message))
    }
}
impl Drop for ImportJob {
    fn drop(&mut self) {
        // A detached worker would be killed on process exit before Pending::drop
        // could remove its files. Normal UI cancellation waits via poll instead.
        self.cancel();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn load(
    mut draft: Studio,
    dir: &Path,
    files: Vec<PathBuf>,
    link: bool,
    queue: bool,
    progress: &Progress,
) -> Result<Batch, String> {
    let mut inputs = Vec::new();
    let mut skipped = 0;
    let mut duplicates = 0;
    let mut added = 0;
    let mut pending = Pending::default();
    for path in files {
        if progress.cancel.load(Ordering::Relaxed) {
            return Err("Import cancelled".into());
        }
        if !path.is_dir() {
            inputs.push((path, false));
            continue;
        }
        let Ok(items) = fs::read_dir(path) else {
            skipped += 1;
            continue;
        };
        let mut children = Vec::new();
        for entry in items {
            if progress.cancel.load(Ordering::Relaxed) {
                return Err("Import cancelled".into());
            }
            let Ok(item) = entry else {
                skipped += 1;
                continue;
            };
            if !item.file_type().is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            let file = item.path();
            let ext = file
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "bmp") {
                children.push((file, link));
            }
        }
        children.sort_unstable();
        inputs.extend(children);
    }
    progress.total.store(inputs.len(), Ordering::Relaxed);
    let mut failure = String::new();
    for (file, linked) in inputs {
        if progress.cancel.load(Ordering::Relaxed) {
            return Err("Import cancelled".into());
        }
        match draft.add_picture(dir, &file, linked, &mut pending) {
            Ok(new) => {
                if new {
                    added += 1
                } else {
                    duplicates += 1
                }
                if queue && !draft.theme.rotation.contains(&draft.theme.wall) {
                    draft.theme.rotation.push(draft.theme.wall);
                }
            }
            Err(reason) => {
                skipped += 1;
                failure = reason;
            }
        }
        progress.done.fetch_add(1, Ordering::Relaxed);
    }
    if added + duplicates == 0 {
        return Err(if skipped == 0 {
            "No JPEG, PNG, WebP or BMP images in this folder.".to_owned()
        } else if failure.is_empty() {
            "The selected folder could not be read.".to_owned()
        } else {
            format!("No pictures added. Skipped {skipped}. {failure}")
        });
    }
    let mut message = format!("{added} added");
    if duplicates > 0 {
        message.push_str(&format!("  ·  {duplicates} already in library"));
    }
    if skipped > 0 {
        message.push_str(&format!("  ·  {skipped} skipped"));
    }
    if queue {
        message.push_str("  ·  Queue updated");
    }
    Ok(Batch {
        images: draft.images,
        theme: draft.theme,
        pending,
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn paths(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("forge-library-{name}-{}", std::process::id()));
        let source = dir.join("input");
        fs::create_dir(&dir).unwrap();
        fs::create_dir(&source).unwrap();
        (dir, source)
    }

    fn cleanup(dir: &Path, source: &Path) {
        for folder in [source, dir] {
            for entry in fs::read_dir(folder).unwrap() {
                fs::remove_file(entry.unwrap().path()).unwrap();
            }
            fs::remove_dir(folder).unwrap();
        }
    }

    fn run(studio: &mut Studio, dir: &Path, folder: &Path, link: bool) -> Result<String, String> {
        let mut job = studio.begin_import(dir, vec![folder.to_path_buf()], link, true)?;
        let start = Instant::now();
        loop {
            if let Some(status) = job.poll(studio, dir) {
                let (done, total) = job.progress();
                assert_eq!(done, total);
                return status;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn managed_import_keeps_original_bytes_deduplicates_and_queues_once() {
        let (dir, source) = paths("managed");
        let mut studio = Studio::default();
        let file = source.join("lake.PNG");
        image::RgbImage::from_pixel(600, 300, image::Rgb([5, 20, 40]))
            .save(&file)
            .unwrap();
        let duplicate = source.join("lake2.png");
        fs::copy(&file, &duplicate).unwrap();
        fs::write(source.join("corrupt.jpg"), b"invalid").unwrap();
        let status = run(&mut studio, &dir, &source, false).unwrap();
        assert!(
            status.contains("1 added")
                && status.contains("1 skipped")
                && status.contains("1 already")
        );
        assert_eq!(studio.images.len(), 1);
        assert_eq!(studio.theme.rotation, vec![BUILTINS]);
        let item = &studio.images[0];
        assert_eq!(
            fs::read(&file).unwrap(),
            fs::read(item.original(&dir)).unwrap()
        );
        assert_eq!(image::open(item.thumbnail(&dir)).unwrap().width(), 400);
        fs::remove_file(file).unwrap();
        fs::remove_file(duplicate).unwrap();
        let restored = Studio::open(&dir).unwrap();
        let path = restored.output(&dir).unwrap();
        assert_eq!(image::open(path).unwrap().width(), 600);
        cleanup(&dir, &source);
    }

    #[test]
    fn linked_import_detects_replacement_and_preserves_render_when_offline() {
        let (dir, source) = paths("linked");
        let mut studio = Studio::default();
        let file = source.join("tree.png");
        image::RgbImage::new(20, 20).save(&file).unwrap();
        run(&mut studio, &dir, &source, true).unwrap();
        assert_eq!(studio.images[0].link.as_ref(), Some(&file));
        let rendered = studio.output(&dir).unwrap();
        fs::write(&file, b"new contents").unwrap();
        assert!(studio.output(&dir).is_err());
        fs::remove_file(file).unwrap();
        assert!(studio.output(&dir).is_err());
        assert!(rendered.exists());
        cleanup(&dir, &source);
    }

    #[test]
    fn cancelling_a_finished_worker_before_poll_discards_the_batch() {
        let (dir, source) = paths("late-cancel");
        let file = source.join("lake.png");
        image::RgbImage::new(20, 20).save(&file).unwrap();
        let mut studio = Studio::default();
        studio.save(&dir).unwrap();
        let saved = fs::read(dir.join("studio.json")).unwrap();
        let mut job = studio
            .begin_import(&dir, vec![file.clone()], false, true)
            .unwrap();
        let start = Instant::now();
        while !job.worker.as_ref().unwrap().is_finished() {
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(5));
        }
        // The source directory, studio.json, managed original and its thumbnail.
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 4);
        job.cancel();
        assert_eq!(
            job.poll(&mut studio, &dir),
            Some(Err("Import cancelled".into()))
        );
        assert!(studio.images.is_empty() && studio.theme.rotation.is_empty());
        assert_eq!(fs::read(dir.join("studio.json")).unwrap(), saved);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        assert!(file.exists());
        cleanup(&dir, &source);
    }

    #[test]
    fn closing_studio_waits_for_cleanup_of_an_in_flight_import() {
        let (dir, source) = paths("close");
        let progress = Arc::new(Progress::default());
        let state = progress.clone();
        let pending_file = dir.join("in-flight.source");
        let path = pending_file.clone();
        let (ready, started) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let mut pending = Pending::default();
            pending.create(path)?;
            ready.send(()).unwrap();
            let start = Instant::now();
            while !state.cancel.load(Ordering::Relaxed) {
                assert!(start.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(5));
            }
            Err("Import cancelled".into())
        });
        let job = ImportJob {
            progress,
            worker: Some(worker),
        };
        started.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(pending_file.is_file());
        drop(job);
        assert!(!pending_file.exists());
        cleanup(&dir, &source);
    }

    #[test]
    fn abandoning_a_pending_import_does_not_change_the_library() {
        let (dir, source) = paths("cancel");
        let file = source.join("sun.png");
        image::RgbImage::new(20, 20).save(&file).unwrap();
        let batch = load(
            Studio::default(),
            &dir,
            vec![file.clone()],
            false,
            false,
            &Progress::default(),
        )
        .unwrap();
        let original = batch.images[0].original(&dir);
        let thumb = batch.images[0].thumbnail(&dir);
        drop(batch);
        assert!(!original.exists() && !thumb.exists() && file.exists());
        cleanup(&dir, &source);
    }
}
