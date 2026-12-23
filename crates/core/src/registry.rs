//! Public package registry metadata; no credentials, downloads, installs or scripts.
use crate::inventory::Failure;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::io::Read;
use std::time::Duration;

const LIMIT: u64 = 4 * 1024 * 1024;

fn sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn valid_crate(name: &str, version: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.as_bytes()[0].is_ascii_alphabetic()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        && version.len() <= 128
        && semver::Version::parse(version).is_ok()
}

fn index_path(name: &str) -> String {
    let name = name.to_ascii_lowercase();
    match name.len() {
        1 => format!("1/{name}"),
        2 => format!("2/{name}"),
        3 => format!("3/{}/{name}", &name[..1]),
        _ => format!("{}/{}/{name}", &name[..2], &name[2..4]),
    }
}

pub fn valid_brew(kind: &str, name: &str) -> bool {
    matches!(kind, "formula" | "cask")
        && !name.is_empty()
        && name.len() <= 128
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'@' | b'.' | b'+'))
        && !name.contains("..")
        && !name.ends_with('.')
}

fn public_get(url: String) -> Result<Vec<u8>, Failure> {
    let client = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .no_proxy()
        .referer(false)
        .timeout(Duration::from_secs(15))
        .connect_timeout(Duration::from_secs(5))
        .user_agent("RepoTidy/0.1 (read-only package observation)")
        .build()
        .map_err(|_| Failure::Unavailable)?;
    let response = client.get(url).send().map_err(|_| Failure::Unavailable)?;
    match response.status().as_u16() {
        200 => {}
        401 => return Err(Failure::Unauthorized),
        403 => return Err(Failure::Forbidden),
        404 => return Err(Failure::NotFound),
        429 => return Err(Failure::RateLimited),
        300..=399 => return Err(Failure::WrongHost),
        _ => return Err(Failure::Unavailable),
    }
    if response.content_length().is_some_and(|n| n > LIMIT) {
        return Err(Failure::Oversized);
    }
    let mut bytes = Vec::new();
    response
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Failure::Unavailable)?;
    if bytes.len() as u64 > LIMIT {
        return Err(Failure::Oversized);
    }
    Ok(bytes)
}

#[derive(Deserialize)]
struct IndexRow {
    name: String,
    vers: String,
    cksum: String,
    yanked: bool,
    #[serde(default = "index_schema_v1")]
    v: u32,
}

fn index_schema_v1() -> u32 {
    1
}

fn crate_summary(bytes: &[u8], name: &str, version: &str) -> Result<Value, Failure> {
    let text = std::str::from_utf8(bytes).map_err(|_| Failure::Malformed)?;
    let mut versions = BTreeSet::new();
    let mut selected = None;
    for line in text.lines() {
        let row: IndexRow = serde_json::from_str(line).map_err(|_| Failure::Malformed)?;
        if row.name != name || !valid_crate(&row.name, &row.vers) || !sha256(&row.cksum) {
            return Err(Failure::Malformed);
        }
        // Cargo index uniqueness ignores SemVer build metadata, but
        // selection still requires the exact published version string.
        if !matches!(row.v, 1 | 2) {
            return Err(Failure::SearchIncomplete);
        }
        let identity = row.vers.split('+').next().ok_or(Failure::Malformed)?;
        if !versions.insert(identity.to_owned()) {
            return Err(Failure::DuplicateIdentity);
        }
        if row.vers == version {
            selected = Some(row);
        }
    }
    let row = selected.ok_or(Failure::NotFound)?;
    Ok(json!({
        "schema_version":1,
        "completeness":"partial",
        "source":"crates.io_sparse_index",
        "package":row.name,
        "version":row.vers,
        "yanked":row.yanked,
        "declared_archive_sha256":row.cksum,
        "version_record_observed":true,
        "archive_bytes_verified":false,
        "installation_verified":false,
        "remote_mutation":false
    }))
}

pub fn crate_report(name: &str, version: &str) -> Result<Value, Failure> {
    if !valid_crate(name, version) {
        return Err(Failure::InvalidPath);
    }
    let bytes = public_get(format!("https://index.crates.io/{}", index_path(name)))?;
    crate_summary(&bytes, name, version)
}

