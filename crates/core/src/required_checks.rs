//! Conservative matching of independently retrieved exact-head check policy.
//! A caller-supplied policy is not evidence of branch protection.
use crate::Evidence;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Requirement {
    pub context: String,
    pub app_id: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct CheckRow {
    pub context: String,
    pub app_id: Option<u64>,
    pub head: String,
    pub success: Evidence,
}

/// No inferred requirements, no empty-policy pass, no ambiguous duplicates.
/// App-bound requirements cannot be satisfied by an unrelated app/status.
pub fn reconcile(
    exact_head: &str,
    policy: Option<&[Requirement]>,
    rows: &[CheckRow],
    complete_observation: bool,
) -> Evidence {
    let Some(policy) = policy else {
        return Evidence::Unknown;
    };
    if !complete_observation
        || exact_head.len() != 40
        || !exact_head.bytes().all(|b| b.is_ascii_hexdigit())
        || policy.is_empty()
        || policy.len() > 1000
        || rows.len() > 10000
    {
        return Evidence::Unknown;
    }
    let mut unique = BTreeSet::new();
    let mut unknown = false;
    for requirement in policy {
        if requirement.context.is_empty()
            || requirement.context.len() > 512
            || requirement.app_id == Some(0)
            || !unique.insert(requirement)
        {
            return Evidence::Unknown;
        }
        let mut matching = rows.iter().filter(|row| {
            row.context == requirement.context
                && row.head.eq_ignore_ascii_case(exact_head)
                && requirement.app_id.is_none_or(|id| row.app_id == Some(id))
        });
        let Some(row) = matching.next() else {
            unknown = true;
            continue;
        };
        if matching.next().is_some() {
            unknown = true;
            continue;
        }
        match row.success {
            Evidence::Fail => return Evidence::Fail,
            Evidence::Unknown => unknown = true,
            Evidence::Pass => {}
        }
    }
    if unknown {
        Evidence::Unknown
    } else {
        Evidence::Pass
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_app_exact_head_and_complete_policy_are_conjunctive() {
        let head = "a".repeat(40);
        let policy = [Requirement {
            context: "native".into(),
            app_id: Some(7),
        }];
        let mut row = CheckRow {
            context: "native".into(),
            app_id: Some(7),
            head: head.clone(),
            success: Evidence::Pass,
        };
        assert_eq!(
            reconcile(&head, Some(&policy), std::slice::from_ref(&row), true),
            Evidence::Pass
        );
        assert_eq!(
            reconcile(&head, None, std::slice::from_ref(&row), true),
            Evidence::Unknown
        );
        assert_eq!(
            reconcile(&head, Some(&policy), &[row.clone(), row.clone()], true),
            Evidence::Unknown
        );
        row.app_id = Some(8);
        assert_eq!(
            reconcile(&head, Some(&policy), std::slice::from_ref(&row), true),
            Evidence::Unknown
        );
        row.app_id = Some(7);
        row.head = "b".repeat(40);
        assert_eq!(
            reconcile(&head, Some(&policy), std::slice::from_ref(&row), true),
            Evidence::Unknown
        );
        row.head = head.clone();
        row.success = Evidence::Fail;
        assert_eq!(
            reconcile(&head, Some(&policy), &[row], true),
            Evidence::Fail
        );
    }
}
