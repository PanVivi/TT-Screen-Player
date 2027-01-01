#![windows_subsystem = "windows"]
mod amd;
use std::{
    fs,
    io::{Read, Write},
    os::windows::process::CommandExt,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
type R<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
mod runtime;
use runtime::ffmpeg;
#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenFileMappingA(access: u32, inherit: i32, name: *const i8) -> isize;
    fn MapViewOfFile(h: isize, a: u32, b: u32, c: u32, n: usize) -> *const u8;
    fn UnmapViewOfFile(p: *const u8) -> i32;
    fn CloseHandle(h: isize) -> i32;
    fn GlobalMemoryStatusEx(p: *mut u64) -> i32;
}
#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQuerySystemInformation(class: u32, p: *mut i64, size: u32, len: *mut u32) -> i32;
}
fn cpu() -> (i64, i64) {
    let mut a = [0i64; 6 * 512];
    let mut len = 0;
    if unsafe { NtQuerySystemInformation(8, a.as_mut_ptr(), size_of_val(&a) as u32, &mut len) } != 0
    {
        return (0, 0);
    }
    a[..len as usize / 8]
        .chunks_exact(6)
        .fold((0, 0), |(i, t), v| (i + v[0], t + v[1] + v[2]))
}
fn metrics(last: &mut (i64, i64)) -> [String; 3] {
    let now = cpu();
    let dt = now.1 - last.1;
    let load = if dt > 0 {
        format!("{:.0}", 100. * (1. - (now.0 - last.0) as f64 / dt as f64))
    } else {
        "--".into()
    };
    *last = now;
    let mut mem = [0u64; 8];
    mem[0] = 64;
    unsafe {
        GlobalMemoryStatusEx(mem.as_mut_ptr());
    }
    let total = mem[1] as f64 / 1073741824.;
    let used = total - mem[2] as f64 / 1073741824.;
    let mut values = [None::<f64>; 3];
    unsafe {
        let h = OpenFileMappingA(4, 0, c"Local\\ThermaltakeFileMapping".as_ptr());
        if h != 0 {
            let n = 17664 * 256;
            let p = MapViewOfFile(h, 4, 0, 0, n);
            if !p.is_null() {
                // TT LibHWInfo: 256 groups, 64 readings per group.
                for g in 0..256 {
                    let base = p.add(g * 17664);
                    if base.add(8).read_volatile() == 0 {
                        continue;
                    }
                    for j in 0..64 {
                        let q = base.add(264 + j * 272);
                        if !matches!(q.read_volatile(), b'C' | b'G') {
                            continue;
                        }
                        for (k, name) in [c"CPU Package", c"GPU Temperature", c"GPU Utilization"]
                            .iter()
                            .enumerate()
                        {
                            if name
                                .to_bytes_with_nul()
                                .iter()
                                .enumerate()
                                .all(|(i, b)| q.add(i).read_volatile() == *b)
                            {
                                let v = q.add(256).cast::<f64>().read_volatile();
                                if (0.0..=if k == 2 { 100. } else { 130. }).contains(&v) {
                                    values[k] = Some(values[k].unwrap_or(v).max(v));
                                }
                            }
                        }
                    }
                }
                UnmapViewOfFile(p);
            }
            CloseHandle(h);
        }
    }
    if let Some(x) = temperature::temperature() {
        values[0] = Some(x);
    }
    amd::read(&mut values);
    thread_local! {static CACHE:std::cell::RefCell<[Option<(Instant,f64)>;3]>=const{std::cell::RefCell::new([None;3])};}
    CACHE.with_borrow_mut(|c| {
        for (v, last) in values.iter_mut().zip(c) {
            if let Some(x) = *v {
                *last = Some((Instant::now(), x))
            } else if let Some((t, x)) = *last
                && t.elapsed().as_secs() < 4
            {
                *v = Some(x);
            }
        }
    });
    let [ct, gt, gl] = values.map(|v| v.map_or("--".into(), |x| format!("{x:.0}")));
    [
        format!("CPU   {load}%   {ct}°C"),
        format!("GPU   {gl}%   {gt}°C"),
        format!(
            "RAM   {:.0}%   {used:.1}/{total:.0} GB",
            used * 100. / total
        ),
    ]
}
fn save(path: &str, data: &[u8]) -> R<()> {
    let tmp = format!("{path}.tmp");
    fs::write(&tmp, data)?;
    for _ in 0..10 {
        if fs::rename(&tmp, path).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(5))
    }
    fs::rename(tmp, path)?;
    Ok(())
}
fn packet(cmd: &str, body: &str) -> R<[u8; 1025]> {
    let text = format!(
        "POST {cmd} 1\r\nSeqNumber=112\r\nContentType=json\r\nContentLength={}\r\n\r\n{body}",
        body.len()
    );
    let mut b = ((text.len() + 5) as u16).to_be_bytes().to_vec();
    b.extend(text.bytes());
    b.push(b.iter().fold(0u8, |s, x| s.wrapping_add(*x)));
    let mut out = [0; 1025];
    let mut w = &mut out[1..];
    w.write_all(&[90])?;
    for x in b {
        if x == 90 || x == 91 {
            w.write_all(&[91, x - 89])?
        } else {
            w.write_all(&[x])?
        }
    }
    w.write_all(&[90])?;
    Ok(out)
}
fn connect() -> R<hidapi::HidDevice> {
    let api = hidapi::HidApi::new()?;
    let d = api.open(0x264a, 0x2347)?;
    for (cmd, body) in [("conn", ""), ("realtimeDisplay", r#"{"enable": true}"#)] {
        if d.write(&packet(cmd, body)?)? != 1025 {
            return Err("HID short write".into());
        }
        let mut buf = [0; 1025];
        let n = d.read_timeout(&mut buf, 1500)?;
        if !buf[..n].windows(3).any(|b| b == b"200") {
            return Err(format!("{cmd}: no 200 response ({n} bytes)").into());
        }
    }
    Ok(d)
}
fn send(jpg: &[u8], count: u8, mut sink: impl FnMut(&[u8]) -> R<()>) -> R<()> {
    if jpg.is_empty() || jpg.len() > 0xc7fff {
        return Err("JPEG size".into());
    }
    let total = jpg.len().div_ceil(1000) as u16;
    for (i, b) in jpg.chunks(1000).enumerate() {
        let mut r = [0; 1025];
        r[1..5].copy_from_slice(&[92, 3, 253, count]);
        r[5..7].copy_from_slice(&total.to_be_bytes());
        r[7..9].copy_from_slice(&(i as u16).to_be_bytes());
        r[9] = 1;
        r[25..25 + b.len()].copy_from_slice(b);
        sink(&r)?;
    }
    Ok(())
}
mod library;
use library::Look;
mod overlay;
mod ui;
use eframe::egui;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
#[derive(Default)]
struct Shared {
    frame: Mutex<Option<egui::ColorImage>>,
    status: Mutex<String>,
    stop: AtomicBool,
    style: Mutex<Look>,
    current: Mutex<String>,
    hide_preview: AtomicBool,
    timing: playback::Timing,
}

mod conflict;
mod playback;
mod temperature;
mod tray;
use playback::play;
fn run() -> R<()> {
    let _instance = runtime::Instance::acquire()?;
    let dir = std::path::PathBuf::from(
        std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA unavailable")?,
    )
    .join("CasePanel");
    let test = std::env::args().nth(1).as_deref() == Some("--test");
    let dir = if test { dir.join("self-test") } else { dir };
    fs::create_dir_all(&dir)?;
    std::env::set_current_dir(dir)?;
    if test {
        let sample = ui::sample();
        if !std::path::Path::new(&sample).is_file() {
            return Err("TT RGB PLUS sample video not found".into());
        }
        play(vec![sample], 0, false, Default::default(), None)?;
        return Ok(());
    }
    ui::launch()
}
fn main() {
    if let Err(err) = run() {
        rfd::MessageDialog::new()
            .set_title("TT 副屏播放器 · TT Screen Player")
            .set_description(err.to_string())
            .set_level(rfd::MessageLevel::Error)
            .show();
        std::process::exit(1)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packet_slices() -> R<()> {
        for n in [1, 999, 1000, 1001, 65535, 0xc7fff] {
            let data: Vec<u8> = (0..n).map(|i| i as u8).collect();
            let mut copy = vec![];
            send(&data, 59, |r| {
                assert_eq!(&r[..5], &[0, 92, 3, 253, 59]);
                assert_eq!(
                    u16::from_be_bytes([r[5], r[6]]) as usize,
                    data.len().div_ceil(1000)
                );
                assert_eq!(u16::from_be_bytes([r[7], r[8]]) as usize, copy.len() / 1000);
                copy.extend_from_slice(&r[25..]);
                Ok(())
            })?;
            assert_eq!(&copy[..n], &data);
            assert!(copy[n..].iter().all(|x| *x == 0));
        }
        assert!(send(&vec![0; 0xc8000], 0, |_| Ok(())).is_err());
        Ok(())
    }
    #[test]
    fn command_frame() -> R<()> {
        let b = packet("conn", "")?;
        assert_eq!(&b[..2], &[0, 90]);
        assert!(b.windows(11).any(|x| x == b"POST conn 1"));
        Ok(())
    }
}
