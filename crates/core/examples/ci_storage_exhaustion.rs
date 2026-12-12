//! Executed only by the mandatory disposable Linux filesystem CI fixture.
use repotidy_core::backup_manifest::Component;
use repotidy_core::backup_stream::StreamError;
use repotidy_core::backup_transaction::{
    capture_journal_report, capture_rehearsed_report, capture_selected, rehearse_selected,
};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use zeroize::Zeroizing;

fn main() {
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let mount = args.next().expect("bounded filesystem");
    let scratch = args.next().expect("private scratch");
    assert!(args.next().is_none());
    assert!(mount.is_absolute() && scratch.is_absolute());
    let prior_source = scratch.join("prior");
    fs::write(&prior_source, b"prior fixture").unwrap();
    let source = scratch.join("large");
    fs::File::create(&source)
        .unwrap()
        .set_len(96 * 1024 * 1024)
        .unwrap();
    let prior = mount.join("prior");
    let keys = RefCell::new(BTreeMap::new());
    let save = |id: &[u8; 32], key: &[u8; 32]| {
        keys.borrow_mut().insert(*id, Zeroizing::new(*key));
        Ok(())
    };
    let load = |id: &[u8; 32]| {
        keys.borrow()
            .get(id)
            .map(|key| Zeroizing::new(**key))
            .ok_or(StreamError::Recovery)
    };
    capture_selected(
        [41; 32],
        &prior,
        &[(Component::ReleaseAssets, &prior_source)],
        save,
    )
    .unwrap();
    let manifest_before = fs::read(prior.join("manifest.sealed")).unwrap();
    let asset_before = fs::read(prior.join("release-assets.sealed")).unwrap();
    let key_count = keys.borrow().len();
    let destination = mount.join("failed");
    let plan = serde_json::json!({
        "schema_version":1,"artifacts":[{"component":"release_assets","path":source}]
    });
    let result = capture_rehearsed_report(
        [42; 32],
        (&destination, &scratch, &scratch),
        plan.to_string().as_bytes(),
        |_, _| panic!("ENOSPC must precede key persistence"),
        |_| panic!("ENOSPC must precede key recovery"),
    );
    assert_eq!(result, Err(StreamError::Io));
    assert!(destination.is_dir());
    assert!(!destination.join("manifest.sealed").exists());
    assert!(!destination.join("release-assets.sealed").exists());
    assert_eq!(fs::read_dir(&destination).unwrap().count(), 0);
    assert_eq!(keys.borrow().len(), key_count);
    let journal = capture_journal_report([42; 32], &scratch).unwrap();
    assert_eq!(journal["journal_state"], "failed_marker_observed");
    assert_eq!(journal["retry_authorized"], false);
    assert_eq!(journal["retention_authorized"], false);
    assert_eq!(
        fs::read(prior.join("manifest.sealed")).unwrap(),
        manifest_before
    );
    assert_eq!(
        fs::read(prior.join("release-assets.sealed")).unwrap(),
        asset_before
    );
    rehearse_selected([41; 32], &prior, &scratch, load).unwrap();
    println!(
        "{}",
        serde_json::json!({
            "commit":std::env::var("GITHUB_SHA").unwrap(),
            "real_filesystem_write_failure":true,
            "failed_manifest_absent":true,
            "failed_key_persistence":false,
            "prior_ciphertext_unchanged":true,
            "prior_independent_rehearsal":true,
            "journal":journal,
            "power_loss_verified":false
        })
    );
}
