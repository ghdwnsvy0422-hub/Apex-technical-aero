use serde::{de::DeserializeOwned, Serialize};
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

    pub fn save<T: Serialize>(&self, name: &str, value: &T) -> Result<(), String> {
        let text = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
        let fresh = self.folder.join(format!("{name}.new"));
        fs::create_dir_all(&self.folder)
            .and_then(|_| fs::write(&fresh, text))
            .and_then(|_| fs::rename(&fresh, self.folder.join(name)))
            .map_err(|error| format!("{}: {error}", self.folder.join(name).display()))
    }
}
