//! Offline comparison of the same synthetic gh-dash rows, not live advice.
use repotidy_core::attention::{recommend, Actor, Check, Observation, Pull, Review, Stack, State};
use serde_json::{json, Value};
use std::io::Read;

fn main() {
    let mut bytes = Vec::new();
    std::io::stdin()
        .take(1024 * 1024)
        .read_to_end(&mut bytes)
        .unwrap();
    let fixture: Value = serde_json::from_slice(&bytes).unwrap();
    let rows = fixture["data"]["search"]["nodes"].as_array().unwrap();
    assert!(matches!(rows.len(), 4 | 8));
    let mut results = Vec::new();
    for row in rows {
        let head = "a".repeat(40);
        let review = match row["reviewDecision"].as_str().unwrap() {
            "REVIEW_REQUIRED" => Review::Waiting,
            "CHANGES_REQUESTED" => Review::ChangesRequested,
            "APPROVED" => Review::Approved,
            _ => Review::Unknown,
        };
        let context = &row["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"]
            ["nodes"][0];
        let check = match (context["status"].as_str(), context["conclusion"].as_str()) {
            (Some("COMPLETED"), Some("SUCCESS")) => Check::Passed,
            (Some("COMPLETED"), Some("FAILURE")) => Check::Failed(Actor::Unknown),
            (Some("IN_PROGRESS" | "QUEUED"), None) => Check::Running,
            _ => Check::Unknown,
        };
        let mut pull = Pull {
            state: State::Open,
            observed_at: 95,
            head: Some(head.clone()),
            draft: row["isDraft"].as_bool().unwrap(),
            wants_ready: false,
            conflict: match row["mergeable"].as_str() {
                Some("CONFLICTING") => Some(true),
                Some("MERGEABLE") => Some(false),
                _ => None,
            },
            stack: Stack::Unknown,
            review: Some(Observation {
                value: review,
                head: head.clone(),
                observed_at: 95,
            }),
            check: Some(Observation {
                value: check,
                head: head.clone(),
                observed_at: 95,
            }),
            unresolved_contributor_request: None,
        };
        // The competitor fixture cannot establish stack/thread coverage.
        let strict = recommend(&pull, 100, 20);
        // Separately label the counterfactual where that coverage is supplied.
        pull.stack = Stack::Clear;
        pull.unresolved_contributor_request = Some(Observation {
            value: false,
            head,
            observed_at: 95,
        });
        let controlled = recommend(&pull, 100, 20);
        results.push(json!({
            "number":row["number"],
            "strict_actor":format!("{:?}",strict.actor),
            "strict_reason":format!("{:?}",strict.reason),
            "controlled_actor":format!("{:?}",controlled.actor),
            "controlled_reason":format!("{:?}",controlled.reason),
            "controlled_source":format!("{:?}",controlled.source),
            "remote_mutation":false
        }));
    }
    println!("{}", json!({"rows":results,"live_authority":false}));
}
