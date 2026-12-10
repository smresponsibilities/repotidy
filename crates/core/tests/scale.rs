//! Measured deterministic scale workloads; no live network or user repos.
use repotidy_core::inventory::{
    scan, Continuation, Failure, Page, ReadPages, RepoId, Repository, Scope,
};
use repotidy_core::retention::{
    evaluate, Classification, Evidence, Input, Protection, Verdict, GATES,
};
use std::collections::BTreeSet;
use std::time::Instant;

struct Fixture {
    size: usize,
    requests: usize,
    fail_at: Option<usize>,
}

impl ReadPages for Fixture {
    fn page(&mut self, scope: &Scope, cursor: Option<&str>) -> Result<Page, Failure> {
        self.requests += 1;
        if self.fail_at == Some(self.requests) {
            return Err(Failure::RateLimited);
        }
        let start = match cursor {
            None => 0,
            Some(value) => value.parse::<usize>().map_err(|_| Failure::MissingCursor)?,
        };
        if start >= self.size {
            return Err(Failure::Malformed);
        }
        let end = (start + 100).min(self.size);
        Ok(Page {
            repositories: (start..end)
                .map(|i| Repository {
                    id: RepoId::new(scope.actor.host(), i as u64 + 10).unwrap(),
                    path: format!("fixture/repo-{i}"),
                    fork: true,
                    archived: false,
                })
                .collect(),
            continuation: if end == self.size {
                Continuation::End
            } else {
                Continuation::Next(end.to_string())
            },
        })
    }
}

fn scope() -> Scope {
    Scope {
        actor: RepoId::new("github.com", 1).unwrap(),
        selection: 1,
    }
}

fn input(id: &RepoId) -> Input {
    let head = "a".repeat(40);
    let scope = "synthetic-scale-only";
    let revision = "fixture-v2";
    Input {
        target: id.clone(),
        head: head.clone(),
        scope: scope.into(),
        revision: revision.into(),
        protections: BTreeSet::new(),
        evidence: GATES
            .iter()
            .map(|&gate| Evidence {
                gate,
                target: id.clone(),
                head: head.clone(),
                revision: revision.into(),
                verdict: Verdict::Pass,
                id: format!("fixture-{gate:?}"),
                scope: scope.into(),
                observed_at: 10,
                expires_at: 100,
                justification: None,
            })
            .collect(),
    }
}

#[test]
fn synthetic_inventory_and_retention_at_three_scales() {
    for size in [10usize, 100, 1000] {
        let mut fixture = Fixture {
            size,
            requests: 0,
            fail_at: None,
        };
        let start = Instant::now();
        let inventory = scan(&mut fixture, scope(), 20);
        let scan_us = start.elapsed().as_micros();
        assert!(inventory.complete());
        assert_eq!(inventory.repositories.len(), size);
        assert_eq!(fixture.requests, size.div_ceil(100));
        let start = Instant::now();
        let mut candidates = 0;
        let mut protected = 0;
        for (i, id) in inventory.repositories.keys().enumerate() {
            let mut evidence = input(id);
            if i % 10 == 0 {
                evidence.protections.insert(Protection::ActivePull);
            }
            let decision = evaluate(&evidence, 20);
            match decision.classification {
                Classification::PreliminaryCandidate => {
                    assert!(decision.plan_sha256.is_some());
                    candidates += 1;
                }
                Classification::Protected => {
                    assert!(decision.plan_sha256.is_none());
                    protected += 1;
                }
                other => panic!("unexpected synthetic classification: {other:?}"),
            }
        }
        let retention_us = start.elapsed().as_micros();
        assert_eq!(protected, size / 10);
        assert_eq!(candidates + protected, size);
        println!("RT_SCALE {{\"size\":{size},\"requests\":{},\"scan_us\":{scan_us},\"retention_us\":{retention_us},\"preliminary\":{candidates},\"protected\":{protected},\"scope\":\"synthetic\"}}", fixture.requests);
    }
}

#[test]
fn large_partial_scan_preserves_positive_rows_and_never_completes() {
    let mut fixture = Fixture {
        size: 1000,
        requests: 0,
        fail_at: Some(4),
    };
    let inventory = scan(&mut fixture, scope(), 20);
    assert_eq!(inventory.failure, Some(Failure::RateLimited));
    assert!(!inventory.complete());
    assert_eq!(inventory.repositories.len(), 300);
    assert_eq!(fixture.requests, 4);
    println!("RT_SCALE_PARTIAL {{\"requested\":1000,\"retained\":300,\"requests\":4,\"complete\":false}}");
}
