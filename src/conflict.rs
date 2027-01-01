// A full process/thread snapshot can take seconds on this machine.
// List only PIDs, and check executable names off the presentation thread.
use super::{CloseHandle, R};
use std::{collections::HashSet, time::Instant};
#[link(name = "kernel32")]
unsafe extern "system" {
    fn K32EnumProcesses(ids: *mut u32, size: u32, used: *mut u32) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn QueryFullProcessImageNameW(h: isize, flags: u32, path: *mut u16, size: *mut u32) -> i32;
}
#[derive(Default)]
pub struct Monitor {
    known: HashSet<u32>,
    last_refresh: Option<Instant>,
}
impl Monitor {
    pub fn check(&mut self) -> R<()> {
        let mut ids = vec![0u32; 2048];
        loop {
            let mut used = 0;
            let size = (ids.len() * 4) as u32;
            if unsafe { K32EnumProcesses(ids.as_mut_ptr(), size, &mut used) } == 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            if used < size {
                ids.truncate(used as usize / 4);
                break;
            }
            ids.resize(ids.len() * 2, 0);
        }
        if self
            .last_refresh
            .is_none_or(|t| t.elapsed().as_secs() >= 30)
        {
            self.known.clear();
            self.last_refresh = Some(Instant::now());
        }
        let mut next = HashSet::with_capacity(ids.len());
        let mut path = [0u16; 1024];
        for pid in ids {
            if pid == 0 || pid == std::process::id() {
                continue;
            }
            if !self.known.contains(&pid) {
                let h = unsafe { OpenProcess(0x1000, 0, pid) };
                if h == 0 {
                    continue;
                }
                let mut len = path.len() as u32;
                let ok = unsafe { QueryFullProcessImageNameW(h, 0, path.as_mut_ptr(), &mut len) };
                unsafe {
                    CloseHandle(h);
                }
                if ok == 0 {
                    continue;
                }
                let name = path[..len as usize]
                    .rsplit(|&x| x == 92)
                    .next()
                    .unwrap_or_default();
                let name = String::from_utf16_lossy(name).to_ascii_lowercase();
                if name.starts_with("ttrgbplus")
                    || matches!(name.as_str(), "casepanel.exe" | "tt-screen-player.exe")
                {
                    return Err("检测到其他控屏进程，请退出 TT RGB PLUS 或旧版播放器".into());
                }
            }
            next.insert(pid);
        }
        self.known = next;
        Ok(())
    }
}
