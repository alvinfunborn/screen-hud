use std::path::PathBuf;

pub fn candidate_plugins_dirs() -> Vec<PathBuf> {
    // A release must not silently discover plugins in arbitrary parent folders.
    let mut dirs = Vec::new();
    if cfg!(debug_assertions) {
        dirs.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../plugins"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.join("plugins"));
        }
    }
    dirs
}
