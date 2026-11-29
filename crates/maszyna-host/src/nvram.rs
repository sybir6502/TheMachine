//! Pamięć ustawień Maszyny w pliku (64 bajty), np. `dyski/maszyna.nvram`.

use maszyna_core::Nvram;
use std::path::{Path, PathBuf};

/// Pamięć ustawień związana z plikiem.
pub struct NvramFile {
    pub path: PathBuf,
}

impl NvramFile {
    /// Wczytuje plik do `nv`. Brak pliku = pusta pamięć (sieć wyłączona).
    /// Uszkodzony plik również daje pustą pamięć; zwracane jest wtedy ostrzeżenie.
    pub fn load(path: &Path, nv: &mut Nvram) -> (NvramFile, Option<String>) {
        let warn = match std::fs::read(path) {
            Ok(b) if nv.load(&b) => None,
            Ok(_) => Some(format!("{}: niepoprawna zawartość, użyto pustej pamięci ustawień", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                nv.load(&[]);
                None
            }
            Err(e) => {
                nv.load(&[]);
                Some(format!("{}: {e}", path.display()))
            }
        };
        (NvramFile { path: path.to_path_buf() }, warn)
    }

    /// Zapisuje, jeśli zawartość się zmieniła.
    pub fn sync(&self, nv: &mut Nvram) -> std::io::Result<()> {
        if nv.take_dirty() {
            if let Some(dir) = self.path.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir)?;
            }
            let tmp = self.path.with_extension("nvram.tmp");
            std::fs::write(&tmp, nv.bytes())?;
            std::fs::rename(&tmp, &self.path)?;
        }
        Ok(())
    }
}

/// Opis ustawień sieci do komunikatu startowego.
pub fn describe(nv: &Nvram) -> String {
    match nv.station() {
        0 => "sieć wyłączona".into(),
        n => format!("stacja {n}, sieć {}", String::from_utf8_lossy(nv.net_name())),
    }
}
