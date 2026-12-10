//! Explicit credential boundary. Native credential-store adapters must implement
//! the source contract without a plaintext fallback. No native backend yet.

use crate::inventory::RepoId;
use std::io::Read;
use zeroize::Zeroizing;

const MAX: usize = 4096;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CredentialError {
    Invalid,
    Unavailable,
    Missing,
    Locked,
}

/// No Clone, Debug, Display, serialization or persistence implementation.
/// The owned input buffer is zeroized on drop. HTTP/TLS internal copies cannot
/// be guaranteed zeroized by this type.
pub struct SessionToken(Zeroizing<Vec<u8>>);
impl SessionToken {
    pub fn from_reader(reader: impl Read) -> Result<Self, CredentialError> {
        // One allocation, including an overflow sentinel and optional CRLF.
        let mut bytes = Zeroizing::new(Vec::with_capacity(MAX + 3));
        reader
            .take((MAX + 3) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| CredentialError::Unavailable)?;
        let trimmed = bytes
            .strip_suffix(b"\r\n")
            .or_else(|| bytes.strip_suffix(b"\n"))
            .unwrap_or(&bytes)
            .len();
        if trimmed == 0 || trimmed > MAX || !bytes[..trimmed].iter().all(|b| b.is_ascii_graphic()) {
            return Err(CredentialError::Invalid);
        }
        // Truncation only removes newline bytes, not secret bytes.
        bytes.truncate(trimmed);
        Ok(Self(bytes))
    }
    pub(crate) fn expose(&self) -> &str {
        // ASCII validated before construction.
        std::str::from_utf8(&self.0).expect("validated ASCII session credential")
    }
}

/// Stable account and credential selection, never an account login or token.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CredentialSlot {
    actor: RepoId,
    selection: u64,
}
impl CredentialSlot {
    pub fn new(actor: RepoId, selection: u64) -> Option<Self> {
        if actor.host() != "github.com" || selection == 0 {
            return None;
        }
        Some(Self { actor, selection })
    }
    pub fn actor(&self) -> &RepoId {
        &self.actor
    }
    pub fn selection(&self) -> u64 {
        self.selection
    }
    pub fn service(&self) -> &'static str {
        "com.repotidy.github.session.v1"
    }
    pub fn account(&self) -> String {
        format!("{}:{}", self.actor.provider_id(), self.selection)
    }
}

pub trait CredentialSource {
    fn load(&self, slot: &CredentialSlot) -> Result<SessionToken, CredentialError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_input_and_newline_handling() {
        for bytes in [
            b"".as_slice(),
            b"\n",
            b"a\nb",
            b"a\r",
            b"a\t",
            b"\xff",
            b"a\n\n",
        ] {
            assert!(matches!(
                SessionToken::from_reader(bytes),
                Err(CredentialError::Invalid)
            ));
        }
        for bytes in [b"fixture".as_slice(), b"fixture\n", b"fixture\r\n"] {
            assert_eq!(
                SessionToken::from_reader(bytes).unwrap().expose(),
                "fixture"
            );
        }
        let max = vec![b'x'; MAX];
        assert_eq!(
            SessionToken::from_reader(&max[..]).unwrap().expose().len(),
            MAX
        );
        let too_long = vec![b'x'; MAX + 1];
        assert!(matches!(
            SessionToken::from_reader(&too_long[..]),
            Err(CredentialError::Invalid)
        ));
    }
    #[test]
    fn credential_slots_are_stable_and_separate_accounts_and_selections() {
        let a = RepoId::new("github.com", 1).unwrap();
        let b = RepoId::new("github.com", 2).unwrap();
        let first = CredentialSlot::new(a.clone(), 1).unwrap();
        assert_eq!(first.account(), "1:1");
        assert_ne!(
            first.account(),
            CredentialSlot::new(a.clone(), 2).unwrap().account()
        );
        assert_ne!(
            first.account(),
            CredentialSlot::new(b, 1).unwrap().account()
        );
        assert!(CredentialSlot::new(a, 0).is_none());
        assert!(CredentialSlot::new(RepoId::new("example.invalid", 1).unwrap(), 1).is_none());
    }
}
