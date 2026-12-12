//! Explicit personal vocabulary is separate from word-free review metadata.
use spritz_core::{nearby::valid_pair, telemetry::default_telemetry_path};
use std::{collections::HashMap, fs, io, io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf};

pub struct Spellings {
    path: PathBuf,
    pub entries: HashMap<String, String>,
}

impl Default for Spellings {
    fn default() -> Self {
        let path = default_telemetry_path().with_file_name("dictation-spellings.json");
        let mut store = Self {
            path,
            entries: HashMap::new(),
        };
        store.entries = store.read().unwrap_or_default();
        store
    }
}

impl Spellings {
    fn read(&self) -> io::Result<HashMap<String, String>> {
        if !self.path.is_absolute() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        match fs::symlink_metadata(&self.path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(HashMap::new()),
            Err(e) => return Err(e),
            Ok(m) if !m.is_file() || m.len() > 65536 => {
                return Err(io::ErrorKind::InvalidData.into())
            }
            _ => (),
        }
        let entries: HashMap<String, String> = serde_json::from_slice(&fs::read(&self.path)?)?;
        if entries.len() > 128 || entries.iter().any(|(a, b)| !valid_pair(a, b)) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(entries)
    }

    pub fn clear(&mut self) -> io::Result<()> {
        if !self.path.is_absolute() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        match fs::remove_file(&self.path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => self.entries.clear(),
        }
        Ok(())
    }

    pub fn add(&mut self, pair: (String, String)) -> io::Result<()> {
        let mut next = self.read()?;
        let (key, value) = pair;
        if !valid_pair(&key, &value) || next.get(&key).is_some_and(|x| x != &value) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        next.insert(key, value);
        if next.len() > 128 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        fs::create_dir_all(self.path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        let tmp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        let outcome = (|| -> io::Result<()> {
            file.write_all(&serde_json::to_vec(&next)?)?;
            file.sync_all()?;
            fs::rename(&tmp, &self.path)
        })();
        if outcome.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        outcome?;
        self.entries = next;
        Ok(())
    }
}

#[test]
fn only_selected_words_are_saved() {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::temp_dir().join(format!("spritz-spelling-{}.json", std::process::id()));
    let mut store = Spellings {
        path,
        entries: HashMap::new(),
    };
    store.add(("sprint".into(), "Spritz".into())).unwrap();
    assert!(store.add(("sprint".into(), "Surprise".into())).is_err());
    assert_eq!(store.read().unwrap()["sprint"], "Spritz");
    assert_eq!(
        fs::metadata(&store.path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    fs::write(&store.path, "bad").unwrap();
    assert!(store.add(("sprint".into(), "Spritz".into())).is_err());
    assert_eq!(fs::read_to_string(&store.path).unwrap(), "bad");
    store.clear().unwrap();
    assert!(store.read().unwrap().is_empty() && store.entries.is_empty());
}
