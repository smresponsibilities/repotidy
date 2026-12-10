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
    match std::env::args().nth(1).as_deref() {
        Some("absent") => assert!(matches!(store.load(&slot), Err(CredentialError::Missing))),
        Some("write") => store.save_new(&slot, &token).unwrap(),
        Some("read") => {
            assert!(store.load(&slot).is_ok());
            assert!(matches!(store.load(&other), Err(CredentialError::Missing)));
            assert_eq!(store.save_new(&slot, &token), Err(CredentialError::Exists));
        }
        Some("delete") => match store.remove(&slot) {
            Ok(()) | Err(CredentialError::Missing) => {}
            Err(_) => panic!("fixture remove failed"),
        },
        _ => std::process::exit(4),
    }
    println!("RT_APP_NATIVE_CREDENTIAL_STEP_OK");
}
