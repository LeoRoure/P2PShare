//! Messages échangés sur le flux QUIC (longueur sur 4 octets puis JSON).

use std::io;

use iroh::endpoint::{Connection, ConnectionError, RecvStream, SendStream, VarInt};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::files::{FileEntry, invalid};

pub const ALPN: &[u8] = b"p2pshare/3";
pub const CHUNK: usize = 256 * 1024;
const MAX_MESSAGE: usize = 24 * 1024 * 1024;

/// Codes de fermeture : ils portent l'annulation, la pause et le refus.
pub const DONE: u32 = 0;
pub const CANCEL: u32 = 1;
pub const PAUSE: u32 = 2;
pub const REJECT: u32 = 3;
pub const BUSY: u32 = 4;
pub const ERROR: u32 = 5;

#[derive(Serialize, Deserialize)]
pub struct Hello {
    pub name: String,
    pub proof: [u8; 32],
}

#[derive(Serialize, Deserialize)]
pub struct Manifest {
    pub sender: String,
    pub files: Vec<FileEntry>,
    /// Texte ou lien envoyé à la place de fichiers.
    #[serde(default)]
    pub text: Option<String>,
    /// Appairage : identité durable de l'expéditeur.
    #[serde(default)]
    pub pair: Option<String>,
}

/// Octets déjà reçus pour chaque fichier.
#[derive(Serialize, Deserialize)]
pub struct Request {
    pub offsets: Vec<u64>,
    /// Appairage : identité durable du destinataire.
    #[serde(default)]
    pub device: Option<String>,
}

pub fn close(conn: &Connection, code: u32) {
    conn.close(VarInt::from_u32(code), b"");
}

/// Code envoyé par l'autre côté, s'il a fermé volontairement.
pub fn peer_code(conn: &Connection) -> Option<u32> {
    match conn.close_reason() {
        Some(ConnectionError::ApplicationClosed(c)) => {
            Some(u64::from(c.error_code).try_into().unwrap_or(ERROR))
        }
        _ => None,
    }
}

pub async fn write<T: Serialize>(send: &mut SendStream, message: &T) -> io::Result<()> {
    let json = serde_json::to_vec(message)?;
    if json.len() > MAX_MESSAGE {
        return Err(invalid("trop de fichiers"));
    }
    send.write_all(&(json.len() as u32).to_be_bytes())
        .await
        .map_err(io::Error::other)?;
    send.write_all(&json).await.map_err(io::Error::other)
}

pub async fn read<T: DeserializeOwned>(recv: &mut RecvStream, max: usize) -> io::Result<T> {
    let mut len = [0u8; 4];
    recv.read_exact(&mut len).await.map_err(io::Error::other)?;
    let len = u32::from_be_bytes(len) as usize;
    if len > max.min(MAX_MESSAGE) {
        return Err(invalid("message trop grand"));
    }
    // Le tampon grandit avec les données reçues, pas avec la longueur annoncée.
    let mut json = Vec::new();
    let mut chunk = vec![0u8; CHUNK.min(len.max(1))];
    while json.len() < len {
        let want = chunk.len().min(len - json.len());
        match recv.read(&mut chunk[..want]).await.map_err(io::Error::other)? {
            Some(n) => json.extend_from_slice(&chunk[..n]),
            None => return Err(io::ErrorKind::UnexpectedEof.into()),
        }
    }
    Ok(serde_json::from_slice(&json)?)
}
