use super::R;
use ab_glyph::FontArc;
use std::{fs, path::PathBuf};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(attributes: *const std::ffi::c_void, owner: i32, name: *const u16) -> isize;
    fn GetLastError() -> u32;
    fn GetWindowsDirectoryW(name: *mut u16, size: u32) -> u32;
}

// Hold the handle for the entire GUI session, even while minimized to tray.
pub struct Instance(isize);
impl Instance {
    pub fn acquire() -> R<Self> {
        Self::named(r"Local\PanVivi.TTScreenPlayer")
    }
    fn named(name: &str) -> R<Self> {
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let guard = Self(handle);
        if unsafe { GetLastError() } == 183 {
            return Err("TT 副屏播放器已运行，请从系统托盘打开。\nTT Screen Player is already running. Open it from the system tray.".into());
        }
        Ok(guard)
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            super::CloseHandle(self.0);
        }
    }
}

pub fn ffmpeg() -> R<PathBuf> {
    let tt = PathBuf::from(r"C:\Program Files\Tt\TT RGB PLUS\ffmpeg\ffmpeg.exe");
    if tt.is_file() {
        return Ok(tt);
    }
    // Never search the working directory or PATH in an elevated build.
    let standalone = PathBuf::from(r"C:\Program Files\FFmpeg\bin\ffmpeg.exe");
    if standalone.is_file() {
        return Ok(standalone);
    }
    Err(r"找不到 FFmpeg。请安装 TT RGB PLUS 或将 FFmpeg 安装到 C:\Program Files\FFmpeg\bin\ffmpeg.exe".into())
}
fn font_bytes(candidates: &[&str]) -> R<Vec<u8>> {
    let mut buf = [0u16; 32768];
    let n = unsafe { GetWindowsDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return Err("Cannot locate Windows fonts".into());
    }
    let dir = PathBuf::from(String::from_utf16(&buf[..n])?).join("Fonts");
    for name in candidates {
        if let Ok(b) = fs::read(dir.join(name))
            && ab_glyph::FontRef::try_from_slice(&b).is_ok()
        {
            return Ok(b);
        }
    }
    Err(format!(
        "Missing Windows fonts. Install Simplified Chinese supplemental fonts. Checked {}",
        candidates.join(", ")
    )
    .into())
}
pub fn ui_font() -> R<Vec<u8>> {
    font_bytes(&[
        "msyh.ttc",
        "msyhbd.ttc",
        "simhei.ttf",
        "simsun.ttc",
        "Deng.ttf",
    ])
}
pub fn font(candidates: &[&str]) -> R<FontArc> {
    Ok(FontArc::try_from_vec(font_bytes(candidates)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_instance_per_session() {
        let key = format!("Local\\TTScreenPlayer.Test.{}", std::process::id());
        let active = Instance::named(&key).unwrap();
        assert!(Instance::named(&key).is_err());
        drop(active);
        assert!(Instance::named(&key).is_ok());
    }
    #[test]
    fn missing_font_returns_error() {
        assert!(font(&["unavailable-font-for-tt-player-test.ttf"]).is_err());
    }
}
