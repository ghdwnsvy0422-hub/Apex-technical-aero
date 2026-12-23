use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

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

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn load<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>, String> {
        let path = self.folder.join(name);
        let text = match fs::read(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        serde_json::from_slice(&text).map(Some).map_err(|error| {
            let _ = fs::rename(&path, self.folder.join(format!("{name}.broken")));
            format!("{}: {error}", path.display())
        })
    }

    pub fn mended<T: DeserializeOwned + Default + Serialize>(&self, name: &str) -> Result<Option<T>, String> {
        let Some(Value::Object(known)) = self.load::<Value>(name)? else { return Ok(None) };
        if let Ok(whole) = serde_json::from_value(Value::Object(known.clone())) {
            return Ok(Some(whole));
        }
        let _ = fs::copy(self.folder.join(name), self.folder.join(format!("{name}.broken")));
        let mut sound = serde_json::to_value(T::default()).map_err(|error| error.to_string())?;
        for (key, value) in known {
            let before = sound[&key].take();
            sound[&key] = value;
            if serde_json::from_value::<T>(sound.clone()).is_err() {
                eprintln!("{name}: {key} 값을 읽을 수 없어 처음 값으로 둡니다");
                sound[&key] = before;
            }
        }
        serde_json::from_value(sound).map(Some).map_err(|error| error.to_string())
    }

    pub fn save<T: Serialize>(&self, name: &str, value: &T) -> Result<(), String> {
        let text = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
        let fresh = self.folder.join(format!("{name}.new"));
        fs::create_dir_all(&self.folder)
            .and_then(|_| fs::write(&fresh, text))
            .and_then(|_| fs::rename(&fresh, self.folder.join(name)))
            .map_err(|error| format!("{}: {error}", self.folder.join(name).display()))
    }
}
