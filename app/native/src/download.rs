//! Save a downloaded file into the first writable folder of a candidate list (phone Downloads first).
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Write `bytes` as `name` into the first candidate folder that works; returns the full path.
pub fn save_first(dirs: &[PathBuf], name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    let safe = Path::new(name)
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "bad file name"))?;
    let mut last = io::Error::new(io::ErrorKind::NotFound, "no folder");
    for d in dirs {
        let p = d.join(safe);
        match fs::create_dir_all(d).and_then(|()| fs::write(&p, bytes)) {
            Ok(()) => return Ok(p),
            Err(e) => last = e,
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn falls_back_and_strips_path() {
        let base = std::env::temp_dir().join(format!("wy-dl-{}", std::process::id()));
        let blocker = base.join("file");
        fs::create_dir_all(&base).unwrap();
        fs::write(&blocker, b"x").unwrap();
        // first candidate is under a plain file (cannot be created), second works
        let dirs = [blocker.join("sub"), base.join("ok")];
        let p = save_first(&dirs, "../evil/a.zip", b"zip").unwrap();
        assert_eq!(p, base.join("ok").join("a.zip"));
        assert_eq!(fs::read(&p).unwrap(), b"zip");
        assert!(save_first(&[blocker.join("n")], "a.zip", b"z").is_err());
        let _ = fs::remove_dir_all(&base);
    }
}
