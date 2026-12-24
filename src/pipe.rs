//! Disque et empreintes sur un fil dédié, réseau en asynchrone : les deux avancent ensemble.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::sync::mpsc::{Receiver, Sender};

use crate::files::invalid;
use crate::wire::CHUNK;

/// Nombre de blocs en avance d'un côté sur l'autre.
pub const DEPTH: usize = 16;
const HASH: usize = 32;

/// Un fichier à lire ou à écrire, à partir de `offset`.
pub struct Job {
    pub path: PathBuf,
    pub size: u64,
    pub offset: u64,
}

/// Octets attendus sur le flux : le reste de chaque fichier, puis son empreinte.
pub fn stream_len(jobs: &[Job]) -> u64 {
    jobs.iter().map(|j| j.size - j.offset + HASH as u64).sum()
}

fn hash_prefix(
    file: &mut File,
    mut len: u64,
    hasher: &mut blake3::Hasher,
    buf: &mut [u8],
) -> io::Result<()> {
    while len > 0 {
        let want = len.min(buf.len() as u64) as usize;
        file.read_exact(&mut buf[..want])?;
        hasher.update(&buf[..want]);
        len -= want as u64;
    }
    Ok(())
}

/// Bloc prêt à envoyer, avec le nombre d'octets de fichier qu'il contient.
pub type Block = (Vec<u8>, u64);

/// Regroupe les petits fichiers dans des blocs pleins.
struct Packer {
    out: Sender<Block>,
    buf: Vec<u8>,
    data: u64,
}

impl Packer {
    fn flush(&mut self) -> bool {
        if self.buf.is_empty() {
            return true;
        }
        let block = std::mem::replace(&mut self.buf, Vec::with_capacity(CHUNK));
        self.out
            .blocking_send((block, std::mem::take(&mut self.data)))
            .is_ok()
    }
}

/// Lit les fichiers. S'arrête sans erreur si le réseau n'écoute plus.
pub fn read_files(jobs: Vec<Job>, out: Sender<Block>) -> io::Result<()> {
    let mut packer = Packer {
        out,
        buf: Vec::with_capacity(CHUNK),
        data: 0,
    };
    let mut scratch = vec![0u8; CHUNK];
    for job in jobs {
        let mut file = File::open(&job.path)?;
        let mut hasher = blake3::Hasher::new();
        // La partie déjà reçue est relue pour l'empreinte du fichier entier.
        hash_prefix(&mut file, job.offset, &mut hasher, &mut scratch).map_err(changed)?;
        let mut left = job.size - job.offset;
        while left > 0 {
            let start = packer.buf.len();
            let want = left.min((CHUNK - start) as u64) as usize;
            packer.buf.resize(start + want, 0);
            file.read_exact(&mut packer.buf[start..]).map_err(changed)?;
            hasher.update(&packer.buf[start..]);
            packer.data += want as u64;
            left -= want as u64;
            if packer.buf.len() == CHUNK && !packer.flush() {
                return Ok(());
            }
        }
        if packer.buf.len() + HASH > CHUNK && !packer.flush() {
            return Ok(());
        }
        packer.buf.extend_from_slice(hasher.finalize().as_bytes());
    }
    packer.flush();
    Ok(())
}

fn changed(e: io::Error) -> io::Error {
    if e.kind() == io::ErrorKind::UnexpectedEof {
        invalid("un fichier a changé pendant l'envoi")
    } else {
        e
    }
}

/// Lecture continue des blocs reçus du réseau.
struct Blocks {
    rx: Receiver<Vec<u8>>,
    block: Vec<u8>,
    pos: usize,
}

impl Read for Blocks {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        while self.pos == self.block.len() {
            match self.rx.blocking_recv() {
                Some(block) => (self.block, self.pos) = (block, 0),
                None => return Ok(0),
            }
        }
        let n = out.len().min(self.block.len() - self.pos);
        out[..n].copy_from_slice(&self.block[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

/// Écrit et vérifie les fichiers. Renvoie vrai seulement si tous sont complets et vérifiés.
/// Si le flux s'arrête avant, ce qui est arrivé reste sur le disque pour la reprise.
pub fn write_files(
    jobs: Vec<Job>,
    rx: Receiver<Vec<u8>>,
    done: Arc<AtomicU64>,
) -> io::Result<bool> {
    let mut blocks = Blocks {
        rx,
        block: Vec::new(),
        pos: 0,
    };
    let mut buf = vec![0u8; CHUNK];
    let mut created = PathBuf::new();
    for job in &jobs {
        if let Some(parent) = job.path.parent()
            && parent != created
        {
            fs::create_dir_all(parent)?;
            created = parent.to_path_buf();
        }
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(job.offset == 0)
            .open(&job.path)?;
        let mut hasher = blake3::Hasher::new();
        hash_prefix(&mut file, job.offset, &mut hasher, &mut buf)?;
        file.seek(SeekFrom::Start(job.offset))?;
        let mut left = job.size - job.offset;
        while left > 0 {
            let want = left.min(buf.len() as u64) as usize;
            let n = blocks.read(&mut buf[..want])?;
            if n == 0 {
                return Ok(false);
            }
            file.write_all(&buf[..n])?;
            hasher.update(&buf[..n]);
            left -= n as u64;
            done.fetch_add(n as u64, Ordering::Relaxed);
        }
        let mut expected = [0u8; HASH];
        match blocks.read_exact(&mut expected) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(false),
            Err(e) => return Err(e),
        }
        if hasher.finalize().as_bytes() != &expected {
            drop(file);
            let _ = fs::remove_file(&job.path);
            return Err(invalid(
                "un fichier est arrivé corrompu : relancez la réception",
            ));
        }
    }
    mark_untrusted(&jobs);
    Ok(true)
}

/// Windows avertit avant de lancer un fichier marqué comme venant d'Internet.
/// Sans effet sur les disques qui ne gèrent pas ces marques (FAT32, exFAT).
/// En parallèle : l'antivirus examine chaque marque, ce qui est lent pour des milliers
/// de petits fichiers.
fn mark_untrusted(jobs: &[Job]) {
    if !cfg!(windows) || jobs.is_empty() {
        return;
    }
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    std::thread::scope(|scope| {
        for part in jobs.chunks(jobs.len().div_ceil(threads)) {
            scope.spawn(move || {
                for job in part {
                    let mut stream = job.path.as_os_str().to_owned();
                    stream.push(":Zone.Identifier");
                    let _ = fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n");
                }
            });
        }
    });
}
