use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use crate::host::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::fs::{File, TryLockError};
#[cfg(not(target_arch = "wasm32"))]
use std::io::Write;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use crate::host::thread;
use crate::host::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use crate::host::time::Instant;

const PATIENCE: u32 = 5;
const PAUSE: Duration = Duration::from_millis(60);

fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut tries = 0;
    loop {
        match fs::read(path) {
            Err(error) if error.kind() != ErrorKind::NotFound && tries < PATIENCE => tries += 1,
            found => return found,
        }
        thread::sleep(PAUSE);
    }
}

pub struct Store {
    folder: PathBuf,
}

impl Store {
    pub fn at(folder: PathBuf) -> Store {
        Store { folder }
    }

    pub fn open() -> Store {
        let variable = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let folder = variable("APEX_HOME")
            .or_else(|| variable("APPDATA").map(|p| p.join("Apex")))
            .or_else(|| variable("XDG_CONFIG_HOME").map(|p| p.join("apex")))
            .or_else(|| variable("HOME").map(|p| p.join(".config/apex")))
            .unwrap_or_else(|| PathBuf::from("settings"));
        Store::at(folder)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn claim(&self, patience: Duration) -> Result<Option<File>, String> {
        let path = self.folder.join("running.lock");
        let told = |error: std::io::Error| format!("{}: {error}", path.display());
        fs::create_dir_all(&self.folder).map_err(told)?;
        let file = File::options().create(true).truncate(false).write(true).open(&path).map_err(told)?;
        let since = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(Some(file)),
                Err(TryLockError::Error(error)) => return Err(told(error)),
                Err(TryLockError::WouldBlock) if since.elapsed() >= patience => return Ok(None),
                Err(TryLockError::WouldBlock) => thread::sleep(PAUSE),
            }
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn load<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>, String> {
        let path = self.folder.join(name);
        let text = match read(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        serde_json::from_slice(&text).map(Some).map_err(|error| {
            let _ = fs::rename(&path, self.aside(name));
            format!("{}: {error}", path.display())
        })
    }

    pub fn copy_aside(&self, name: &str) {
        let _ = fs::copy(self.folder.join(name), self.aside(name));
    }

    fn aside(&self, name: &str) -> PathBuf {
        let place = |k: u32| self.folder.join(if k == 1 { format!("{name}.broken") } else { format!("{name}.broken{k}") });
        (1..9).map(place).find(|path| !fs::exists(path).unwrap_or(false)).unwrap_or_else(|| place(9))
    }

    pub fn mended<T: DeserializeOwned + Default + Serialize>(&self, name: &str) -> Result<(Option<T>, bool), String> {
        let known = match self.load::<Value>(name)? {
            Some(Value::Object(known)) => known,
            Some(_) => {
                self.copy_aside(name);
                return Ok((None, true));
            }
            None => return Ok((None, false)),
        };
        if let Some(whole) = readable(&Value::Object(known.clone())) {
            return Ok((Some(whole), false));
        }
        self.copy_aside(name);
        let mut sound = serde_json::to_value(T::default()).map_err(|error| error.to_string())?;
        for (key, value) in known {
            let before = std::mem::replace(&mut sound[&key], value);
            if readable::<T>(&sound).is_some() {
                continue;
            }
            eprintln!("{name}: {key} 값에 읽을 수 없는 것이 있어 처음 값으로 둡니다");
            let parts = std::mem::replace(&mut sound[&key], before);
            for (part, value) in parts.as_object().cloned().unwrap_or_default() {
                let Some(whole) = sound[&key].as_object().cloned() else { break };
                sound[&key][&part] = value;
                if readable::<T>(&sound).is_none() {
                    sound[&key] = Value::Object(whole);
                }
            }
        }
        serde_json::from_value(sound).map(|mended| (Some(mended), true)).map_err(|error| error.to_string())
    }

    pub fn save<T: Serialize>(&self, name: &str, value: &T) -> Result<(), String> {
        let text = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
        let fresh = self.folder.join(format!("{name}.new"));
        fs::create_dir_all(&self.folder)
            .and_then(|_| put(&fresh, &text))
            .and_then(|_| fs::rename(&fresh, self.folder.join(name)))
            .map_err(|error| format!("{}: {error}", self.folder.join(name).display()))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn put(path: &Path, text: &[u8]) -> std::io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(text).and_then(|_| file.sync_all())
}

#[cfg(target_arch = "wasm32")]
fn put(path: &Path, text: &[u8]) -> std::io::Result<()> {
    fs::write(path, text)
}

fn readable<T: DeserializeOwned + Serialize>(value: &Value) -> Option<T> {
    let known: T = serde_json::from_value(value.clone()).ok()?;
    let again = serde_json::to_value(&known).ok()?;
    (!overflowed(value, &again)).then_some(known)
}

fn overflowed(value: &Value, again: &Value) -> bool {
    match (value, again) {
        (Value::Number(_), Value::Null) => true,
        (Value::Object(value), Value::Object(again)) => value.iter().any(|(key, value)| again.get(key).is_some_and(|again| overflowed(value, again))),
        (Value::Array(value), Value::Array(again)) => value.iter().zip(again).any(|(value, again)| overflowed(value, again)),
        _ => false,
    }
}
