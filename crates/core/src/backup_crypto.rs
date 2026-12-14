//! Bounded authenticated backup envelope candidate. No filesystem or key-store
//! integration here: the caller must persist the recovery key separately.
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use ring::rand::{SecureRandom, SystemRandom};
use zeroize::Zeroizing;

const MAGIC: &[u8; 8] = b"RTBAE001";
const HEADER: usize = 8 + 1 + 32 + 12;
const TAG: usize = 16;
pub const MAX_PAYLOAD: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EnvelopeError {
    Invalid,
    Oversized,
    Random,
    Authentication,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Purpose {
    Ledger = 1,
    Manifest = 2,
    GitBundle = 3,
    LocalState = 4,
    RecoveryKeys = 5,
}

/// Intentionally no Debug, Serialize or Clone implementation for the key.
pub struct SealedBackup {
    pub ciphertext: Vec<u8>,
    pub recovery_key: Zeroizing<[u8; 32]>,
}

fn key(bytes: &[u8; 32]) -> Result<LessSafeKey, EnvelopeError> {
    if *bytes == [0; 32] {
        return Err(EnvelopeError::Invalid);
    }
    UnboundKey::new(&AES_256_GCM, bytes)
        .map(LessSafeKey::new)
        .map_err(|_| EnvelopeError::Authentication)
}

/// Generates a fresh independent 256-bit key and 96-bit nonce for every
/// envelope. No caller-supplied sealing key or nonce, no plaintext fallback.
/// The 32-byte context is a caller-assigned snapshot identity, not a secret.
/// The key must be recovered separately; losing it loses access to the data.
/// This is a bounded in-memory primitive, not a streaming backup format.
pub fn seal(
    plaintext: Zeroizing<Vec<u8>>,
    purpose: Purpose,
    context: &[u8; 32],
) -> Result<SealedBackup, EnvelopeError> {
    if plaintext.is_empty() {
        return Err(EnvelopeError::Invalid);
    }
    if plaintext.len() > MAX_PAYLOAD {
        return Err(EnvelopeError::Oversized);
    }
    let rng = SystemRandom::new();
    let mut recovery_key = Zeroizing::new([0u8; 32]);
    rng.fill(&mut *recovery_key)
        .map_err(|_| EnvelopeError::Random)?;
    let ciphertext = seal_with_key(plaintext, purpose, context, &recovery_key)?;
    Ok(SealedBackup {
        ciphertext,
        recovery_key,
    })
}

/// A separately provisioned key is accepted only for portable key wrapping.
/// The caller must generate a unique uniformly random key for each export.
pub(crate) fn seal_with_key(
    mut plaintext: Zeroizing<Vec<u8>>,
    purpose: Purpose,
    context: &[u8; 32],
    recovery_key: &[u8; 32],
) -> Result<Vec<u8>, EnvelopeError> {
    if plaintext.is_empty() || *recovery_key == [0; 32] {
        return Err(EnvelopeError::Invalid);
    }
    if plaintext.len() > MAX_PAYLOAD {
        return Err(EnvelopeError::Oversized);
    }
    let mut nonce = [0u8; 12];
    SystemRandom::new()
        .fill(&mut nonce)
        .map_err(|_| EnvelopeError::Random)?;
    let mut header = [0u8; HEADER];
    header[..8].copy_from_slice(MAGIC);
    header[8] = purpose as u8;
    header[9..41].copy_from_slice(context);
    header[41..].copy_from_slice(&nonce);
    let tag = key(recovery_key)?
        .seal_in_place_separate_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(&header),
            &mut plaintext[..],
        )
        .map_err(|_| EnvelopeError::Authentication)?;
    let mut ciphertext = Vec::with_capacity(HEADER + plaintext.len() + TAG);
    ciphertext.extend_from_slice(&header);
    ciphertext.extend_from_slice(&plaintext);
    ciphertext.extend_from_slice(tag.as_ref());
    Ok(ciphertext)
}

