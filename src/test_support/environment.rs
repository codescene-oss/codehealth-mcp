//! Filesystem boundaries shared by unit-test guards and E2E child processes.
use std::collections::HashMap;
use std::path::Path;

pub const STORAGE_VARS: &[&str] = &[
    "HOME",
    "USERPROFILE",
    "XDG_CONFIG_HOME",
    "XDG_CACHE_HOME",
    "XDG_DATA_HOME",
    "CS_CONFIG_DIR",
    "CODESCENE_HOME",
    "APPDATA",
    "LOCALAPPDATA",
    "TMPDIR",
    "TMP",
    "TEMP",
];

#[cfg(unix)]
#[path = "recording_cli.rs"]
pub mod recording_cli;

pub struct Sandbox {
    directory: tempfile::TempDir,
}

impl Sandbox {
    pub fn new() -> Self {
        Self {
            directory: tempfile::tempdir().expect("create test sandbox"),
        }
    }

    pub fn path(&self) -> &Path {
        self.directory.path()
    }

    pub fn environment(&self) -> HashMap<String, String> {
        storage_environment(self.path())
    }
}

pub fn storage_environment(root: &Path) -> HashMap<String, String> {
    STORAGE_VARS
        .iter()
        .map(|key| {
            let path = root.join(key.to_ascii_lowercase());
            std::fs::create_dir_all(&path).expect("create sandbox storage directory");
            (
                (*key).to_string(),
                path.to_str().expect("UTF-8 sandbox path").to_string(),
            )
        })
        .collect()
}
