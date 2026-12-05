//! Bounded reads and same-directory replacement for a trusted checkout.
use rs_mmap::{ReadOnlyFile, ReadOnlyMmap};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
};

pub(super) fn snapshot(
    path: &Path,
    limit: usize,
) -> Result<ReadOnlyMmap, Box<dyn std::error::Error>> {
    let file = File::open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() > limit as u64 {
        return Err(format!(
            "{} must be a regular file of at most {limit} bytes",
            path.display()
        )
        .into());
    }
    // Limit the exact window on the same opened file even if the path is
    // replaced or the file grows between the metadata check and read.
    let reader = ReadOnlyFile::new(file.try_clone()?)?.max_snapshot(limit);
    let view = reader.view(0, usize::try_from(meta.len())?)?;
    if file.metadata()?.len() != meta.len() {
        return Err("file changed size during snapshot".into());
    }
    Ok(view.into_read_only())
}

pub(super) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    replace_with(path, |file| file.write_all(bytes))
}

fn replace_with(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    // Never open an existing temporary file, including one left by an
    // interrupted build. Rename only after writing, syncing and closing.
    for attempt in 0..128 {
        let temp = path.with_file_name(format!(".stopwords.{}.{attempt}.tmp", std::process::id()));
        let mut file = match File::create_new(&temp) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let result = write(&mut file).and_then(|()| file.sync_all());
        drop(file);
        let result = result.and_then(|()| fs::rename(&temp, path));
        if result.is_err() {
            // Only this invocation's exclusively created file belongs to us.
            fs::remove_file(&temp)?;
        }
        return result;
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "no free stopword temporary filename",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn in_dir(name: &str, test: impl FnOnce(&Path)) {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "rs-ar-sum-{name}-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        test(&path);
        // Each test removes its fixtures. A leaked temporary file fails the test.
        fs::remove_dir(path).unwrap();
    }

    #[test]
    fn snapshots_enforce_the_limit_before_reading() {
        in_dir("size", |dir| {
            let path = dir.join("input");
            fs::write(&path, b"abcd").unwrap();
            assert_eq!(snapshot(&path, 4).unwrap().as_slice(), b"abcd");
            assert!(
                snapshot(&path, 3)
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("at most 3 bytes")
            );
            assert!(snapshot(dir, 4).is_err());
            fs::remove_file(path).unwrap();
        });
    }

    #[test]
    fn failed_writes_preserve_the_pack_and_success_replaces_it() {
        in_dir("write", |dir| {
            let path = dir.join("pack");
            let collision = dir.join(format!(".stopwords.{}.0.tmp", std::process::id()));
            fs::write(&collision, b"other writer").unwrap();
            replace(&path, b"old").unwrap();
            let err = replace_with(&path, |file| {
                file.write_all(b"partial")?;
                assert_eq!(fs::read(&path)?, b"old");
                Err(io::Error::other("interrupted"))
            })
            .unwrap_err();
            assert_eq!(err.to_string(), "interrupted");
            assert_eq!(fs::read(&path).unwrap(), b"old");
            replace(&path, b"new").unwrap();
            assert_eq!(fs::read(&path).unwrap(), b"new");
            assert_eq!(fs::read(&collision).unwrap(), b"other writer");
            fs::remove_file(path).unwrap();
            fs::remove_file(collision).unwrap();
        });
    }

    #[test]
    fn failed_rename_cleans_up_only_the_temporary_file() {
        in_dir("rename", |dir| {
            let path = dir.join("directory");
            fs::create_dir(&path).unwrap();
            assert!(replace(&path, b"payload").is_err());
            fs::remove_dir(path).unwrap();
        });
    }
}
