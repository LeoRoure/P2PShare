//! Préparation des fichiers à envoyer et validation des chemins reçus.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

pub const MAX_FILES: usize = 100_000;
/// 1 Po : au-delà, la liste est forcément fausse, et les calculs de taille pourraient déborder.
const MAX_TOTAL: u64 = 1 << 50;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct FileEntry {
    /// Chemin relatif, séparé par des `/`.
    pub path: String,
    pub size: u64,
    /// Date de modification (secondes) : un fichier modifié n'est pas repris.
    pub modified: u64,
}

/// Développe la sélection (fichiers et dossiers) en une liste de fichiers.
pub fn collect(paths: &[PathBuf]) -> io::Result<Vec<(PathBuf, FileEntry)>> {
    let mut out = Vec::new();
    for path in paths {
        let name = path
            .file_name()
            .ok_or_else(|| invalid("impossible d'envoyer un disque entier"))?
            .to_string_lossy()
            .into_owned();
        walk(path, name, &mut out)?;
    }
    if out.is_empty() {
        return Err(invalid("aucun fichier à envoyer"));
    }
    out.sort_by(|a, b| a.1.path.cmp(&b.1.path));
    let entries: Vec<FileEntry> = out.iter().map(|(_, e)| e.clone()).collect();
    validate(&entries)?;
    Ok(out)
}

fn walk(path: &Path, rel: String, out: &mut Vec<(PathBuf, FileEntry)>) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    // Les liens sont ignorés : ils pourraient sortir du dossier choisi.
    if meta.is_symlink() {
        return Ok(());
    }
    if meta.is_dir() {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let child = format!("{rel}/{}", entry.file_name().to_string_lossy());
            walk(&entry.path(), child, out)?;
        }
    } else {
        if out.len() >= MAX_FILES {
            return Err(invalid("trop de fichiers"));
        }
        out.push((
            path.to_path_buf(),
            FileEntry {
                path: rel,
                size: meta.len(),
                modified: meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs()),
            },
        ));
    }
    Ok(())
}

/// Identifie un ensemble de fichiers, pour reprendre un transfert même après redémarrage.
pub fn content_id(files: &[FileEntry]) -> String {
    let mut hasher = blake3::Hasher::new();
    for f in files {
        hasher.update(f.path.as_bytes());
        hasher.update(&[0]);
        hasher.update(&f.size.to_le_bytes());
        hasher.update(&f.modified.to_le_bytes());
    }
    hasher.finalize().to_hex()[..32].to_string()
}

/// Vérifie une liste reçue et renvoie sa taille totale.
pub fn validate(files: &[FileEntry]) -> io::Result<u64> {
    if files.is_empty() || files.len() > MAX_FILES {
        return Err(invalid("liste de fichiers invalide"));
    }
    let mut seen = HashSet::new();
    let mut total = 0u64;
    for f in files {
        safe_components(&f.path)?;
        if !seen.insert(f.path.to_lowercase()) {
            return Err(invalid("deux fichiers portent le même nom"));
        }
        total = total
            .checked_add(f.size)
            .filter(|t| *t <= MAX_TOTAL)
            .ok_or_else(|| invalid("liste de fichiers invalide"))?;
    }
    Ok(total)
}

pub fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.to_string())
}

/// Découpe un chemin reçu en composants sûrs sous Windows, ou le refuse.
pub fn safe_components(path: &str) -> io::Result<Vec<&str>> {
    let parts: Vec<&str> = path.split(['/', '\\']).collect();
    if parts.len() > 64 || !parts.iter().all(|p| safe_name(p)) {
        return Err(invalid("chemin de fichier refusé"));
    }
    Ok(parts)
}

/// Caractères qui inversent l’affichage : un « .exe » peut alors se lire « .jpg ».
fn reorders(c: char) -> bool {
    matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Nom d'appareil venu d'autrui, rendu affichable.
pub fn clean_name(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_control() && !reorders(*c))
        .take(40)
        .collect()
}

fn safe_name(name: &str) -> bool {
    if name.is_empty() || name.encode_utf16().count() > 240 {
        return false;
    }
    // Couvre aussi "." et "..". La zone d'attente ne peut pas être visée.
    if name.ends_with(['.', ' ']) || name.eq_ignore_ascii_case(".p2pshare-partial") {
        return false;
    }
    if name.chars().any(|c| c.is_control() || reorders(c) || "<>:\"|?*".contains(c)) {
        return false;
    }
    let stem = name.split('.').next().unwrap_or("").trim_end().to_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return false;
    }
    for prefix in ["COM", "LPT"] {
        if let Some(rest) = stem.strip_prefix(prefix)
            && rest.chars().count() == 1
            && "0123456789¹²³".contains(rest)
        {
            return false;
        }
    }
    true
}

/// Renvoie `dir/name`, ou `dir/name (n).ext` si le nom est déjà pris.
pub fn free_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if fs::symlink_metadata(&first).is_err() {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    };
    (1..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| fs::symlink_metadata(p).is_err())
        .expect("suite infinie")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_absurd_sizes() {
        let file = |path: &str, size| FileEntry {
            path: path.into(),
            size,
            modified: 0,
        };
        assert!(validate(&[file("a", 40), file("b", u64::MAX - 63)]).is_err());
        assert!(validate(&[file("a", MAX_TOTAL)]).is_ok());
    }

    #[test]
    fn refuses_dangerous_paths() {
        for bad in [
            "..",
            "../a",
            "a/../../b",
            "a\\..\\b",
            "/etc/passwd",
            "C:/Windows/a",
            "a//b",
            "nul",
            "dir/COM1.txt",
            "a.",
            "a ",
            "a:flux",
            "photo\u{202E}gpj.exe",
            ".p2pshare-partial/x",
            "",
        ] {
            assert!(safe_components(bad).is_err(), "{bad:?} aurait dû être refusé");
        }
        for good in ["a.txt", "Photos/été 2026/img (1).jpg", ".gitignore", "com10"] {
            assert!(safe_components(good).is_ok(), "{good:?} aurait dû passer");
        }
    }
}
