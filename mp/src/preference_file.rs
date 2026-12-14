// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep the last complete preferences if a write fails.
use std::{
    fs,
    io::{self, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};
pub fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temp = path.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let saved = f.write_all(data).and_then(|_| f.sync_all());
    drop(f);
    let result = saved.and_then(|_| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}
#[cfg(test)]
mod tests {
    #[test]
    fn complete_file_replaces_old_version() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("DUO.ini");
        super::write(&p, b"long previous contents").unwrap();
        super::write(&p, "имя".as_bytes()).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "имя");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
