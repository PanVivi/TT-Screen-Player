use super::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
pub struct Look {
    pub pos: usize,
    pub scale: [u32; 3],
    pub color: [u8; 3],
    pub auto: bool,
}
impl Default for Look {
    fn default() -> Self {
        Self {
            pos: 0,
            scale: [100; 3],
            color: [255; 3],
            auto: false,
        }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub path: String,
    pub name: String,
    pub group: String,
}
impl Item {
    pub fn new(path: String, group: String) -> Self {
        let name = std::path::Path::new(&path)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        Self { path, name, group }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Library {
    pub videos: Vec<Item>,
    pub selected: usize,
    pub cycle: bool,
    pub fit: usize,
    pub look: Look,
}
impl Library {
    pub fn load() -> R<Self> {
        Self::from_file(std::path::Path::new("library.json"), ui::sample())
    }
    fn from_file(path: &std::path::Path, sample: String) -> R<Self> {
        match fs::read(path) {
            Ok(bytes) => {
                let mut x = serde_json::from_slice::<Self>(&bytes).map_err(|e| {
                    format!("无法读取视频库，原文件已保留。{} ({e})", path.display())
                })?;
                x.selected = x.selected.min(x.videos.len().saturating_sub(1));
                x.fit = x.fit.min(3);
                x.look.pos = x.look.pos.min(4);
                x.look.scale = x.look.scale.map(|n| n.clamp(50, 145));
                return Ok(x);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        let mut videos = vec![];
        if let Ok(p) = fs::read_to_string(path.with_file_name("video.txt"))
            && std::path::Path::new(p.trim()).is_file()
        {
            videos.push(Item::new(p.trim().into(), "默认".into()))
        }
        if std::path::Path::new(&sample).is_file() && !videos.iter().any(|v| v.path == sample) {
            videos.push(Item::new(sample, "原厂示例".into()))
        }
        Ok(Self {
            videos,
            selected: 0,
            cycle: false,
            fit: 0,
            look: Default::default(),
        })
    }
    pub fn list(&self) -> Vec<String> {
        let Some(item) = self.videos.get(self.selected) else {
            return vec![];
        };
        if !self.cycle {
            return vec![item.path.clone()];
        }
        self.videos
            .iter()
            .cycle()
            .skip(self.selected)
            .take(self.videos.len())
            .filter(|v| v.group.trim() == item.group.trim())
            .map(|v| v.path.clone())
            .collect()
    }
    pub fn insert(&mut self, path: String, group: String) {
        self.selected = if let Some(i) = self
            .videos
            .iter()
            .position(|v| v.path.eq_ignore_ascii_case(&path))
        {
            i
        } else {
            self.videos.push(Item::new(path, group));
            self.videos.len() - 1
        };
    }
    pub fn reorder(&mut self, i: usize, j: usize) {
        let v = self.videos.remove(i);
        self.videos.insert(j, v);
        self.selected = match self.selected {
            s if s == i => j,
            s if i < s && s <= j => s - 1,
            s if j <= s && s < i => s + 1,
            s => s,
        };
    }
}
pub fn filter(fit: usize, fps: &str) -> String {
    let f = match fit {
        1 => "scale=1110:540:force_original_aspect_ratio=decrease,pad=1110:540:(ow-iw)/2:(oh-ih)/2",
        2 => "scale=1110:540",
        3 => "crop=min(iw\\,1110):min(ih\\,540),pad=1110:540:(ow-iw)/2:(oh-ih)/2",
        _ => "scale=1110:540:force_original_aspect_ratio=increase,crop=1110:540",
    };
    format!("fps={fps},{f},setsar=1")
}
impl Library {
    pub fn persist(&self) -> R<()> {
        save("library.json", &serde_json::to_vec_pretty(self)?)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grouping() {
        let mut db = Library {
            videos: vec![],
            selected: 0,
            fit: 0,
            cycle: true,
            look: Look::default(),
        };
        for (p, g) in [("甲", "一"), ("乙", "二"), ("丙", "一"), ("丁", "一")] {
            db.insert(p.into(), g.into())
        }
        assert_eq!(db.list(), ["丁", "甲", "丙"]);
        db.reorder(2, 0);
        assert_eq!(db.list(), ["丁", "丙", "甲"]);
        db.reorder(3, 1);
        assert_eq!(db.list(), ["丁", "甲", "丙"]);
        db.videos[1].name = "修改".into();
        let copy: Library = serde_json::from_slice(&serde_json::to_vec(&db).unwrap()).unwrap();
        assert!(db == copy);
        db.cycle = false;
        assert_eq!(db.list(), ["丁"]);
    }
    #[test]
    fn scaling() {
        for i in 0..4 {
            let out = Command::new(ffmpeg().unwrap())
                .creation_flags(0x08000000)
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=size=360x640:duration=0.2",
                    "-vf",
                    &filter(i, "25"),
                    "-frames:v",
                    "1",
                    "-pix_fmt",
                    "rgb24",
                    "-f",
                    "rawvideo",
                    "-",
                ])
                .output()
                .unwrap();
            assert_eq!(
                out.stdout.len(),
                1110 * 540 * 3,
                "{i}: {:?}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }
    #[test]
    fn looping() {
        let clips = vec![test_clip("甲"), test_clip("乙")];
        let s = Arc::new(Shared::default());
        s.style.lock().unwrap().pos = 4;
        let worker = s.clone();
        let playlist = clips.clone();
        let t = std::thread::spawn(move || {
            play(playlist, 1, false, worker, Some(egui::Context::default())).unwrap()
        });
        let mut seen = vec![];
        let start = Instant::now();
        while seen.len() < 3 && start.elapsed().as_secs() < 15 {
            let current = s.current.lock().unwrap().clone();
            if !current.is_empty() && seen.last() != Some(&current) {
                seen.push(current)
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        s.stop.store(true, Ordering::Relaxed);
        t.join().unwrap();
        assert_eq!(seen, [clips[0].clone(), clips[1].clone(), clips[0].clone()]);
    }
}

#[cfg(test)]
pub(crate) fn test_clip(name: &str) -> String {
    let root = std::env::current_dir()
        .unwrap()
        .join("target")
        .join("qa-loop");
    fs::create_dir_all(&root).unwrap();
    let file = root.join(format!("{name}.mp4"));
    assert!(
        Command::new(ffmpeg().unwrap())
            .creation_flags(0x08000000)
            .args([
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "color=size=320x180:duration=0.32",
                "-c:v",
                "mpeg4"
            ])
            .arg(&file)
            .status()
            .unwrap()
            .success()
    );
    file.display().to_string()
}
#[test]
fn no_phantom_sample_or_library_overwrite() {
    let dir = std::env::current_dir().unwrap().join("target/qa-library");
    fs::create_dir_all(&dir).unwrap();
    let db = dir.join("broken.json");
    fs::write(&db, b"{").unwrap();
    assert!(Library::from_file(&db, String::new()).is_err());
    assert_eq!(fs::read(&db).unwrap(), b"{");
    let lib = Library::from_file(&dir.join("missing.json"), String::from("absent.mp4")).unwrap();
    assert!(lib.list().is_empty());
}
