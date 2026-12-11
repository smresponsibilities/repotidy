//! Bounded Git LFS basic download protocol. No upload, custom transfer,
//! redirects, arbitrary hosts or ambient credentials.
use crate::backup_stream::StreamError;
use reqwest::blocking::Client;
use reqwest::header::{HeaderName, HeaderValue, ACCEPT, CONTENT_TYPE};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

pub(crate) const MAX_POINTERS: usize = 1000;
const MEDIA: &str = "application/vnd.git-lfs+json";
const MAX_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Eq, PartialEq, Serialize)]
pub(crate) struct Pointer {
    oid: String,
    size: u64,
}

fn hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}

pub(crate) fn parse_pointer(bytes: &[u8]) -> Result<Option<Pointer>, StreamError> {
    let prefix = b"version https://git-lfs.github.com/spec/";
    if !bytes.starts_with(prefix) {
        return Ok(None);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| StreamError::Invalid)?;
    let mut lines = text.lines();
    if lines.next() != Some("version https://git-lfs.github.com/spec/v1") {
        return Err(StreamError::Invalid);
    }
    let oid = lines
        .next()
        .and_then(|line| line.strip_prefix("oid sha256:"))
        .filter(|oid| hex(oid))
        .ok_or(StreamError::Invalid)?;
    let size = lines
        .next()
        .and_then(|line| line.strip_prefix("size "))
        .and_then(|size| size.parse::<u64>().ok())
        .ok_or(StreamError::Invalid)?;
    if lines.next().is_some() || size > MAX_BYTES {
        return Err(StreamError::Invalid);
    }
    Ok(Some(Pointer {
        oid: oid.into(),
        size,
    }))
}

pub(crate) fn insert_pointer(
    rows: &mut BTreeMap<String, u64>,
    pointer: Pointer,
) -> Result<(), StreamError> {
    if rows
        .insert(pointer.oid, pointer.size)
        .is_some_and(|old| old != pointer.size)
        || rows.len() > MAX_POINTERS
    {
        return Err(StreamError::Invalid);
    }
    Ok(())
}

#[derive(Deserialize)]
struct Batch {
    transfer: Option<String>,
    objects: Vec<Object>,
}

#[derive(Deserialize)]
struct Object {
    oid: String,
    size: u64,
    error: Option<serde_json::Value>,
    actions: Option<Actions>,
}

#[derive(Deserialize)]
struct Actions {
    download: Action,
}

#[derive(Deserialize)]
struct Action {
    href: String,
    #[serde(default)]
    header: BTreeMap<String, String>,
}

fn checked_url(href: &str) -> Result<Url, StreamError> {
    let url = Url::parse(href).map_err(|_| StreamError::Invalid)?;
    if url.scheme() != "https"
        || !matches!(
            url.host_str(),
            Some(
                "github.com"
                    | "lfs.github.com"
                    | "github-cloud.githubusercontent.com"
                    | "github-cloud.s3.amazonaws.com"
            )
        )
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err(StreamError::Invalid);
    }
    Ok(url)
}

fn validated_batch(
    batch: Batch,
    wanted: &BTreeMap<String, u64>,
) -> Result<Vec<(Object, Url)>, StreamError> {
    if batch
        .transfer
        .as_deref()
        .is_some_and(|kind| kind != "basic")
        || batch.objects.len() != wanted.len()
    {
        return Err(StreamError::Invalid);
    }
    let mut seen = BTreeSet::new();
    let mut result = Vec::new();
    for object in batch.objects {
        if object.error.is_some()
            || wanted.get(&object.oid) != Some(&object.size)
            || !seen.insert(object.oid.clone())
        {
            return Err(StreamError::Invalid);
        }
        let action = &object
            .actions
            .as_ref()
            .ok_or(StreamError::Invalid)?
            .download;
        let url = checked_url(&action.href)?;
        for key in action.header.keys() {
            // A signed URL is preferred. Permit only provider download auth,
            // never cookies, Host, proxy or connection overrides.
            if !key.eq_ignore_ascii_case("authorization")
                || !matches!(url.host_str(), Some("github.com" | "lfs.github.com"))
            {
                return Err(StreamError::Invalid);
            }
        }
        if action.header.len() > 1 {
            return Err(StreamError::Invalid);
        }
        result.push((object, url));
    }
    Ok(result)
}

