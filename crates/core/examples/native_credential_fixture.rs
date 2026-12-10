#![forbid(unsafe_code)]
// Synthetic real OS-store exercise; never accepts arbitrary tokens or slot IDs.
use repotidy_core::credentials::{
    CredentialError, CredentialSlot, CredentialSource, NativeStore, SessionToken,
};
use repotidy_core::inventory::RepoId;
fn main() {
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    let run = std::env::var("GITHUB_RUN_ID")
        .unwrap()
        .parse::<u64>()
        .unwrap();
    let attempt = std::env::var("GITHUB_RUN_ATTEMPT")
        .unwrap()
        .parse::<u64>()
        .unwrap();
    let actor = RepoId::new("github.com", u64::MAX - run).unwrap();
    let slot = CredentialSlot::new(actor.clone(), attempt).unwrap();
    let other = CredentialSlot::new(actor, attempt + 10000).unwrap();
    let store = NativeStore::open().unwrap();
    let token = SessionToken::from_reader(b"synthetic-ci-fixture".as_slice()).unwrap();
    let mut recovery_id = [0u8; 32];
    recovery_id[..8].copy_from_slice(&run.to_be_bytes());
    recovery_id[8..16].copy_from_slice(&attempt.to_be_bytes());
    let key = [42u8; 32];
    match std::env::args().nth(1).as_deref() {
        Some("absent") => {
            assert!(matches!(store.load(&slot), Err(CredentialError::Missing)));
            assert!(matches!(
                store.load_recovery_key(&recovery_id),
                Err(CredentialError::Missing)
            ));
        }
        Some("write") => {
            store.save_new(&slot, &token).unwrap();
            store.save_recovery_key(&recovery_id, &key).unwrap();
        }
        Some("read") => {
            assert!(store.load(&slot).is_ok());
            assert_eq!(*store.load_recovery_key(&recovery_id).unwrap(), key);
            assert_eq!(
                store.save_recovery_key(&recovery_id, &[7; 32]),
                Err(CredentialError::Exists)
            );
            assert!(matches!(store.load(&other), Err(CredentialError::Missing)));
            assert_eq!(store.save_new(&slot, &token), Err(CredentialError::Exists));
        }
        Some("delete") => {
            match store.remove(&slot) {
                Ok(()) | Err(CredentialError::Missing) => {}
                Err(_) => panic!("fixture remove failed"),
            }
            match store.remove_recovery_key(&recovery_id) {
                Ok(()) | Err(CredentialError::Missing) => {}
                Err(_) => panic!("fixture recovery key remove failed"),
            }
        }
        _ => std::process::exit(4),
    }
    println!("RT_APP_NATIVE_CREDENTIAL_STEP_OK");
}
