use repotidy_core::inventory::{
    scan, Continuation, Failure, Page, ReadPages, RepoId, Repository, ScanSession, Scope,
};
use std::collections::VecDeque;

struct Mock {
    pages: VecDeque<Result<Page, Failure>>,
    requests: Vec<(Scope, Option<String>)>,
}

impl ReadPages for Mock {
    fn page(&mut self, scope: &Scope, cursor: Option<&str>) -> Result<Page, Failure> {
        self.requests
            .push((scope.clone(), cursor.map(str::to_owned)));
        self.pages.pop_front().expect("unexpected request")
    }
}

fn scope(selection: u64) -> Scope {
    Scope {
        actor: RepoId::new("github.com", 9999).unwrap(),
        selection,
    }
}

fn repo(id: u64) -> Repository {
    Repository {
        id: RepoId::new("github.com", id).unwrap(),
        path: format!("fixture/repo-{id}"),
        fork: id.is_multiple_of(2),
        archived: false,
    }
}

fn page(ids: std::ops::Range<u64>, continuation: Continuation) -> Result<Page, Failure> {
    Ok(Page {
        repositories: ids.map(repo).collect(),
        continuation,
    })
}

fn mock(pages: Vec<Result<Page, Failure>>) -> Mock {
    Mock {
        pages: pages.into(),
        requests: Vec::new(),
    }
}

#[test]
fn inventory_sizes_and_exact_cursor_trace() {
    for count in [0, 1, 100, 101, 1000] {
        let mut pages = Vec::new();
        let mut start = 1;
        loop {
            let end = (start + 100).min(count + 1);
            let next = if end > count {
                Continuation::End
            } else {
                Continuation::Next(end.to_string())
            };
            pages.push(page(start..end, next));
            if end > count {
                break;
            }
            start = end;
        }
        let expected_pages = pages.len();
        let mut provider = mock(pages);
        let result = scan(&mut provider, scope(1), 20);
        assert!(result.complete());
        assert_eq!(result.repositories.len() as u64, count);
        assert_eq!(result.pages, expected_pages);
        assert_eq!(provider.requests.len(), expected_pages);
        assert_eq!(provider.requests[0].1, None);
        for (i, request) in provider.requests.iter().enumerate().skip(1) {
            assert_eq!(request.1, Some((i * 100 + 1).to_string()));
            assert_eq!(request.0, scope(1));
        }
    }
}

#[test]
fn interruption_preserves_observed_rows() {
    for failure in [
        Failure::Unauthorized,
        Failure::Forbidden,
        Failure::NotFound,
        Failure::RateLimited,
        Failure::Unavailable,
        Failure::Malformed,
        Failure::Cancelled,
    ] {
        let mut provider = mock(vec![
            page(1..101, Continuation::Next("next".into())),
            Err(failure),
        ]);
        let result = scan(&mut provider, scope(1), 20);
        assert_eq!(result.failure, Some(failure));
        assert_eq!(result.repositories.len(), 100);
        assert!(!result.complete());
        assert_eq!(provider.requests.len(), 2);
    }
}

#[test]
fn missing_and_repeated_cursors_fail_closed() {
    for continuation in [
        Continuation::Missing,
        Continuation::Next(String::new()),
        Continuation::Next("x".repeat(2049)),
    ] {
        let mut provider = mock(vec![page(1..2, continuation)]);
        assert_eq!(
            scan(&mut provider, scope(1), 20).failure,
            Some(Failure::MissingCursor)
        );
    }
    let mut provider = mock(vec![
        page(1..2, Continuation::Next("again".into())),
        page(2..3, Continuation::Next("again".into())),
    ]);
    assert_eq!(
        scan(&mut provider, scope(1), 20).failure,
        Some(Failure::RepeatedCursor)
    );
    assert_eq!(provider.requests.len(), 2);
}

#[test]
fn duplicate_identity_is_not_silently_overwritten() {
    let mut renamed = repo(1);
    renamed.path = "fixture/new-name".into();
    let mut provider = mock(vec![
        page(1..2, Continuation::Next("next".into())),
        Ok(Page {
            repositories: vec![renamed],
            continuation: Continuation::End,
        }),
    ]);
    let result = scan(&mut provider, scope(1), 20);
    assert_eq!(result.failure, Some(Failure::DuplicateIdentity));
    assert_eq!(
        result.repositories.values().next().unwrap().path,
        "fixture/repo-1"
    );
}

#[test]
fn budget_never_implies_terminal_page() {
    let mut provider = mock(vec![page(1..2, Continuation::Next("next".into()))]);
    assert_eq!(
        scan(&mut provider, scope(1), 1).failure,
        Some(Failure::PageBudget)
    );
    assert_eq!(provider.requests.len(), 1);
    let mut empty = mock(vec![]);
    assert_eq!(
        scan(&mut empty, scope(1), 0).failure,
        Some(Failure::PageBudget)
    );
    assert!(empty.requests.is_empty());
}

#[test]
fn identity_is_host_qualified_and_not_path_based() {
    assert_eq!(RepoId::new("GITHUB.COM", 1), RepoId::new("github.com", 1));
    assert_ne!(RepoId::new("github.com", 1), RepoId::new("example.org", 1));
    assert_ne!(RepoId::new("github.com", 1), RepoId::new("github.com", 2));
    for host in ["", "https://github.com", "a..b", "-a", "a/b", "a:443"] {
        assert!(RepoId::new(host, 1).is_none());
    }
    assert!(RepoId::new("github.com", 0).is_none());
}

