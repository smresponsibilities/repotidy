//! Fixed public metadata probe for independent CI comparison, never installs.
use repotidy_core::registry::{brew_report, crate_report};
use serde_json::json;

fn main() {
    let formula = brew_report("formula", "jq");
    let cask = brew_report("cask", "visual-studio-code");
    let krate = crate_report("semver", "1.0.28");
    let project = |result: Result<serde_json::Value, repotidy_core::inventory::Failure>| {
        match result {
            Ok(value) => json!({"status":"observed","report":value}),
            Err(failure) => json!({"status":"unknown","failure":format!("{failure:?}")}),
        }
    };
    println!(
        "{}",
        json!({
            "formula":project(formula),
            "cask":project(cask),
            "crate":project(krate),
            "remote_mutation":false
        })
    );
}
