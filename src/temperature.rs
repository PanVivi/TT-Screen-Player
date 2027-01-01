use libloading::os::windows::{
    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, Library,
};
use std::ffi::c_void;
type H = *mut c_void;
type Exec =
    unsafe extern "system" fn(H, *const i8, *const u64, usize, *mut u64, usize, *mut usize) -> i32;
type Close = unsafe extern "system" fn(H) -> i32;
#[repr(C)]
#[derive(Default)]
struct Affinity {
    mask: usize,
    group: u16,
    reserved: [u16; 3],
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThread() -> H;
    fn SetThreadGroupAffinity(thread: H, new: &Affinity, old: *mut Affinity) -> i32;
    fn GetLogicalProcessorInformationEx(rel: i32, buf: *mut u8, n: &mut u32) -> i32;
}
struct Probe(H, Exec, Close, Vec<Affinity>, #[allow(dead_code)] Library);
impl Drop for Probe {
    fn drop(&mut self) {
        unsafe {
            (self.2)(self.0);
        }
    }
}
impl Probe {
    fn open() -> Option<Self> {
        unsafe {
            let id = std::arch::x86_64::__cpuid(0);
            if [id.ebx, id.edx, id.ecx] != [0x756e6547, 0x49656e69, 0x6c65746e] {
                return None;
            }
            type Open = unsafe extern "system" fn(*mut H) -> i32;
            type Load = unsafe extern "system" fn(H, *const u8, usize) -> i32;
            let lib = Library::load_with_flags(
                r"C:\Program Files\PawnIO\PawnIOLib.dll",
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
            .ok()?;
            let open = *lib.get::<Open>(b"pawnio_open").ok()?;
            let load = *lib.get::<Load>(b"pawnio_load").ok()?;
            let exec = *lib.get::<Exec>(b"pawnio_execute").ok()?;
            let close = *lib.get::<Close>(b"pawnio_close").ok()?;
            let mut h = std::ptr::null_mut();
            if open(&mut h) < 0 || h.is_null() {
                return None;
            }
            let mut me = Self(h, exec, close, vec![], lib);
            let blob = include_bytes!("IntelMSR.bin");
            if load(h, blob.as_ptr(), blob.len()) < 0 {
                return None;
            }
            let mut len = 0;
            GetLogicalProcessorInformationEx(3, std::ptr::null_mut(), &mut len);
            let mut b = vec![0; len as usize];
            if GetLogicalProcessorInformationEx(3, b.as_mut_ptr(), &mut len) == 0 {
                return None;
            }
            let mut off = 0;
            while off + 48 <= b.len() {
                let size = u32::from_le_bytes(b[off + 4..off + 8].try_into().ok()?) as usize;
                if size < 48 {
                    break;
                }
                let mut a = b.as_ptr().add(off + 32).cast::<Affinity>().read_unaligned();
                a.mask &= a.mask.wrapping_neg();
                me.3.push(a);
                off += size;
            }
            Some(me)
        }
    }
    fn read(&self, reg: u64) -> Option<i32> {
        let mut result = 0;
        let mut count = 0;
        let ok = unsafe {
            (self.1)(
                self.0,
                c"ioctl_read_msr".as_ptr(),
                &reg,
                1,
                &mut result,
                1,
                &mut count,
            )
        };
        (ok >= 0 && count == 1).then_some(result as i32)
    }
    fn temperature(&self) -> Option<f64> {
        let mut highest = None;
        for a in &self.3 {
            let mut old = Affinity::default();
            unsafe {
                let t = GetCurrentThread();
                if SetThreadGroupAffinity(t, a, &mut old) == 0 {
                    continue;
                }
                let target = self.read(0x1a2);
                let reading = self.read(0x1b1);
                SetThreadGroupAffinity(t, &old, std::ptr::null_mut());
                if let (Some(tj), Some(r)) = (target, reading) {
                    let t = ((tj >> 16) & 255) - ((r >> 16) & 127);
                    if (1..=125).contains(&t) {
                        highest = Some(t.max(highest.unwrap_or(0)))
                    }
                }
            }
        }
        highest.map(f64::from)
    }
}
pub fn temperature() -> Option<f64> {
    thread_local! {static P:Option<Probe>=Probe::open();}
    P.with(|p| p.as_ref()?.temperature())
}