fn cask_variations(data: &Value) -> Result<Vec<Value>, Failure> {
    let variations = match &data["variations"] {
        Value::Null => return Ok(Vec::new()),
        Value::Object(variations) => variations,
        _ => return Err(Failure::Malformed),
    };
    if variations.len() > 128 {
        return Err(Failure::Oversized);
    }
    let mut rows = Vec::new();
    for (platform, variation) in variations {
        if platform.is_empty()
            || platform.len() > 64
            || !platform
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(Failure::Malformed);
        }
        let fields = variation.as_object().ok_or(Failure::Malformed)?;
        let version = match fields.get("version") {
            None | Some(Value::Null) => None,
            Some(Value::String(version))
                if !version.is_empty()
                    && version.trim() == version
                    && version.len() <= 128
                    && !version.chars().any(char::is_control) =>
            {
                Some(version.as_str())
            }
            _ => return Err(Failure::Malformed),
        };
        let checksum = match fields.get("sha256") {
            None | Some(Value::Null) => None,
            Some(Value::String(hash)) if sha256(hash) => Some(hash.as_str()),
            Some(Value::String(hash)) if hash == "no_check" => None,
            _ => return Err(Failure::Malformed),
        };
        rows.push(json!({
            "platform":platform,
            "version_override_present":fields.contains_key("version"),
            "declared_version_override":version,
            "checksum_override_present":fields.contains_key("sha256"),
            "declared_checksum_override":checksum,
            "artifact_bytes_verified":false
        }));
    }
    Ok(rows)
}

fn brew_summary(bytes: &[u8], kind: &str, name: &str) -> Result<Value, Failure> {
    let data: Value = serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
    let (identity, version, tap) = match kind {
        "formula" => (&data["name"], &data["versions"]["stable"], "homebrew/core"),
        "cask" => (&data["token"], &data["version"], "homebrew/cask"),
        _ => return Err(Failure::InvalidPath),
    };
    if identity.as_str() != Some(name) || data["tap"].as_str() != Some(tap) {
        return Err(Failure::EvidenceChanged);
    }
    let version = version
        .as_str()
        .filter(|v| {
            !v.is_empty() && v.trim() == *v && v.len() <= 128 && !v.chars().any(char::is_control)
        })
        .ok_or(Failure::Malformed)?;
    // Missing metadata remains unknown; a supplied malformed value is not
    // equivalent to missing metadata and must not become a partial success.
    for value in [
        &data["bottle"],
        &data["bottle"]["stable"],
        &data["bottle"]["stable"]["files"],
    ] {
        if !value.is_null() && !value.is_object() {
            return Err(Failure::Malformed);
        }
    }
    for value in [&data["revision"], &data["bottle"]["stable"]["rebuild"]] {
        if !value.is_null() && value.as_u64().is_none() {
            return Err(Failure::Malformed);
        }
    }
    for value in [&data["disabled"], &data["deprecated"]] {
        if !value.is_null() && value.as_bool().is_none() {
            return Err(Failure::Malformed);
        }
    }
    let mut bottles = Vec::new();
    if let Some(files) = data["bottle"]["stable"]["files"].as_object() {
        if files.len() > 128 {
            return Err(Failure::Oversized);
        }
        for (platform, file) in files {
            if platform.is_empty()
                || platform.len() > 64
                || !platform
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                return Err(Failure::Malformed);
            }
            let hash = file["sha256"]
                .as_str()
                .filter(|hash| sha256(hash))
                .ok_or(Failure::Malformed)?;
            bottles.push(json!({"platform":platform,"declared_sha256":hash}));
        }
    }
    let checksum = if kind == "formula" {
        for value in [&data["urls"], &data["urls"]["stable"]] {
            if !value.is_null() && !value.is_object() {
                return Err(Failure::Malformed);
            }
        }
        &data["urls"]["stable"]["checksum"]
    } else {
        &data["sha256"]
    };
    let declared_checksum = match checksum {
        Value::Null => None,
        Value::String(hash) if sha256(hash) => Some(hash.as_str()),
        Value::String(hash) if kind == "cask" && hash == "no_check" => None,
        _ => return Err(Failure::Malformed),
    };
    let variations = if kind == "cask" {
        cask_variations(&data)?
    } else {
        Vec::new()
    };
    Ok(json!({
        "schema_version":1,
        "completeness":"partial",
        "source":"homebrew_public_json",
        "kind":kind,
        "tap":tap,
        "package":name,
        "version":version,
        "revision":data["revision"].as_u64(),
        "bottle_rebuild":data["bottle"]["stable"]["rebuild"].as_u64(),
        "disabled":data["disabled"].as_bool(),
        "deprecated":data["deprecated"].as_bool(),
        "declared_source_sha256":declared_checksum,
        "bottles":bottles,
        "declared_platform_variations":variations,
        "platform_variations_resolved":false,
        "artifact_bytes_verified":false,
        "installation_verified":false,
        "remote_mutation":false
    }))
}

