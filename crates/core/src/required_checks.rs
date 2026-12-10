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

/// Independently retrieved classic and ruleset check requirements. A successful
/// match is not a merge-readiness verdict (reviews, merge queue and base
/// changes remain separate gates).
#[derive(Debug, Eq, PartialEq)]
pub struct PolicyObservation {
    pub branch: String,
    pub requirements: Vec<Requirement>,
    pub required_workflows_present: bool,
}

#[derive(serde::Deserialize)]
struct ClassicPolicy {
    required_status_checks: Option<ClassicChecks>,
}
#[derive(serde::Deserialize)]
struct ClassicChecks {
    contexts: Vec<String>,
    checks: Vec<ClassicContext>,
}
#[derive(serde::Deserialize)]
struct ClassicContext {
    context: String,
    app_id: Option<i64>,
}
#[derive(serde::Deserialize)]
struct Rule {
    #[serde(rename = "type")]
    kind: String,
    parameters: Option<RuleParameters>,
}
#[derive(serde::Deserialize)]
struct RuleParameters {
    required_status_checks: Option<Vec<RuleContext>>,
}
#[derive(serde::Deserialize)]
struct RuleContext {
    context: String,
    integration_id: Option<u64>,
}

fn collect_policy(
    branch: &str,
    classic: ClassicPolicy,
    rules: Vec<Rule>,
) -> Result<PolicyObservation, crate::inventory::Failure> {
    use crate::inventory::Failure;
    let mut requirements = BTreeSet::new();
    if let Some(classic) = classic.required_status_checks {
        let contexts: BTreeSet<_> = classic.contexts.iter().collect();
        let checks: BTreeSet<_> = classic.checks.iter().map(|row| &row.context).collect();
        if contexts != checks {
            return Err(Failure::Malformed);
        }
        for row in classic.checks {
            let app_id = match row.app_id {
                None | Some(-1) => None,
                Some(id) if id > 0 => Some(id as u64),
                _ => return Err(Failure::Malformed),
            };
            requirements.insert(Requirement {
                context: row.context,
                app_id,
            });
        }
    }
    let mut required_workflows_present = false;
    for rule in rules {
        match rule.kind.as_str() {
            "workflows" => required_workflows_present = true,
            "required_status_checks" => {
                let checks = rule
                    .parameters
                    .and_then(|p| p.required_status_checks)
                    .ok_or(Failure::Malformed)?;
                for row in checks {
                    requirements.insert(Requirement {
                        context: row.context,
                        app_id: row.integration_id,
                    });
                }
            }
            _ => {}
        }
    }
    if requirements.len() > 1000
        || requirements
            .iter()
            .any(|row| row.context.is_empty() || row.context.len() > 512 || row.app_id == Some(0))
    {
        return Err(Failure::Malformed);
    }
    Ok(PolicyObservation {
        branch: branch.into(),
        requirements: requirements.into_iter().collect(),
        required_workflows_present,
    })
}

impl crate::github::Github {
    /// Explicit branch selection. Read both classic protection and effective
    /// rulesets. Permission failures and 404 are never treated as empty policy.
    /// The caller must bind this observation to the exact PR base and recheck
    /// before any decision; this method does not itself prove policy freshness.
    pub fn required_policy(
        &self,
        path: &str,
        branch: &str,
    ) -> Result<PolicyObservation, crate::inventory::Failure> {
        use crate::inventory::{valid_path, Failure};
        if !valid_path(path)
            || branch.is_empty()
            || branch.len() > 255
            || branch.split('/').any(|p| {
                p.is_empty()
                    || p == "."
                    || p == ".."
                    || !p
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            })
        {
            return Err(Failure::InvalidPath);
        }
        let mut classic = self.endpoint(&format!("repos/{path}/branches"))?;
        classic
            .path_segments_mut()
            .map_err(|_| Failure::InvalidPath)?
            .push(branch)
            .push("protection");
        let (classic, _): (ClassicPolicy, _) = self.get(classic)?;
        let mut rules = self.endpoint(&format!("repos/{path}/rules/branches"))?;
        rules
            .path_segments_mut()
            .map_err(|_| Failure::InvalidPath)?
            .push(branch);
        let (rules, headers): (Vec<Rule>, _) = self.get(rules)?;
        if headers.contains_key(reqwest::header::LINK) || rules.len() >= 100 {
            return Err(Failure::PageBudget);
        }
        collect_policy(branch, classic, rules)
    }
}

#[cfg(test)]
mod policy_tests {
    use super::*;

    #[test]
    fn classic_and_effective_rules_preserve_integration_binding() {
        let classic = serde_json::from_str(r#"{"required_status_checks":{"contexts":["native"],"checks":[{"context":"native","app_id":7}]}}"#).unwrap();
        let rules = serde_json::from_str(r#"[{"type":"required_status_checks","parameters":{"required_status_checks":[{"context":"security","integration_id":8}]}},{"type":"workflows","parameters":{}}]"#).unwrap();
        let observed = collect_policy("main", classic, rules).unwrap();
        assert_eq!(observed.requirements.len(), 2);
        assert_eq!(observed.requirements[0].app_id, Some(7));
        assert_eq!(observed.requirements[1].app_id, Some(8));
        assert!(observed.required_workflows_present);
    }

    #[test]
    fn inconsistent_classic_policy_fails_closed() {
        let classic = serde_json::from_str(
            r#"{"required_status_checks":{"contexts":["native"],"checks":[]}}"#,
        )
        .unwrap();
        assert!(collect_policy("main", classic, Vec::new()).is_err());
    }
}
