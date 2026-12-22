use std::fs::{self, File};
use std::path::{Path, PathBuf};
use winit::window::Icon;

#[cfg(windows)]
static RECORD: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

#[cfg(windows)]
mod system {
    use std::ffi::c_void;

    pub const OUTPUTS: [u32; 2] = [-11i32 as u32, -12i32 as u32];
    pub const ERROR_ICON: u32 = 0x10;
    pub const FOREGROUND: u32 = 0x1_0000;

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetStdHandle(which: u32) -> *mut c_void;
        pub fn SetStdHandle(which: u32, handle: *mut c_void) -> i32;
        pub fn GetFileType(handle: *mut c_void) -> u32;
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn MessageBoxW(owner: *mut c_void, text: *const u16, title: *const u16, style: u32) -> i32;
    }
}

pub fn record(folder: &Path) -> std::io::Result<(File, PathBuf)> {
    fs::create_dir_all(folder)?;
    let path = folder.join("log.txt");
    Ok((File::create(&path)?, path))
}

pub fn message(reason: &str, record: Option<&Path>) -> String {
    let place = record.map_or(String::new(), |path| format!("\n\n기록: {}", path.display()));
    format!("게임을 계속할 수 없습니다.\n\n{reason}{place}")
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
    let main = std::thread::current().id();
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |details| {
        usual(details);
        if std::thread::current().id() == main {
            show("예상하지 못한 오류가 났습니다. 아래 기록 파일에 자세한 내용이 있습니다.");
        }
    }));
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