pub fn brew_report(kind: &str, name: &str) -> Result<Value, Failure> {
    if !valid_brew(kind, name) {
        return Err(Failure::InvalidPath);
    }
    let bytes = public_get(format!("https://formulae.brew.sh/api/{kind}/{name}.json"))?;
    brew_summary(&bytes, kind, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_registry_transport_uses_get_without_credentials_or_redirects() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        for (status, headers, body, expected) in [
            ("200 OK", "", "{}", Ok(b"{}".to_vec())),
            (
                "302 Found",
                "Location: http://127.0.0.1:1/private\r\n",
                "",
                Err(Failure::WrongHost),
            ),
            (
                "401 Unauthorized",
                "",
                "secret-body",
                Err(Failure::Unauthorized),
            ),
            ("429 Too Many Requests", "", "", Err(Failure::RateLimited)),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let handle = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    stream.read_exact(&mut byte).unwrap();
                    request.push(byte[0]);
                    assert!(request.len() < 16384);
                }
                let text = String::from_utf8(request).unwrap().to_ascii_lowercase();
                assert!(text.starts_with("get /registry http/1.1\r\n"));
                for header in [
                    "authorization:",
                    "proxy-authorization:",
                    "cookie:",
                    "referer:",
                ] {
                    assert!(!text.contains(header));
                }
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            });
            assert_eq!(public_get(format!("http://{address}/registry")), expected);
            handle.join().unwrap();
        }
    }

    #[test]
    fn registry_refuses_malformed_metadata_instead_of_reporting_missing_fields() {
        let valid = json!({
            "name":"fixture","tap":"homebrew/core","versions":{"stable":"2.0.0"},
            "revision":0,"disabled":false,"deprecated":false,
            "urls":{"stable":{"checksum":"a".repeat(64)}},
            "bottle":{"stable":{"rebuild":0,"files":{}}}
        });
        for (field, value) in [
            ("revision", json!(-1)),
            ("revision", json!("0")),
            ("disabled", json!("false")),
            ("deprecated", json!(1)),
            ("bottle", json!([])),
            ("bottle", json!({"stable":false})),
            ("bottle", json!({"stable":{"files":[]}})),
            ("bottle", json!({"stable":{"rebuild":-1}})),
            ("urls", json!([])),
            ("urls", json!({"stable":false})),
            ("urls", json!({"stable":{"checksum":"no_check"}})),
            ("urls", json!({"stable":{"checksum":"invalid"}})),
            ("versions", json!({"stable":" 2.0.0 "})),
            ("versions", json!({"stable":"   "})),
        ] {
            let mut malformed = valid.clone();
            malformed[field] = value;
            assert_eq!(
                brew_summary(malformed.to_string().as_bytes(), "formula", "fixture"),
                Err(Failure::Malformed),
                "{field}"
            );
        }
        let mut absent = valid.clone();
        absent["bottle"] = Value::Null;
        absent["revision"] = Value::Null;
        let report = brew_summary(absent.to_string().as_bytes(), "formula", "fixture").unwrap();
        assert_eq!(report["revision"], Value::Null);
        assert_eq!(report["bottles"], json!([]));
        assert_eq!(report["installation_verified"], false);
        let cask = json!({
            "token":"fixture","tap":"homebrew/cask","version":"latest","sha256":"no_check"
        });
        let report = brew_summary(cask.to_string().as_bytes(), "cask", "fixture").unwrap();
        assert_eq!(report["declared_source_sha256"], Value::Null);
        assert_eq!(report["artifact_bytes_verified"], false);
    }

    #[test]
    fn cask_platform_overrides_never_imply_inherited_checksum_or_support() {
        let cask = json!({
            "token":"fixture","tap":"homebrew/cask","version":"2.0.0","sha256":"a".repeat(64),
            "variations":{
                "arm64_sonoma":{"url":"https://example.invalid/arm","sha256":"b".repeat(64)},
                "big_sur":{"version":"1.0.0","sha256":"c".repeat(64)},
                "x86_64_linux":{"version":null,"sha256":null},
                "ventura":{"version":"latest","sha256":"no_check"},
                "tahoe":{"url":"https://example.invalid/other"}
            }
        });
        let report = brew_summary(cask.to_string().as_bytes(), "cask", "fixture").unwrap();
        let rows = report["declared_platform_variations"].as_array().unwrap();
        assert_eq!(rows.len(), 5);
        assert_eq!(report["declared_source_sha256"], "a".repeat(64));
        assert_eq!(report["platform_variations_resolved"], false);
        assert_eq!(report["installation_verified"], false);
        assert_eq!(rows[0]["platform"], "arm64_sonoma");
        assert_eq!(rows[0]["version_override_present"], false);
        assert_eq!(rows[0]["declared_version_override"], Value::Null);
        assert_eq!(rows[0]["declared_checksum_override"], "b".repeat(64));
        assert_eq!(rows[1]["declared_version_override"], "1.0.0");
        assert_eq!(rows[2]["checksum_override_present"], false);
        assert_eq!(rows[2]["declared_checksum_override"], Value::Null);
        assert_eq!(rows[3]["checksum_override_present"], true);
        assert_eq!(rows[3]["declared_checksum_override"], Value::Null);
        assert_eq!(rows[4]["version_override_present"], true);
        assert_eq!(rows[4]["declared_version_override"], Value::Null);
        assert!(rows
            .iter()
            .all(|row| row["artifact_bytes_verified"] == false));
        assert!(!report.to_string().contains("example.invalid"));
        for value in [
            json!([]),
            json!({"../bad":{}}),
            json!({"sonoma":null}),
            json!({"sonoma":{"version":false}}),
            json!({"sonoma":{"version":" 1.0 "}}),
            json!({"sonoma":{"sha256":42}}),
            json!({"sonoma":{"sha256":"bad"}}),
        ] {
            let mut malformed = cask.clone();
            malformed["variations"] = value;
            assert_eq!(
                brew_summary(malformed.to_string().as_bytes(), "cask", "fixture"),
                Err(Failure::Malformed)
            );
        }
    }

    #[test]
    fn crate_index_requires_valid_semver_for_requested_and_observed_versions() {
        for version in ["0.0.0", "1.2.3", "1.2.3-alpha.1", "1.2.3+build.007"] {
            assert!(valid_crate("fixture", version), "{version}");
            let row = json!({
                "name":"fixture","vers":version,"cksum":"a".repeat(64),"yanked":false
            });
            let report = crate_summary(row.to_string().as_bytes(), "fixture", version).unwrap();
            assert_eq!(report["version"], version);
            assert_eq!(report["archive_bytes_verified"], false);
        }
        for version in [
            "",
            "1",
            "1.2",
            "01.2.3",
            "1.02.3",
            "1.2.03",
            "1.2.3-01",
            "1.2.3-",
            "1.2.3+",
            "1.2.3-alpha..1",
            "1.2.3+foo..bar",
            "1.2.3.4",
            "1.2.3 ",
            "v1.2.3",
            "18446744073709551616.0.0",
        ] {
            assert!(!valid_crate("fixture", version), "{version}");
            let row = json!({
                "name":"fixture","vers":version,"cksum":"a".repeat(64),"yanked":false
            });
            assert_eq!(
                crate_summary(row.to_string().as_bytes(), "fixture", "1.2.3"),
                Err(Failure::Malformed),
                "{version}"
            );
        }
    }

    #[test]
    fn crate_index_refuses_ambiguous_build_metadata_and_unknown_schema() {
        let first = json!({
            "name":"fixture","vers":"1.0.7","cksum":"a".repeat(64),"yanked":false
        });
        let mut second = first.clone();
        second["vers"] = "1.0.7+extra".into();
        second["v"] = 2.into();
        for rows in [format!("{first}\n{second}"), format!("{second}\n{first}")] {
            for version in ["1.0.7", "1.0.7+extra", "2.0.0"] {
                assert_eq!(
                    crate_summary(rows.as_bytes(), "fixture", version),
                    Err(Failure::DuplicateIdentity)
                );
            }
        }
        let report =
            crate_summary(second.to_string().as_bytes(), "fixture", "1.0.7+extra").unwrap();
        assert_eq!(report["version"], "1.0.7+extra");
        assert_eq!(report["archive_bytes_verified"], false);
        assert_eq!(
            crate_summary(second.to_string().as_bytes(), "fixture", "1.0.7"),
            Err(Failure::NotFound)
        );
        for schema in [0, 3, u32::MAX] {
            let mut unknown = second.clone();
            unknown["v"] = schema.into();
            let rows = format!("{first}\n{unknown}");
            assert_eq!(
                crate_summary(rows.as_bytes(), "fixture", "1.0.7"),
                Err(Failure::SearchIncomplete)
            );
        }
        for schema in [Value::Null, json!("2"), json!(-1)] {
            let mut malformed = second.clone();
            malformed["v"] = schema;
            assert_eq!(
                crate_summary(malformed.to_string().as_bytes(), "fixture", "1.0.7+extra"),
                Err(Failure::Malformed)
            );
        }
        second["vers"] = "1.0.7-alpha".into();
        let rows = format!("{first}\n{second}");
        let report = crate_summary(rows.as_bytes(), "fixture", "1.0.7").unwrap();
        assert_eq!(report["version"], "1.0.7");
        assert_eq!(report["installation_verified"], false);
    }

    #[test]
    fn registry_exact_identity_yank_revision_and_checksum_metadata() {
        assert_eq!(index_path("A"), "1/a");
        assert_eq!(index_path("ab"), "2/ab");
        assert_eq!(index_path("abc"), "3/a/abc");
        assert_eq!(index_path("Cargo"), "ca/rg/cargo");
        assert!(!valid_crate("../bad", "1.0.0"));
        assert!(!valid_brew("formula", "../bad"));
        let row = json!({"name":"fixture","vers":"1.0.0","cksum":"a".repeat(64),"yanked":true});
        let report = crate_summary(row.to_string().as_bytes(), "fixture", "1.0.0").unwrap();
        assert_eq!(report["yanked"], true);
        assert_eq!(report["installation_verified"], false);
        assert_eq!(
            crate_summary(row.to_string().as_bytes(), "fixture", "2.0.0"),
            Err(Failure::NotFound)
        );
        let duplicate = format!("{row}\n{row}");
        assert_eq!(
            crate_summary(duplicate.as_bytes(), "fixture", "1.0.0"),
            Err(Failure::DuplicateIdentity)
        );
        let formula = json!({
            "name":"fixture","tap":"homebrew/core","versions":{"stable":"2.0.0"},
            "revision":2,"bottle":{"stable":{"rebuild":3,"files":{
                "arm64_linux":{"sha256":"b".repeat(64)}
            }}}
        });
        let report = brew_summary(formula.to_string().as_bytes(), "formula", "fixture").unwrap();
        assert_eq!(report["tap"], "homebrew/core");
        assert_eq!(report["revision"], 2);
        assert_eq!(report["bottle_rebuild"], 3);
        assert_eq!(report["bottles"][0]["platform"], "arm64_linux");
        assert_eq!(report["artifact_bytes_verified"], false);
        assert_eq!(
            brew_summary(formula.to_string().as_bytes(), "formula", "other"),
            Err(Failure::EvidenceChanged)
        );
        let cask =
            json!({"token":"fixture","tap":"homebrew/cask","version":"latest","sha256":"no_check"});
        let report = brew_summary(cask.to_string().as_bytes(), "cask", "fixture").unwrap();
        assert_eq!(report["declared_source_sha256"], Value::Null);
        assert_eq!(report["tap"], "homebrew/cask");
        assert_eq!(report["platform_variations_resolved"], false);
        let mut custom = formula.clone();
        custom["tap"] = "fixture/custom".into();
        assert_eq!(
            brew_summary(custom.to_string().as_bytes(), "formula", "fixture"),
            Err(Failure::EvidenceChanged)
        );
        let mut wrong_kind = cask.clone();
        wrong_kind["tap"] = "homebrew/core".into();
        assert_eq!(
            brew_summary(wrong_kind.to_string().as_bytes(), "cask", "fixture"),
            Err(Failure::EvidenceChanged)
        );
    }
}
