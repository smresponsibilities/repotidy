#![forbid(unsafe_code)]

//! Isolated CI-only feasibility probe; never uses an actual token or account.
//! Separate process invocations establish persistence, not mock memory behavior.
use keyring_core::{Entry,Error};
use zeroize::Zeroizing;

const SECRET:&str="repotidy-synthetic-fixture-not-a-token";

fn main(){
    if std::env::var("GITHUB_ACTIONS").as_deref()!=Ok("true"){
        std::process::exit(4);
    }
    let run=std::env::var("GITHUB_RUN_ID").expect("CI run ID");
    let attempt=std::env::var("GITHUB_RUN_ATTEMPT").expect("CI attempt");
    assert!(!run.is_empty() && run.bytes().all(|b|b.is_ascii_digit()));
    assert!(!attempt.is_empty() && attempt.bytes().all(|b|b.is_ascii_digit()));
    #[cfg(target_os="linux")]
    let store=dbus_secret_service_keyring_store::Store::new();
    #[cfg(target_os="windows")]
    let store=windows_native_keyring_store::Store::new();
    #[cfg(target_os="macos")]
    let store=apple_native_keyring_store::keychain::Store::new();
    keyring_core::set_default_store(store.unwrap_or_else(|_|panic!("explicit native store unavailable")));
    let service=format!("com.repotidy.ci.fixture.{run}.{attempt}");
    let account="synthetic-account-1";
    let entry=Entry::new(&service,account).unwrap_or_else(|_|panic!("native store entry unavailable"));
    match std::env::args().nth(1).as_deref(){
        Some("absent")=>assert!(matches!(entry.get_password(),Err(Error::NoEntry)),"entry must be absent"),
        Some("write")=>entry.set_password(SECRET).unwrap_or_else(|_|panic!("native store write failed")),
        Some("read")=>{
            let value=Zeroizing::new(entry.get_password().unwrap_or_else(|_|panic!("native store read failed")));
            assert!(value.as_str()==SECRET,"fixture mismatch");
            let other=Entry::new(&service,"synthetic-account-2").unwrap_or_else(|_|panic!("second account unavailable"));
            assert!(matches!(other.get_password(),Err(Error::NoEntry)),"account separation failed");
        }
        Some("delete")=>match entry.delete_credential(){
            Ok(())|Err(Error::NoEntry)=>{},
            Err(_)=>panic!("native store deletion failed"),
        },
        _=>std::process::exit(4),
    }
    println!("RT_NATIVE_CREDENTIAL_STEP_OK");
}
