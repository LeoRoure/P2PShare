//! Code de partage temporaire : il suffit à retrouver l'expéditeur, sans serveur à nous.
//!
//! La clé d'identité du partage est dérivée du code. Le destinataire qui connaît le code
//! calcule la même clé publique et se connecte à elle.

use iroh::{EndpointId, SecretKey};

/// Alphabet Crockford : ni I, ni L, ni O, ni U.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const LEN: usize = 10;

fn format(chars: &str) -> String {
    format!("{}-{}", &chars[..5], &chars[5..])
}

/// 10 caractères, soit 50 bits d'aléa.
pub fn generate() -> std::io::Result<String> {
    let mut bytes = [0u8; LEN];
    getrandom::fill(&mut bytes).map_err(|e| std::io::Error::other(e.to_string()))?;
    let chars: String = bytes.iter().map(|b| ALPHABET[(b % 32) as usize] as char).collect();
    Ok(format(&chars))
}

/// Accepte les minuscules, les espaces, les tirets et les confusions O/0, I/1.
pub fn normalize(input: &str) -> Option<String> {
    let mut chars = String::new();
    for c in input.chars().filter(|c| !c.is_whitespace() && *c != '-') {
        let c = match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        if !c.is_ascii() || !ALPHABET.contains(&(c as u8)) {
            return None;
        }
        chars.push(c);
    }
    (chars.len() == LEN).then(|| format(&chars))
}

/// Préfixe des liens qui ouvrent l'application.
pub const LINK: &str = "p2pshare://";

/// Code contenu dans un lien. Rien d'autre qu'un code n'est accepté.
pub fn from_link(link: &str) -> Option<String> {
    normalize(link.strip_prefix(LINK)?.trim_end_matches('/'))
}

pub struct Keys {
    /// Identité du partage.
    pub secret: SecretKey,
    proof: [u8; 32],
}

impl Keys {
    /// Preuve que le destinataire connaît le code. L'identifiant du partage seul ne
    /// suffit pas : il est visible sur le réseau. Liée aux deux identités, déjà vérifiées
    /// par le chiffrement, elle ne peut pas être rejouée par un tiers.
    pub fn proof(&self, sender: EndpointId, receiver: EndpointId) -> blake3::Hash {
        let mut data = [0u8; 64];
        data[..32].copy_from_slice(sender.as_bytes());
        data[32..].copy_from_slice(receiver.as_bytes());
        blake3::keyed_hash(&self.proof, &data)
    }
}

/// Dérivation volontairement lente, pour rendre la recherche d'un code très coûteuse.
pub fn derive(code: &str) -> std::io::Result<Keys> {
    let mut key = [0u8; 32];
    argon2::Argon2::default()
        .hash_password_into(code.as_bytes(), b"p2pshare/v2 share code", &mut key)
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    Ok(Keys {
        secret: SecretKey::from_bytes(&key),
        proof: blake3::derive_key("p2pshare 2026 preuve du code", &key),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip() {
        let code = generate().unwrap();
        assert_eq!(normalize(&code.to_lowercase().replace('-', " ")), Some(code));
        assert_eq!(normalize("oil00-00000").as_deref(), Some("01100-00000"));
        assert_eq!(normalize("ABC"), None);
        assert_eq!(normalize("UUUUU-UUUUU"), None);
        assert_eq!(from_link("p2pshare://ABCDE-12345/").as_deref(), Some("ABCDE-12345"));
        assert_eq!(from_link("p2pshare://ABCDE-12345?x=1"), None);
        assert_eq!(from_link("https://ABCDE-12345"), None);
    }
}