/// No plaintext is returned unless the entire payload and header authenticate.
/// Unknown versions, wrong context/purpose, truncation and excess data fail
/// closed. The caller owns memory and filesystem privacy after decryption.
pub fn open(
    ciphertext: &[u8],
    recovery_key: &[u8; 32],
    purpose: Purpose,
    context: &[u8; 32],
) -> Result<Zeroizing<Vec<u8>>, EnvelopeError> {
    if ciphertext.len() > HEADER + MAX_PAYLOAD + TAG {
        return Err(EnvelopeError::Oversized);
    }
    if ciphertext.len() <= HEADER + TAG {
        return Err(EnvelopeError::Invalid);
    }
    let (header, body) = ciphertext.split_at(HEADER);
    if &header[..8] != MAGIC || header[8] != purpose as u8 || &header[9..41] != context {
        return Err(EnvelopeError::Invalid);
    }
    let nonce =
        Nonce::try_assume_unique_for_key(&header[41..]).map_err(|_| EnvelopeError::Invalid)?;
    let mut plaintext = Zeroizing::new(body.to_vec());
    let length = key(recovery_key)?
        .open_in_place(nonce, Aad::from(header), &mut plaintext[..])
        .map_err(|_| EnvelopeError::Authentication)?
        .len();
    plaintext.truncate(length);
    Ok(plaintext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_fresh_keys_and_nonces() {
        let context = [7; 32];
        let payload = b"private fixture";
        let first = seal(Zeroizing::new(payload.to_vec()), Purpose::Ledger, &context).unwrap();
        let second = seal(Zeroizing::new(payload.to_vec()), Purpose::Ledger, &context).unwrap();
        assert_ne!(&*first.recovery_key, &*second.recovery_key);
        assert_ne!(first.ciphertext, second.ciphertext);
        assert_eq!(
            &open(
                &first.ciphertext,
                &first.recovery_key,
                Purpose::Ledger,
                &context
            )
            .unwrap()[..],
            payload
        );
        assert!(open(
            &first.ciphertext,
            &second.recovery_key,
            Purpose::Ledger,
            &context
        )
        .is_err());
        assert!(!first
            .ciphertext
            .windows(payload.len())
            .any(|w| w == payload));
    }

    #[test]
    fn every_byte_tamper_and_truncation_rejected() {
        let context = [9; 32];
        let sealed = seal(Zeroizing::new(vec![42; 32]), Purpose::Manifest, &context).unwrap();
        for i in 0..sealed.ciphertext.len() {
            let mut altered = sealed.ciphertext.clone();
            altered[i] ^= 1;
            assert!(open(&altered, &sealed.recovery_key, Purpose::Manifest, &context).is_err());
        }
        for i in 0..sealed.ciphertext.len() {
            assert!(open(
                &sealed.ciphertext[..i],
                &sealed.recovery_key,
                Purpose::Manifest,
                &context
            )
            .is_err());
        }
        let mut extended = sealed.ciphertext.clone();
        extended.push(0);
        assert!(open(&extended, &sealed.recovery_key, Purpose::Manifest, &context).is_err());
        assert!(open(
            &sealed.ciphertext,
            &sealed.recovery_key,
            Purpose::Ledger,
            &context
        )
        .is_err());
        assert!(open(
            &sealed.ciphertext,
            &sealed.recovery_key,
            Purpose::Manifest,
            &[8; 32]
        )
        .is_err());
    }

    #[test]
    fn authenticated_zero_key_envelope_is_refused() {
        let context = [7; 32];
        let nonce = [1; 12];
        let mut header = [0; HEADER];
        header[..8].copy_from_slice(MAGIC);
        header[8] = Purpose::Ledger as u8;
        header[9..41].copy_from_slice(&context);
        header[41..].copy_from_slice(&nonce);
        let mut payload = b"synthetic".to_vec();
        // Construct a valid tag using the underlying primitive rather than
        // the public sealing path, which already refuses zero keys.
        let cipher = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &[0; 32]).unwrap());
        let tag = cipher
            .seal_in_place_separate_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(&header),
                &mut payload,
            )
            .unwrap();
        let mut ciphertext = header.to_vec();
        ciphertext.extend_from_slice(&payload);
        ciphertext.extend_from_slice(tag.as_ref());
        assert!(matches!(
            open(&ciphertext, &[0; 32], Purpose::Ledger, &context),
            Err(EnvelopeError::Invalid)
        ));
    }

    #[test]
    fn bounded_payload_and_empty_refusal() {
        let context = [0; 32];
        assert!(matches!(
            seal(Zeroizing::new(Vec::new()), Purpose::LocalState, &context),
            Err(EnvelopeError::Invalid)
        ));
        assert!(matches!(
            seal(
                Zeroizing::new(vec![0; MAX_PAYLOAD + 1]),
                Purpose::LocalState,
                &context
            ),
            Err(EnvelopeError::Oversized)
        ));
        assert!(matches!(
            open(
                &vec![0; HEADER + MAX_PAYLOAD + TAG + 1],
                &[0; 32],
                Purpose::LocalState,
                &context
            ),
            Err(EnvelopeError::Oversized)
        ));
    }
}
