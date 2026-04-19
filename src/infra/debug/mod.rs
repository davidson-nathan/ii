use crate::config::Config;
use once_cell::sync::OnceCell;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Default)]
struct DebugState {
    enabled: bool,
    path: Option<PathBuf>,
    file: Option<File>,
}

static DEBUG_STATE: OnceCell<Mutex<DebugState>> = OnceCell::new();

fn state() -> &'static Mutex<DebugState> {
    DEBUG_STATE.get_or_init(|| Mutex::new(DebugState::default()))
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

pub fn init(config: &Config, enabled: bool, custom_path: Option<&str>) -> Option<PathBuf> {
    let mut state = state().lock().ok()?;
    state.enabled = false;
    state.path = None;
    state.file = None;

    if !enabled {
        return None;
    }

    let path = if let Some(custom) = custom_path {
        PathBuf::from(custom)
    } else {
        config
            .cache_dir
            .join("debug")
            .join(format!("ii-debug-{}.log", now_millis()))
    };

    if let Some(parent) = path.parent() {
        if let Err(e) = fs::create_dir_all(parent) {
            eprintln!(
                "warning: failed to create debug log directory '{}': {}",
                parent.display(),
                e
            );
            return None;
        }
    }

    let file = match fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&path)
    {
        Ok(file) => file,
        Err(e) => {
            eprintln!(
                "warning: failed to create debug log file '{}': {}",
                path.display(),
                e
            );
            return None;
        }
    };

    state.enabled = true;
    state.path = Some(path.clone());
    state.file = Some(file);
    if let Some(file) = state.file.as_mut() {
        let _ = writeln!(file, "[{}] [debug] initialized", now_millis());
    }

    Some(path)
}

pub fn is_enabled() -> bool {
    state().lock().map(|s| s.enabled).unwrap_or(false)
}

pub fn log_path() -> Option<PathBuf> {
    state().lock().ok().and_then(|s| s.path.clone())
}

pub fn log(component: &str, message: &str) {
    let mut state = match state().lock() {
        Ok(guard) => guard,
        Err(_) => return,
    };
    if !state.enabled {
        return;
    }
    if let Some(file) = state.file.as_mut() {
        let _ = writeln!(file, "[{}] [{}] {}", now_millis(), component, message);
    }
}

pub fn log_path_value(component: &str, label: &str, value: &Path) {
    log(component, &format!("{}={}", label, value.display()));
}