#[test]
fn scope_switch_and_wrong_host_do_not_mix_observations() {
    let mut provider = mock(vec![
        page(1..2, Continuation::End),
        page(2..3, Continuation::End),
    ]);
    let a = scan(&mut provider, scope(1), 1);
    let b = scan(&mut provider, scope(2), 1);
    assert_ne!(a.scope, b.scope);
    assert_ne!(a.repositories, b.repositories);
    let mut other = repo(3);
    other.id = RepoId::new("example.org", 3).unwrap();
    let mut provider = mock(vec![Ok(Page {
        repositories: vec![other],
        continuation: Continuation::End,
    })]);
    assert_eq!(
        scan(&mut provider, scope(1), 1).failure,
        Some(Failure::WrongHost)
    );
}

#[test]
fn unsafe_path_is_rejected_as_data() {
    for path in [
        "../repo",
        "owner/repo/extra",
        "owner/.",
        "owner/repo?token=abc",
    ] {
        let mut record = repo(1);
        record.path = path.into();
        let mut provider = mock(vec![Ok(Page {
            repositories: vec![record],
            continuation: Continuation::End,
        })]);
        assert_eq!(
            scan(&mut provider, scope(1), 1).failure,
            Some(Failure::InvalidPath)
        );
    }
}

#[test]
fn checkpoint_replays_prefix_and_continues_without_repeating_requests() {
    let mut provider = mock(vec![
        page(1..3, Continuation::Next("next".into())),
        page(3..5, Continuation::Next("last".into())),
        page(5..6, Continuation::End),
    ]);
    let mut session = ScanSession::new(&mut provider, scope(1));
    let result = session.advance(1);
    assert_eq!(result.failure, Some(Failure::PageBudget));
    let saved = vec![repo(2), repo(1)];
    assert!(session.prefix_matches(&scope(1), 1, &saved));
    assert!(!session.prefix_matches(&scope(2), 1, &saved));
    assert!(!session.prefix_matches(&scope(1), 2, &saved));
    assert!(!session.prefix_matches(&scope(1), 1, &[repo(1), repo(1)]));
    let mut changed = saved.clone();
    changed[0].archived = true;
    assert!(!session.prefix_matches(&scope(1), 1, &changed));
    assert_eq!(session.advance(1).repositories.len(), 4);
    assert!(session.advance(1).complete());
    assert!(session.advance(10).complete());
    assert_eq!(session.finish().repositories.len(), 5);
    assert_eq!(provider.requests.len(), 3);
    assert_eq!(provider.requests[1].1.as_deref(), Some("next"));
    assert_eq!(provider.requests[2].1.as_deref(), Some("last"));
}

#[test]
fn checkpoint_never_resumes_provider_failure_or_invalid_cursor() {
    for failure in [
        Failure::RateLimited,
        Failure::PageBudget,
        Failure::Forbidden,
    ] {
        let mut provider = mock(vec![
            page(1..2, Continuation::Next("next".into())),
            Err(failure),
        ]);
        let mut session = ScanSession::new(&mut provider, scope(1));
        session.advance(1);
        assert_eq!(session.advance(1).failure, Some(failure));
        assert!(!session.prefix_matches(&scope(1), 1, &[repo(1)]));
        assert_eq!(session.advance(10).failure, Some(failure));
        assert_eq!(session.finish().repositories.len(), 1);
        assert_eq!(provider.requests.len(), 2);
    }
    let mut provider = mock(vec![
        page(1..2, Continuation::Next("next".into())),
        page(2..3, Continuation::Next("next".into())),
    ]);
    let mut session = ScanSession::new(&mut provider, scope(1));
    session.advance(1);
    assert_eq!(session.advance(1).failure, Some(Failure::RepeatedCursor));
    assert_eq!(session.advance(10).failure, Some(Failure::RepeatedCursor));
    assert_eq!(session.finish().pages, 2);
    assert_eq!(provider.requests.len(), 2);
}

#[test]
fn path_collision_and_invalid_scope_never_turn_partial_into_complete() {
    let mut duplicate_path = repo(2);
    duplicate_path.path = "FIXTURE/REPO-1".into();
    let mut provider = mock(vec![
        page(1..2, Continuation::Next("next".into())),
        Ok(Page {
            repositories: vec![duplicate_path],
            continuation: Continuation::End,
        }),
    ]);
    let result = scan(&mut provider, scope(1), 10);
    assert_eq!(result.failure, Some(Failure::DuplicateIdentity));
    assert_eq!(result.repositories.len(), 1);
    assert_eq!(result.json()["completeness"], "partial");
    assert_eq!(result.json()["remote_mutation"], false);
    assert_eq!(provider.requests.len(), 2);

    let mut provider = mock(vec![]);
    assert_eq!(
        scan(&mut provider, scope(0), 10).failure,
        Some(Failure::Forbidden)
    );
    assert!(provider.requests.is_empty());

    let mut provider = mock(vec![page(
        1..2,
        Continuation::Next("bad\nsecret-cursor".into()),
    )]);
    let result = scan(&mut provider, scope(1), 10);
    assert_eq!(result.failure, Some(Failure::MissingCursor));
    assert_eq!(result.repositories.len(), 1);
    assert!(!result.json().to_string().contains("secret-cursor"));
    assert_eq!(provider.requests.len(), 1);
}
