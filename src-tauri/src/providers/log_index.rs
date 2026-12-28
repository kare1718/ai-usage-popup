//! Process-local append index. No prompts, tokens or paths are written to disk.
use std::{
    collections::{HashMap, HashSet},
    fs::{File, Metadata},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};
use walkdir::WalkDir;

struct Entry<T> {
    modified: SystemTime,
    created: Option<SystemTime>,
    length: u64,
    boundary: u64,
    complete_line: bool,
    data: T,
}
pub(super) struct Index<T>(HashMap<PathBuf, Entry<T>>);
impl<T> Default for Index<T> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

// A growing file can also be a replacement. Check both ends of its old prefix.
fn boundary(file: &mut File, length: u64) -> io::Result<u64> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let mut buf = [0u8; 256];
    let n = length.min(buf.len() as u64) as usize;
    for pos in [0, length - n as u64] {
        file.seek(SeekFrom::Start(pos))?;
        file.read_exact(&mut buf[..n])?;
        buf[..n].hash(&mut h);
    }
    Ok(h.finish())
}

impl<T: Default> Index<T> {
    fn refresh(
        &mut self,
        path: &Path,
        meta: Metadata,
        parse: &mut impl FnMut(&mut T, &str),
    ) -> io::Result<()> {
        let modified = meta.modified()?;
        let created = meta.created().ok();
        let length = meta.len();
        let old = self.0.get(path);
        if old.is_some_and(|e| (e.created, e.modified, e.length) == (created, modified, length)) {
            return Ok(());
        }
        let mut file = File::open(path)?;
        let append = match old {
            Some(e) if e.complete_line && e.created == created && length > e.length => {
                boundary(&mut file, e.length)? == e.boundary
            }
            _ => false,
        };
        let stamp = boundary(&mut file, length)?;
        let offset = if append { old.unwrap().length } else { 0 };
        file.seek(SeekFrom::Start(offset))?;
        let mut input = BufReader::with_capacity(256 * 1024, file.take(length - offset));
        // Drop the entry on read failure. The next scan then starts from zero.
        let mut data = if append {
            self.0.remove(path).unwrap().data
        } else {
            T::default()
        };
        let mut line = Vec::new();
        let mut consumed = offset;
        let mut complete_line = true;
        loop {
            line.clear();
            let n = input.read_until(b'\n', &mut line)?;
            if n == 0 {
                break;
            }
            consumed += n as u64;
            complete_line = line.ends_with(b"\n");
            if let Ok(text) = std::str::from_utf8(&line) {
                parse(&mut data, text)
            }
        }
        if consumed == length {
            self.0.insert(
                path.to_owned(),
                Entry {
                    length,
                    created,
                    modified,
                    complete_line,
                    boundary: stamp,
                    data,
                },
            );
        }
        Ok(())
    }

    pub(super) fn scan(
        &mut self,
        roots: &[PathBuf],
        mut parse: impl FnMut(&mut T, &str),
    ) -> impl Iterator<Item = &T> {
        let since = SystemTime::now() - Duration::from_secs(31 * 86400);
        let mut present = HashSet::new();
        for root in roots {
            for entry in WalkDir::new(root)
                .follow_links(false)
                .into_iter()
                .filter_map(Result::ok)
            {
                let path = entry.path();
                if !entry.file_type().is_file() || path.extension().is_none_or(|x| x != "jsonl") {
                    continue;
                }
                let Ok(meta) = entry.metadata() else { continue };
                if meta.modified().is_ok_and(|m| m < since) {
                    continue;
                }
                if present.insert(path.to_owned()) {
                    let _ = self.refresh(path, meta, &mut parse);
                }
            }
        }
        self.0.retain(|p, _| present.contains(p));
        self.0.values().map(|e| &e.data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn incremental_nested_append_replace_partial_and_delete() {
        let root = std::env::temp_dir().join(format!(
            "office-index-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        let dir = root.join("a/b/c/d/e/f");
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("x.jsonl");
        let mut index = Index::<u64>::default();
        let mut read = || {
            let mut n = 0;
            let total: u64 = index
                .scan(std::slice::from_ref(&root), |sum, line| {
                    n += 1;
                    *sum += line.trim().parse::<u64>().unwrap_or_default()
                })
                .sum();
            (total, n)
        };
        std::fs::write(&f, "1\n2\n").unwrap();
        assert_eq!(read(), (3, 2));
        assert_eq!(read(), (3, 0));
        std::fs::OpenOptions::new()
            .append(true)
            .open(&f)
            .unwrap()
            .write_all(b"3\n")
            .unwrap();
        assert_eq!(read(), (6, 1));
        std::fs::write(&f, "7\n8\n9\n1").unwrap();
        assert_eq!(read(), (25, 4));
        std::fs::OpenOptions::new()
            .append(true)
            .open(&f)
            .unwrap()
            .write_all(b"2\n")
            .unwrap();
        assert_eq!(read(), (36, 4));
        std::fs::write(&f, "4\n").unwrap();
        assert_eq!(read(), (4, 1));
        std::fs::remove_file(f).unwrap();
        assert_eq!(read(), (0, 0));
        std::fs::remove_dir_all(root).unwrap();
    }
}
