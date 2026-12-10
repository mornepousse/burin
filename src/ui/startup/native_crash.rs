//! Windows only: noting a crash outside the program's own code before the program ends.

use std::ffi::c_void;

#[repr(C)]
struct Record {
    code: u32,
    flags: u32,
    next: *const Record,
    address: *const c_void,
}
#[repr(C)]
struct Pointers {
    record: *const Record,
    context: *const c_void,
}
#[repr(C)]
struct VersionInfo {
    size: u32,
    major: u32,
    minor: u32,
    build: u32,
    platform: u32,
    service_pack: [u16; 128],
}
type Filter = unsafe extern "system" fn(*const Pointers) -> i32;
#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetUnhandledExceptionFilter(filter: Option<Filter>) -> Option<Filter>;
    fn GetModuleHandleExW(flags: u32, name: *const c_void, module: *mut *mut c_void) -> i32;
    fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, size: u32) -> u32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(window: *mut c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
}
#[link(name = "ntdll")]
unsafe extern "system" {
    fn RtlGetVersion(info: *mut VersionInfo) -> i32;
}

pub(super) fn windows_version() -> String {
    let mut info =
        VersionInfo { size: std::mem::size_of::<VersionInfo>() as u32, major: 0, minor: 0, build: 0, platform: 0, service_pack: [0; 128] };
    unsafe { RtlGetVersion(&mut info) };
    format!("Windows {}.{} build {}", info.major, info.minor, info.build)
}

/// The file the crash happened in, without its folder.
fn module_at(address: *const c_void) -> String {
    const FROM_ADDRESS: u32 = 4;
    const NO_COUNT: u32 = 2;
    let mut module = std::ptr::null_mut();
    let mut name = [0u16; 512];
    let found = unsafe { GetModuleHandleExW(FROM_ADDRESS | NO_COUNT, address, &mut module) };
    let size = if found != 0 { unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) } } else { 0 };
    let path = String::from_utf16_lossy(&name[..size as usize]);
    path.rsplit(['\\', '/']).next().filter(|s| !s.is_empty()).unwrap_or("unknown").to_string()
}

unsafe extern "system" fn caught(info: *const Pointers) -> i32 {
    let (code, address) = unsafe { ((*(*info).record).code, (*(*info).record).address) };
    super::log(&format!("Crash outside the program's code: {code:#x} at {address:p} in {}", module_at(address)));
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let text = wide(&format!(
        "{}\n\n{}",
        crate::i18n::tr("Burin stopped unexpectedly."),
        crate::i18n::tr("Start it again: it will try another way of drawing if this happened while opening.")
    ));
    const ERROR_ICON: u32 = 0x10;
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), wide("Burin").as_ptr(), ERROR_ICON) };
    1
}

pub(super) fn catch() {
    unsafe { SetUnhandledExceptionFilter(Some(caught)) };
}
