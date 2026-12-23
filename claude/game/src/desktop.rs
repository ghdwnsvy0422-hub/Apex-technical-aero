use std::fs::{self, File};
use std::path::{Path, PathBuf};
use winit::window::Icon;

const TAIL: usize = 6;
const WIDEST: usize = 160;

#[cfg(windows)]
static RECORD: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

#[cfg(windows)]
mod system {
    use std::ffi::c_void;

    pub const OUTPUTS: [u32; 2] = [-11i32 as u32, -12i32 as u32];
    pub const ERROR_ICON: u32 = 0x10;
    pub const FOREGROUND: u32 = 0x1_0000;
    pub const BY_ADDRESS: u32 = 0x4 | 0x2;

    #[repr(C)]
    pub struct Exception {
        pub code: u32,
        pub flags: u32,
        pub next: *const Exception,
        pub address: *const c_void,
    }

    #[repr(C)]
    pub struct Fault {
        pub exception: *const Exception,
        pub context: *const c_void,
    }

    #[repr(C)]
    #[derive(Default)]
    pub struct Memory {
        pub length: u32,
        pub load: u32,
        pub total: u64,
        pub free: u64,
        pub total_paged: u64,
        pub free_paged: u64,
        pub total_virtual: u64,
        pub free_virtual: u64,
        pub extended: u64,
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetStdHandle(which: u32) -> *mut c_void;
        pub fn SetStdHandle(which: u32, handle: *mut c_void) -> i32;
        pub fn GetFileType(handle: *mut c_void) -> u32;
        pub fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut *mut c_void) -> i32;
        pub fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, size: u32) -> u32;
        pub fn SetUnhandledExceptionFilter(filter: extern "system" fn(*const Fault) -> i32) -> *mut c_void;
        pub fn GlobalMemoryStatusEx(memory: *mut Memory) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn MessageBoxW(owner: *mut c_void, text: *const u16, title: *const u16, style: u32) -> i32;
    }
}

pub fn record(folder: &Path) -> std::io::Result<(File, PathBuf)> {
    fs::create_dir_all(folder)?;
    let path = folder.join("log.txt");
    let _ = fs::rename(&path, folder.join("log-before.txt"));
    Ok((File::create(&path)?, path))
}

pub fn message(reason: &str, record: Option<&Path>) -> String {
    let place = record.map_or(String::new(), |path| format!("\n\n기록: {}", path.display()));
    let tail = record.and_then(|path| fs::read(path).ok()).map_or(String::new(), |bytes| {
        let text = String::from_utf8_lossy(&bytes);
        let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
        let last = lines[lines.len().saturating_sub(TAIL)..].iter().map(|line| line.chars().take(WIDEST).collect::<String>());
        last.fold(String::from("\n"), |all, line| all + "\n" + &line)
    });
    format!("게임을 계속할 수 없습니다.\n\n{reason}{place}{}", tail.trim_end())
}

#[cfg(windows)]
pub fn begin(folder: &Path) {
    use std::os::windows::io::IntoRawHandle;
    let heard = system::OUTPUTS.iter().any(|which| unsafe {
        let handle = system::GetStdHandle(*which);
        !handle.is_null() && handle as isize != -1 && system::GetFileType(handle) != 0
    });
    if heard {
        return;
    }
    let Ok((file, path)) = record(folder) else { return };
    let handle = file.into_raw_handle();
    system::OUTPUTS.iter().for_each(|which| unsafe {
        system::SetStdHandle(*which, handle as _);
    });
    let _ = RECORD.set(path);
    unsafe { system::SetUnhandledExceptionFilter(broken) };
    let mut memory = system::Memory { length: std::mem::size_of::<system::Memory>() as u32, ..Default::default() };
    if unsafe { system::GlobalMemoryStatusEx(&mut memory) } != 0 {
        println!("memory {} MB, free {} MB, free with the page file {} MB", memory.total >> 20, memory.free >> 20, memory.free_paged >> 20);
    }
    let main = std::thread::current().id();
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |details| {
        usual(details);
        if std::thread::current().id() == main {
            show("예상하지 못한 오류가 났습니다. 아래 기록 파일에 자세한 내용이 있습니다.");
        }
    }));
}

#[cfg(windows)]
extern "system" fn broken(fault: *const system::Fault) -> i32 {
    let (code, address) = unsafe { ((*(*fault).exception).code, (*(*fault).exception).address) };
    let (mut module, mut name) = (std::ptr::null_mut(), [0u16; 512]);
    let found = unsafe { system::GetModuleHandleExW(system::BY_ADDRESS, address, &mut module) } != 0;
    let length = if found { unsafe { system::GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) } } else { 0 };
    let path = String::from_utf16_lossy(&name[..length as usize]);
    let file = path.rsplit('\\').next().filter(|file| !file.is_empty()).unwrap_or("?");
    eprintln!("broken {code:#010x} in {file} at {:#x}", (address as usize).wrapping_sub(module as usize));
    show(&format!("게임이나 그래픽 드라이버가 갑자기 멈췄습니다 ({code:#010x}). 다시 켜면 더 가벼운 방법으로 엽니다."));
    1
}

#[cfg(not(windows))]
pub fn begin(_: &Path) {}

#[cfg(windows)]
fn show(reason: &str) {
    if let Some(path) = RECORD.get() {
        let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (text, title) = (wide(&message(reason, Some(path))), wide("Apex"));
        unsafe { system::MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), system::ERROR_ICON | system::FOREGROUND) };
    }
}

#[cfg(not(windows))]
fn show(_: &str) {}

pub fn alarm(reason: &str) {
    eprintln!("{reason}");
    show(reason);
}

#[cfg(windows)]
pub fn icon() -> Option<Icon> {
    use winit::platform::windows::IconExtWindows;
    Icon::from_resource(1, None).ok()
}

#[cfg(not(windows))]
pub fn icon() -> Option<Icon> {
    None
}
