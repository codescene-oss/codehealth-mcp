//! Serializes and restores process-global state; never falls back to user storage.
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

use crate::test_environment::{Sandbox, STORAGE_VARS};

static ENV_LOCK: Mutex<()> = Mutex::new(());
static ACTIVE_FALLBACK: Mutex<Option<PathBuf>> = Mutex::new(None);
static PROCESS_SANDBOX: OnceLock<Sandbox> = OnceLock::new();

#[must_use = "hold the guard until the test finishes using process environment or config"]
pub(crate) struct TestEnvGuard<'a> {
    previous: Vec<(OsString, OsString)>,
    sandbox: Sandbox,
    _lock: MutexGuard<'a, ()>,
}

fn managed(key: &str) -> bool {
    key.starts_with("CS_") || key == "REQUESTS_CA_BUNDLE" || STORAGE_VARS.contains(&key)
}

fn clear_managed_env() {
    for (key, _) in std::env::vars_os().filter(|(key, _)| managed(&key.to_string_lossy())) {
        std::env::remove_var(key);
    }
}

pub(crate) fn lock() -> TestEnvGuard<'static> {
    let lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let previous = std::env::vars_os()
        .filter(|(key, _)| managed(&key.to_string_lossy()))
        .collect();
    let guard = TestEnvGuard {
        previous,
        sandbox: Sandbox::new(),
        _lock: lock,
    };
    guard.install_environment();
    guard
}

impl TestEnvGuard<'_> {
    fn install_environment(&self) {
        // Unguarded tests may create temp files while this guard is active. Keep
        // shared HOME/cache/temp roots alive for the process, not just this test.
        let shared_environment = PROCESS_SANDBOX.get_or_init(Sandbox::new).environment();
        clear_managed_env();
        *ACTIVE_FALLBACK.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(self.sandbox.path().join("fallback-config"));
        for (key, value) in shared_environment {
            std::env::set_var(key, value);
        }
        std::env::set_var("CS_CONFIG_DIR", self.sandbox.path().join("config"));
        std::env::set_var("CS_DISABLE_VERSION_CHECK", "1");
    }
}

pub(crate) fn config_dir() -> PathBuf {
    let active = ACTIVE_FALLBACK.lock().unwrap_or_else(|e| e.into_inner());
    // Explicit overrides are trusted only inside a registered test sandbox.
    // A late future or unguarded test must never follow restored user paths.
    if active.is_some() {
        if let Ok(directory) = std::env::var("CS_CONFIG_DIR") {
            return PathBuf::from(directory);
        }
    }
    active.clone().unwrap_or_else(|| {
        PROCESS_SANDBOX
            .get_or_init(Sandbox::new)
            .path()
            .join("fallback-config")
    })
}

/// Restores an override on normal return and panic, including an absent value.
#[must_use = "hold the guard until the scoped override is no longer needed"]
pub(crate) struct EnvOverride {
    key: String,
    previous: Option<OsString>,
}

impl EnvOverride {
    pub(crate) fn unset(key: &str) -> Self {
        let guard = Self::capture(key);
        std::env::remove_var(key);
        guard
    }

    pub(crate) fn set(key: &str, value: impl AsRef<OsStr>) -> Self {
        let guard = Self::capture(key);
        std::env::set_var(key, value);
        guard
    }

    fn capture(key: &str) -> Self {
        Self {
            key: key.to_string(),
            previous: std::env::var_os(key),
        }
    }
}

impl Drop for EnvOverride {
    fn drop(&mut self) {
        restore_var(&self.key, self.previous.as_deref());
    }
}

fn restore_var(key: &str, value: Option<&OsStr>) {
    match value {
        Some(value) => std::env::set_var(key, value),
        None => std::env::remove_var(key),
    }
}

impl Drop for TestEnvGuard<'_> {
    fn drop(&mut self) {
        *ACTIVE_FALLBACK.lock().unwrap_or_else(|e| e.into_inner()) = None;
        clear_managed_env();
        for (key, value) in &self.previous {
            restore_var(&key.to_string_lossy(), Some(value));
        }
        if let Some(store) = super::CLIENT_ENV_VARS.get() {
            store.lock().unwrap_or_else(|e| e.into_inner()).clear();
        }
    }
}

#[cfg(test)]
mod tests;
