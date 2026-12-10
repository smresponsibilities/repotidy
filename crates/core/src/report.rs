//! Offline, static HTML evidence report. No executable scripts, network calls,
//! credentials, authorization, or remote mutation. All external text escaped.
use crate::snapshots::Snapshot;
use std::fmt::Write;

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn render(snapshot: &Snapshot, synthetic: bool) -> String {
    let scope = if synthetic {
        "Synthetic demonstration"
    } else {
        "Historical inventory"
    };
    let mut html = format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<title>RepoTidy — {scope}</title>
<style>
:root{{color-scheme:light dark;font:16px/1.6 system-ui,sans-serif}}
body{{max-width:72rem;margin:0 auto;padding:clamp(1rem,4vw,3rem)}}
header{{border-bottom:1px solid #888;padding-bottom:1rem}}h1{{line-height:1.2;margin:.25rem 0}}
.notice{{border-left:4px solid #b78027;padding:.75rem 1rem;background:rgba(183,128,39,.12)}}
dl{{display:grid;grid-template-columns:repeat(auto-fit,minmax(10rem,1fr));gap:1rem}}
dt{{font-size:.875rem}}dd{{font-weight:650;font-size:1.25rem;margin:0;overflow-wrap:anywhere}}
.scroll{{overflow-x:auto}}table{{width:100%;border-collapse:collapse;text-align:left}}
th,td{{padding:.65rem;border-bottom:1px solid #888;overflow-wrap:anywhere}}td:first-child{{max-width:28rem}}
footer{{margin-top:2rem;font-size:.875rem}}
</style></head><body><header><p>REPOTIDY / READ-ONLY EVIDENCE</p><h1>{scope}</h1><p>Repository lifecycle inventory</p></header>
<main><p class="notice" role="status" id="authority">Not live authority. No deletion eligibility or remote mutation is established.</p>
<dl><div><dt>Repositories</dt><dd id="count">{}</dd></div><div><dt>Source coverage</dt><dd id="coverage">{}</dd></div>
<div><dt>Observed at (Unix seconds)</dt><dd>{}</dd></div><div><dt>Actor ID / selection</dt><dd>{} / {}</dd></div></dl>
<h2>Repository observations</h2><div class="scroll" tabindex="0" aria-label="Scrollable repository observations"><table><thead><tr><th scope="col">Repository</th><th scope="col">Stable ID</th><th scope="col">Fork</th><th scope="col">Archived</th></tr></thead><tbody>"#,
        snapshot.repositories.len(),
        if snapshot.failure.is_some() {
            "Partial"
        } else {
            "Complete within selected source scope"
        },
        snapshot.observed_at,
        snapshot.scope.actor.provider_id(),
        snapshot.scope.selection
    );
    for repo in &snapshot.repositories {
        let _ = write!(
            html,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            escape(&repo.path),
            repo.id.provider_id(),
            if repo.fork { "Yes" } else { "No" },
            if repo.archived { "Yes" } else { "No" }
        );
    }
    html.push_str("</tbody></table></div>");
    if let Some(failure) = snapshot.failure {
        let _ = write!(
            html,
            "<p id=\"warning\">Source warning: {}</p>",
            escape(&format!("{failure:?}"))
        );
    }
    html.push_str("</main><footer>Offline report. No external requests. No account token is included.</footer></body></html>");
    html
}

pub fn demo() -> Snapshot {
    use crate::inventory::{Failure, RepoId, Repository, Scope};
    Snapshot {
        scope: Scope {
            actor: RepoId::new("github.com", 1).unwrap(),
            selection: 1,
        },
        observed_at: 1,
        pages: 1,
        failure: Some(Failure::RateLimited),
        repositories: vec![
            Repository {
                id: RepoId::new("github.com", 2).unwrap(),
                path: "fixture/active-fork".into(),
                fork: true,
                archived: false,
            },
            Repository {
                id: RepoId::new("github.com", 3).unwrap(),
                path: "fixture/archived-project".into(),
                fork: false,
                archived: true,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_escapes_untrusted_text_and_discloses_partial_authority() {
        let mut s = demo();
        s.repositories[0].path = "<script>alert('fixture')</script>".into();
        let html = render(&s, false);
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("Not live authority"));
        assert!(html.contains("RateLimited"));
        assert!(html.contains("default-src 'none'"));
    }
}