pub(crate) fn download(
    path: &str,
    authorization: &str,
    wanted: &BTreeMap<String, u64>,
    destination: &Path,
) -> Result<(), StreamError> {
    if !crate::inventory::valid_path(path)
        || wanted.len() > MAX_POINTERS
        || wanted.keys().any(|oid| !hex(oid))
        || wanted
            .values()
            .try_fold(0u64, |total, size| total.checked_add(*size))
            .is_none_or(|total| total > MAX_BYTES)
    {
        return Err(StreamError::Oversized);
    }
    let auth = authorization
        .strip_prefix("Authorization: ")
        .ok_or(StreamError::Invalid)?;
    let mut auth = HeaderValue::from_str(auth).map_err(|_| StreamError::Invalid)?;
    auth.set_sensitive(true);
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .no_proxy()
        .referer(false)
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| StreamError::Recovery)?;
    fs::create_dir(destination).map_err(|_| StreamError::Io)?;
    let deadline = Instant::now() + Duration::from_secs(120);
    let endpoint = format!("https://github.com/{path}.git/info/lfs/objects/batch");
    let rows: Vec<_> = wanted.iter().collect();
    for chunk in rows.chunks(50) {
        let request: BTreeMap<_, _> = chunk
            .iter()
            .map(|(oid, size)| ((*oid).clone(), **size))
            .collect();
        let objects: Vec<_> = request
            .iter()
            .map(|(oid, size)| serde_json::json!({"oid":oid,"size":size}))
            .collect();
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(StreamError::Recovery);
        }
        let response = client
            .post(&endpoint)
            .timeout(remaining.min(Duration::from_secs(30)))
            .header(reqwest::header::AUTHORIZATION, auth.clone())
            .header(ACCEPT, MEDIA)
            .header(CONTENT_TYPE, MEDIA)
            .json(&serde_json::json!({"operation":"download","transfers":["basic"],"objects":objects}))
            .send()
            .map_err(|_| StreamError::Recovery)?;
        if response.status().as_u16() != 200 {
            return Err(StreamError::Recovery);
        }
        let mut bytes = zeroize::Zeroizing::new(Vec::new());
        response
            .take(4 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| StreamError::Recovery)?;
        if bytes.len() > 4 * 1024 * 1024 {
            return Err(StreamError::Oversized);
        }
        let batch = serde_json::from_slice(&bytes).map_err(|_| StreamError::Invalid)?;
        for (object, url) in validated_batch(batch, &request)? {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(StreamError::Recovery);
            }
            let action = object.actions.ok_or(StreamError::Invalid)?.download;
            let mut get = client
                .get(url)
                .timeout(remaining.min(Duration::from_secs(30)));
            for (key, value) in action.header {
                let key =
                    HeaderName::from_bytes(key.as_bytes()).map_err(|_| StreamError::Invalid)?;
                let mut value = HeaderValue::from_str(&value).map_err(|_| StreamError::Invalid)?;
                value.set_sensitive(true);
                get = get.header(key, value);
            }
            // Never attach the original PAT to a provider-directed URL.
            let response = get.send().map_err(|_| StreamError::Recovery)?;
            if response.status().as_u16() != 200
                || response
                    .content_length()
                    .is_some_and(|len| len != object.size)
            {
                return Err(StreamError::Recovery);
            }
            let folder = destination.join(&object.oid[..2]).join(&object.oid[2..4]);
            fs::create_dir_all(&folder).map_err(|_| StreamError::Io)?;
            let mut staged =
                tempfile::NamedTempFile::new_in(&folder).map_err(|_| StreamError::Io)?;
            let mut bounded = response.take(object.size + 1);
            let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
            let mut buffer = zeroize::Zeroizing::new(vec![0u8; 64 * 1024]);
            let mut total = 0u64;
            loop {
                let n = bounded
                    .read(&mut buffer)
                    .map_err(|_| StreamError::Recovery)?;
                if n == 0 {
                    break;
                }
                total += n as u64;
                if total > object.size || Instant::now() >= deadline {
                    return Err(StreamError::Oversized);
                }
                digest.update(&buffer[..n]);
                staged
                    .write_all(&buffer[..n])
                    .map_err(|_| StreamError::Io)?;
            }
            let actual: String = digest
                .finish()
                .as_ref()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            if total != object.size || actual != object.oid {
                return Err(StreamError::Authentication);
            }
            staged.as_file().sync_all().map_err(|_| StreamError::Io)?;
            staged
                .persist_noclobber(folder.join(&object.oid))
                .map_err(|_| StreamError::Io)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lfs_pointer_and_batch_refuse_conflicts_and_hostile_destinations() {
        let oid = "a".repeat(64);
        let pointer =
            format!("version https://git-lfs.github.com/spec/v1\noid sha256:{oid}\nsize 3\n");
        let mut wanted = BTreeMap::new();
        insert_pointer(
            &mut wanted,
            parse_pointer(pointer.as_bytes()).unwrap().unwrap(),
        )
        .unwrap();
        assert_eq!(wanted[&oid], 3);
        assert!(insert_pointer(
            &mut wanted.clone(),
            Pointer {
                oid: oid.clone(),
                size: 4
            }
        )
        .is_err());
        assert_eq!(parse_pointer(b"ordinary blob").unwrap(), None);
        assert!(parse_pointer(b"version https://git-lfs.github.com/spec/v2\n").is_err());
        for (href, allowed) in [
            (
                "https://github-cloud.githubusercontent.com/fixture?sig=x",
                true,
            ),
            ("https://github.com.evil.invalid/fixture", false),
            ("http://github.com/fixture", false),
            ("https://github.com@evil.invalid/fixture", false),
            ("https://github.com:444/fixture", false),
        ] {
            let batch = serde_json::json!({"transfer":"basic","objects":[{"oid":oid,"size":3,
                "actions":{"download":{"href":href}}}]});
            assert_eq!(
                validated_batch(serde_json::from_value(batch).unwrap(), &wanted).is_ok(),
                allowed
            );
        }
    }
}
