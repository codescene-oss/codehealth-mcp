//! A fake CLI that records its selected profile and accesses only that profile.
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub struct RecordingCli {
    directory: tempfile::TempDir,
}

impl RecordingCli {
    pub fn new() -> Self {
        let fixture = Self {
            directory: tempfile::tempdir().expect("create recording CLI fixture"),
        };
        std::fs::write(
            fixture.path(),
            r#"#!/bin/sh
observed=missing
if [ -f "$CODESCENE_HOME/profile-sentinel" ]; then
    IFS= read -r observed < "$CODESCENE_HOME/profile-sentinel"
fi
printf '%s\n' "$*" "$CODESCENE_HOME" "$observed" "$HOME" "$CS_CONFIG_DIR" > "$0.report"
printf '%s\n' sandbox-only > "$CODESCENE_HOME/profile-write"
"#,
        )
        .expect("write recording CLI");
        std::fs::set_permissions(fixture.path(), std::fs::Permissions::from_mode(0o700))
            .expect("make recording CLI executable");
        fixture
    }

    pub fn path(&self) -> PathBuf {
        self.directory.path().join("recording-cli")
    }

    pub fn report(&self) -> Vec<String> {
        std::fs::read_to_string(self.directory.path().join("recording-cli.report"))
            .expect("read recording CLI report")
            .lines()
            .map(str::to_string)
            .collect()
    }

    pub fn profile_write_path(home: &Path) -> PathBuf {
        home.join("profile-write")
    }
}
