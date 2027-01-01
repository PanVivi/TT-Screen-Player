use super::*;
use std::{
    collections::{HashMap, VecDeque},
    process::Child,
    sync::{
        Condvar,
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    },
    thread,
};

const BYTES: usize = 1110 * 540 * 3;
const AHEAD: usize = 10;

// Each stage records completions, not just how often a frame was requested.
#[derive(Default)]
struct Samples {
    total: u64,
    last: Option<Instant>,
    intervals: VecDeque<u32>,
    over80: u64,
}
#[derive(Default)]
pub struct Meter(Mutex<Samples>);
impl Meter {
    pub fn mark(&self) {
        let now = Instant::now();
        let mut m = self.0.lock().unwrap();
        if let Some(last) = m.last {
            let dt = (now - last).as_micros().min(u32::MAX as u128) as u32;
            if dt > 80000 {
                m.over80 += 1
            }
            if m.intervals.len() >= 300 {
                m.intervals.pop_front();
            }
            m.intervals.push_back(dt);
        }
        m.last = Some(now);
        m.total += 1;
    }
    fn report(&self) -> (u64, String) {
        let m = self.0.lock().unwrap();
        let (total, over, last) = (m.total, m.over80, m.last);
        let mut a: Vec<u32> = m.intervals.iter().copied().collect();
        drop(m);
        if a.is_empty() || last.is_none_or(|t| t.elapsed().as_secs() > 1) {
            return (total, format!("frames={total} idle"));
        }
        a.sort_unstable();
        let fps = a.len() as f64 * 1e6 / a.iter().map(|&i| i as u64).sum::<u64>().max(1) as f64;
        (
            total,
            format!(
                "frames={total} fps={fps:.2} p95_ms={:.1} max_ms={:.1} gaps_over_80ms={over}",
                a[a.len() * 95 / 100] as f64 / 1000.,
                a.last().unwrap().to_owned() as f64 / 1000.
            ),
        )
    }
}
#[derive(Default)]
pub struct Timing {
    pub preview: Meter,
    usb: Meter,
    scheduled: Meter,
}

