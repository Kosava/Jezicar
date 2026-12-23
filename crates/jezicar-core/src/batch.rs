//! Čitanje, konverzija i snimanje fajlova. Original se nikad ne prepisuje.

use crate::{encoding, engine::Stats, settings::Settings, storage, Document, Encoding, Engine};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Report {
    pub target: PathBuf,
    pub encoding: Encoding,
    /// Tekst nije stao u traženi enkoding, pa je snimljen kao UTF-8.
    pub fell_back: bool,
    pub stats: Stats,
}

/// Priprema bajtove za snimanje po pravilima iz podešavanja.
pub fn encode_for_saving(text: &str, original: Encoding, s: &Settings) -> Result<(Vec<u8>, Encoding, bool), String> {
    let wanted = s.output_encoding.unwrap_or(original);
    match encoding::encode(text, wanted) {
        Ok(bytes) => Ok((bytes, wanted, false)),
        Err(_) if s.fallback_utf8 => {
            Ok((encoding::encode(text, Encoding::Utf8).map_err(|e| e.to_string())?, Encoding::Utf8, true))
        }
        Err(e) => Err(e.to_string()),
    }
}

/// Slobodno ime u izlaznom folderu: `film.srt`, pa `film_konvertovano.srt`, pa `film_konvertovano_2.srt`.
pub fn target_path(source: &Path, out_dir: Option<&Path>, suffix: &str) -> PathBuf {
    let dir = out_dir.or(source.parent()).unwrap_or(Path::new("."));
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    let ext = source.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let suffix = if suffix.trim().is_empty() || suffix.contains(['/', '\\']) { "_konvertovano" } else { suffix };
    let same = dir.join(format!("{stem}{ext}"));
    if out_dir.is_some() && !same.exists() {
        return same;
    }
    let mut n = 1;
    loop {
        let extra = if n == 1 { String::new() } else { format!("_{n}") };
        let p = dir.join(format!("{stem}{suffix}{extra}{ext}"));
        if !p.exists() {
            return p;
        }
        n += 1;
    }
}

pub fn convert_file(engine: &Engine, settings: &Settings, source: &Path, out_dir: Option<&Path>) -> Result<Report, String> {
    let doc = Document::read(source, None).map_err(|e| e.to_string())?;
    let out = engine.run(&doc.text, engine.format_of(source), &settings.active_steps())?;
    let (bytes, encoding, fell_back) = encode_for_saving(&out.text, doc.encoding, settings)?;
    let target = target_path(source, out_dir, &settings.batch_suffix);
    storage::write_atomic(&target, &bytes).map_err(|e| e.to_string())?;
    Ok(Report { target, encoding, fell_back, stats: out.stats })
}
