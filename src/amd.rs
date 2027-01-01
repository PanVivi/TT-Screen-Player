use std::ffi::c_void;
type Handle = *mut c_void;
use libloading::os::windows::{LOAD_LIBRARY_SEARCH_SYSTEM32, Library};
unsafe extern "C" {
    fn malloc(n: usize) -> Handle;
}
unsafe extern "C" fn allocate(n: i32) -> Handle {
    unsafe { malloc(n as usize) }
}
type Query = unsafe extern "C" fn(Handle, i32, *mut i32) -> i32;
type Destroy = unsafe extern "C" fn(Handle) -> i32;
type Create = unsafe extern "C" fn(unsafe extern "C" fn(i32) -> Handle, i32, *mut Handle) -> i32;
struct Adl(Handle, Query, Destroy, #[allow(dead_code)] Library);
impl Drop for Adl {
    fn drop(&mut self) {
        unsafe {
            (self.2)(self.0);
        }
    }
}
impl Adl {
    fn new() -> Option<Self> {
        unsafe {
            // Keep ADL loaded until its context is destroyed, including failed initializations.
            let lib =
                Library::load_with_flags("atiadlxx.dll", LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let create = *lib.get::<Create>(b"ADL2_Main_Control_Create").ok()?;
            let query = *lib.get::<Query>(b"ADL2_New_QueryPMLogData_Get").ok()?;
            let destroy = *lib.get::<Destroy>(b"ADL2_Main_Control_Destroy").ok()?;
            let mut h = std::ptr::null_mut();
            if create(allocate, 1, &mut h) != 0 || h.is_null() {
                return None;
            }
            Some(Self(h, query, destroy, lib))
        }
    }
}
pub fn read(v: &mut [Option<f64>; 3]) {
    thread_local! {static CARD:Option<Adl>=Adl::new();}
    CARD.with(|card| {
        if let Some(d) = card {
            let mut log = [0i32; 513];
            log[0] = 2052;
            if unsafe { (d.1)(d.0, 0, log.as_mut_ptr()) } == 0 {
                for (k, i) in [(1, 8), (2, 19)] {
                    let x = log[2 * i + 2];
                    if log[2 * i + 1] == 1 && (0..=if k == 1 { 130 } else { 100 }).contains(&x) {
                        v[k] = Some(x as f64)
                    }
                }
            }
        }
    })
}