#[derive(Clone, Copy, Debug)]
struct Rate(&'static str, u32, u32);
impl Rate {
    const DEFAULT: Self = Self("25", 25, 1);
    fn period(self) -> Duration {
        Duration::from_secs_f64(self.2 as f64 / self.1 as f64)
    }
    fn detect(info: &str) -> Self {
        let fps = info
            .lines()
            .filter(|line| line.contains("Stream #") && line.contains("Video:"))
            .find_map(|line| {
                line.split_once(" fps")
                    .and_then(|(left, _)| left.split_whitespace().last()?.parse::<f64>().ok())
            });
        // Preserve film cadence and use an integer divisor of 50/60/120 fps sources.
        match fps.map(|x| (x * 100.).round() as u32) {
            Some(2398 | 2397 | 4795) => Self("24000/1001", 24000, 1001),
            Some(2400 | 4800) => Self("24", 24, 1),
            Some(2997 | 5994 | 11988) => Self("30000/1001", 30000, 1001),
            Some(3000 | 6000 | 12000) => Self("30", 30, 1),
            _ => Self::DEFAULT,
        }
    }
    fn probe(file: &str, executable: &std::path::Path, active: &Active, s: &Shared) -> Self {
        let mut cmd = Command::new(executable);
        cmd.creation_flags(0x08000000)
            .args([
                "-hide_banner",
                "-nostdin",
                "-protocol_whitelist",
                "file,pipe",
                "-i",
                file,
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        // Make the probe cancellable by the same shutdown path as the decoder.
        let mut pipe = {
            let mut slot = active.lock().unwrap();
            if s.stop.load(Ordering::Relaxed) {
                return Self::DEFAULT;
            }
            let Ok(mut child) = cmd.spawn() else {
                return Self::DEFAULT;
            };
            let pipe = child.stderr.take().unwrap();
            *slot = Some(child);
            pipe
        };
        let mut info = Vec::new();
        let _ = (&mut pipe).take(256 * 1024).read_to_end(&mut info);
        drop(pipe);
        if let Some(mut child) = active.lock().unwrap().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        Self::detect(&String::from_utf8_lossy(&info))
    }
}

struct Frame {
    raw: Vec<u8>,
    file: Arc<str>,
    period: Duration,
}
type Active = Mutex<Option<Child>>;
fn decode(
    files: &[String],
    fit: usize,
    s: &Shared,
    active: &Active,
    tx: SyncSender<Frame>,
    pool: Receiver<Vec<u8>>,
) -> R<()> {
    let executable = ffmpeg()?;
    let mut rates = HashMap::new();
    let mut empty = 0;
    for path in files.iter().cycle() {
        if s.stop.load(Ordering::Relaxed) {
            break;
        }
        if empty >= files.len() {
            return Err("没有可播放的视频，请检查文件路径或编码".into());
        }
        empty += 1;
        let source = std::path::Path::new(path);
        if !source.is_absolute() || !source.is_file() {
            continue;
        }
        let file: Arc<str> = Arc::from(path.as_str());
        let rate = *rates
            .entry(path)
            .or_insert_with(|| Rate::probe(path, &executable, active, s));
        let mut cmd = Command::new(&executable);
        cmd.creation_flags(0x08000000).args([
            "-nostdin",
            "-loglevel",
            "error",
            "-protocol_whitelist",
            "file,pipe",
        ]);
        if files.len() == 1 {
            cmd.args(["-stream_loop", "-1"]);
        }
        cmd.args([
            "-threads",
            "4",
            "-i",
            path,
            "-an",
            "-vf",
            &library::filter(fit, rate.0),
            "-pix_fmt",
            "rgb24",
            "-f",
            "rawvideo",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(fs::File::create("decoder.log")?);
        let mut pipe = {
            let mut slot = active.lock().unwrap();
            if s.stop.load(Ordering::Relaxed) {
                break;
            }
            let mut child = cmd.spawn()?;
            let pipe = child.stdout.take().unwrap();
            *slot = Some(child);
            pipe
        };
        while !s.stop.load(Ordering::Relaxed) {
            let mut raw = pool.try_recv().unwrap_or_else(|_| vec![0; BYTES]);
            if pipe.read_exact(&mut raw).is_err() {
                break;
            }
            empty = 0;
            if tx
                .send(Frame {
                    raw,
                    file: file.clone(),
                    period: rate.period(),
                })
                .is_err()
            {
                break;
            }
        }
        drop(pipe);
        if let Some(mut child) = active.lock().unwrap().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    Ok(())
}

// Only the most recent pending frame matters. A write in progress always
// completes the entire JPEG before another one can replace it.
#[derive(Default)]
struct Mailbox {
    pending: Mutex<Option<Vec<u8>>>,
    ready: Condvar,
}
impl Mailbox {
    fn submit(&self, raw: Vec<u8>) -> Option<Vec<u8>> {
        let old = self.pending.lock().unwrap().replace(raw);
        self.ready.notify_one();
        old
    }
    fn receive(&self, stop: &AtomicBool) -> Option<Vec<u8>> {
        let mut pending = self.pending.lock().unwrap();
        while pending.is_none() && !stop.load(Ordering::Relaxed) {
            pending = self.ready.wait(pending).unwrap();
        }
        if stop.load(Ordering::Relaxed) {
            None
        } else {
            pending.take()
        }
    }
    fn wake(&self) {
        let _lock = self.pending.lock().unwrap();
        self.ready.notify_one()
    }
}
fn write_usb(s: &Shared, queue: &Mailbox, pool: &SyncSender<Vec<u8>>) -> R<()> {
    let Some(first) = queue.receive(&s.stop) else {
        return Ok(());
    };
    let dev = connect()?;
    let result = (|| -> R<()> {
        let mut count = 0;
        let mut jpg = Vec::with_capacity(128 * 1024);
        let mut frame = Some(first);
        while let Some(raw) = frame {
            if s.stop.load(Ordering::Relaxed) {
                break;
            }
            jpg.clear();
            jpeg_encoder::Encoder::new(&mut jpg, 83).encode(
                &raw,
                1110,
                540,
                jpeg_encoder::ColorType::Rgb,
            )?;
            let _ = pool.try_send(raw);
            send(&jpg, count, |p| {
                if dev.write(p)? != p.len() {
                    return Err("USB 写入不完整".into());
                }
                Ok(())
            })?;
            s.timing.usb.mark();
            count = (count + 1) % 60;
            frame = queue.receive(&s.stop);
        }
        Ok(())
    })();
    let _ = dev.write(&packet("realtimeDisplay", r#"{"enable": false}"#)?);
    result
}

type Readings = Mutex<Arc<[String; 3]>>;
fn monitor(s: &Shared, mut guard: Option<conflict::Monitor>, values: &Readings) -> R<()> {
    let mut prev = cpu();
    let mut first = true;
    while !s.stop.load(Ordering::Relaxed) {
        let started = Instant::now();
        if !first && let Some(g) = &mut guard {
            g.check()?;
        }
        first = false;
        let v = Arc::new(metrics(&mut prev));
        *values.lock().unwrap() = v.clone();
        let (out, clock) = s.timing.scheduled.report();
        let (sent, usb) = s.timing.usb.report();
        let (_, ui) = s.timing.preview.report();
        let (mode, total) = if guard.is_some() {
            ("USB 投屏中", sent)
        } else {
            ("本地预览", out)
        };
        let msg = format!("{mode}   ·   {total} 帧      {}", v.join("     "));
        *s.status.lock().unwrap() = msg.clone();
        let _ = save("panel-status.txt", msg.as_bytes());
        let _ = save(
            "timing.txt",
            format!("clock {clock}\npreview {ui}\nusb {usb}\n").as_bytes(),
        );
        thread::park_timeout(Duration::from_secs(1).saturating_sub(started.elapsed()));
    }
    Ok(())
}
fn present(
    s: &Shared,
    ctx: Option<&egui::Context>,
    rx: Receiver<Frame>,
    pool: &SyncSender<Vec<u8>>,
    usb: Option<&Mailbox>,
    values: &Readings,
) -> R<()> {
    let mut overlay = overlay::Overlay::new()?;
    let mut applied = None;
    let mut current = None;
    let mut deadline = None;
    let mut frames = 0;
    while !s.stop.load(Ordering::Relaxed) {
        let mut frame = match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(f) => f,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let mut due = deadline.unwrap_or_else(Instant::now);
        // Keep a fixed media clock. When resuming after a long pause, never
        // burst a backlog of stale frames or try to skip beyond the buffer.
        let now = Instant::now();
        while now >= due + frame.period {
            let Ok(next) = rx.try_recv() else {
                due = now;
                break;
            };
            due += frame.period;
            let _ = pool.try_send(frame.raw);
            frame = next;
        }
        if current
            .as_ref()
            .is_none_or(|old| !Arc::ptr_eq(old, &frame.file))
        {
            *s.current.lock().unwrap() = frame.file.to_string();
            current = Some(frame.file);
        }
        let style = *s.style.lock().unwrap();
        let reading = values.lock().unwrap().clone();
        if applied.as_ref() != Some(&(style, reading.clone())) {
            overlay.build(&reading, style);
            applied = Some((style, reading));
        }
        overlay.paint(&mut frame.raw);
        thread::sleep(due.saturating_duration_since(Instant::now()));
        if s.stop.load(Ordering::Relaxed) {
            break;
        }
        deadline = Some(due + frame.period);
        s.timing.scheduled.mark();
        if let Some(c) = ctx {
            if !s.hide_preview.load(Ordering::Relaxed) {
                let image = egui::ColorImage::from_rgb([1110, 540], &frame.raw);
                *s.frame.lock().unwrap() = Some(image);
                c.request_repaint();
            }
        } else if frames == 40 {
            let mut jpg = vec![];
            jpeg_encoder::Encoder::new(&mut jpg, 83).encode(
                &frame.raw,
                1110,
                540,
                jpeg_encoder::ColorType::Rgb,
            )?;
            save("demo.jpg", &jpg)?;
            break;
        }
        if let Some(q) = usb {
            if let Some(old) = q.submit(frame.raw) {
                let _ = pool.try_send(old);
            }
        } else {
            let _ = pool.try_send(frame.raw);
        }
        frames += 1;
    }
    Ok(())
}

pub fn play(
    files: Vec<String>,
    fit: usize,
    live: bool,
    s: Arc<Shared>,
    ctx: Option<egui::Context>,
) -> R<()> {
    if files.is_empty() {
        return Err("请先导入视频".into());
    }
    let mut guard = live.then(conflict::Monitor::default);
    if let Some(g) = &mut guard {
        g.check()?;
    }
    let values = Mutex::new(Arc::new([
        "CPU --% --°C".into(),
        "GPU --% --°C".into(),
        "RAM --% --/-- GB".into(),
    ]));
    let queue = Mailbox::default();
    let active = Mutex::new(None);
    let (tx, rx) = mpsc::sync_channel(AHEAD);
    let (recycle, pool) = mpsc::sync_channel(AHEAD + 4);

    let worker = |r: R<()>| {
        if r.is_err() {
            s.stop.store(true, Ordering::Relaxed)
        }
        r
    };
    thread::scope(|scope| {
        let monitor = scope.spawn(|| worker(monitor(&s, guard, &values)));
        let writer = scope.spawn(|| {
            if live {
                worker(write_usb(&s, &queue, &recycle))
            } else {
                Ok(())
            }
        });
        let decoder = scope.spawn(|| worker(decode(&files, fit, &s, &active, tx, pool)));
        let result = present(
            &s,
            ctx.as_ref(),
            rx,
            &recycle,
            live.then_some(&queue),
            &values,
        );
        // Dropping the receiver releases a producer waiting on a full queue.
        // Kill only the FFmpeg child owned by this session to unblock a read.
        s.stop.store(true, Ordering::Relaxed);
        if let Some(child) = active.lock().unwrap().as_mut() {
            let _ = child.kill();
        }
        queue.wake();
        monitor.thread().unpark();
        let results = [
            result,
            decoder.join().unwrap(),
            writer.join().unwrap(),
            monitor.join().unwrap(),
        ];
        for r in results {
            r?
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cadence() {
        for (rate, filter) in [
            ("59.94", "30000/1001"),
            ("60", "30"),
            ("50", "25"),
            ("25", "25"),
            ("23.98", "24000/1001"),
            ("24", "24"),
        ] {
            let line = format!(
                "  Stream #0:0[0x1](und): Video: h264 (High), 1920x1080, 5088 kb/s, {rate} fps, 60k tbn (default)"
            );
            assert_eq!(Rate::detect(&line).0, filter)
        }
        assert_eq!(Rate::detect("unrecognized").0, "25");
    }
    #[test]
    fn stalled_usb_does_not_hold_back_ui() {
        // A blocked writer leaves its mailbox unread for the entire test.
        let s = Shared::default();
        s.style.lock().unwrap().pos = 4;
        let ctx = egui::Context::default();
        let q = Mailbox::default();
        let (tx, rx) = mpsc::sync_channel(6);
        let (pool, _free) = mpsc::sync_channel(6);
        let file: Arc<str> = Arc::from("test");
        for i in 0..6 {
            tx.send(Frame {
                raw: vec![i; BYTES],
                file: file.clone(),
                period: Duration::from_millis(75),
            })
            .unwrap();
        }
        drop(tx);
        let values = Mutex::new(Arc::new(Default::default()));
        present(&s, Some(&ctx), rx, &pool, Some(&q), &values).unwrap();
        assert!(s.timing.scheduled.report().0 >= 2);
        assert_eq!(q.receive(&s.stop).unwrap()[0], 5);
        assert_eq!(s.frame.lock().unwrap().as_ref().unwrap().pixels[0].r(), 5);
    }
    #[test]
    fn stop_single_loop_with_full_queue() {
        let s = Arc::new(Shared::default());
        s.hide_preview.store(true, Ordering::Relaxed);
        s.style.lock().unwrap().pos = 4;
        let worker = s.clone();
        let t = thread::spawn(move || {
            play(
                vec![library::test_clip("single")],
                0,
                false,
                worker,
                Some(egui::Context::default()),
            )
        });
        let start = Instant::now();
        while s.timing.scheduled.report().0 < 8 && start.elapsed().as_secs() < 8 && !t.is_finished()
        {
            thread::sleep(Duration::from_millis(20));
        }
        s.stop.store(true, Ordering::Relaxed);
        t.join().unwrap().unwrap();
        assert!(s.timing.scheduled.report().0 >= 8);
        assert!(s.frame.lock().unwrap().is_none());
    }
}
