//! Pure PR attention classifier: observations must be fresh and head-specific.
//! No GitHub comments, reviews or mutation capability.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Open,
    Closed,
    Merged,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Actor {
    Contributor,
    Maintainer,
    External,
    Automation,
    Unknown,
    None,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Check {
    Passed,
    Running,
    Failed(Actor),
    Approval(Actor),
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Review {
    Approved,
    ChangesRequested,
    Waiting,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stack {
    Clear,
    Blocked,
    Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Observation<T> {
    pub value: T,
    pub head: String,
    pub observed_at: u64,
}

#[derive(Clone, Debug)]
pub struct Pull {
    pub state: State,
    pub observed_at: u64,
    pub head: Option<String>,
    pub draft: bool,
    pub wants_ready: bool,
    pub conflict: Option<bool>,
    pub stack: Stack,
    pub review: Option<Observation<Review>>,
    pub check: Option<Observation<Check>>,
    pub unresolved_contributor_request: Option<Observation<bool>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason {
    StalePr,
    Merged,
    ClosedUnmerged,
    MissingHead,
    Draft,
    StackBlocked,
    StackUnknown,
    Conflict,
    ConflictUnknown,
    ReviewRequested,
    ThreadRequested,
    ExactHeadCheckFailed,
    ExactHeadCheckRunning,
    WorkflowApproval,
    AwaitingReview,
    Approved,
    IncompleteEvidence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Source {
    Pull,
    Check,
    Review,
    Thread,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Action {
    pub actor: Actor,
    pub reason: Reason,
    pub source: Source,
    pub observed_at: u64,
    pub head: Option<String>,
}

fn fresh(observed: u64, now: u64, max_age: u64) -> bool {
    observed > 0 && observed <= now && now - observed <= max_age
}

fn current<'a, T>(
    value: &'a Option<Observation<T>>,
    head: &str,
    now: u64,
    max_age: u64,
) -> Option<&'a Observation<T>> {
    value
        .as_ref()
        .filter(|obs| obs.head == head && fresh(obs.observed_at, now, max_age))
}

// An actionable check cannot establish that no actor is needed.
fn actionable_actor(actor: Actor) -> Actor {
    match actor {
        Actor::None => Actor::Unknown,
        actor => actor,
    }
}

pub fn recommend(pr: &Pull, now: u64, max_age: u64) -> Action {
    let out = |actor, reason, source, observed_at| Action {
        actor,
        reason,
        source,
        observed_at,
        head: pr.head.clone(),
    };
    let pull = |actor, reason| out(actor, reason, Source::Pull, pr.observed_at);
    if !fresh(pr.observed_at, now, max_age) {
        return pull(Actor::Unknown, Reason::StalePr);
    }
    match pr.state {
        State::Merged => return pull(Actor::None, Reason::Merged),
        State::Closed => return pull(Actor::Unknown, Reason::ClosedUnmerged),
        State::Open => {}
    }
    let Some(head) = pr.head.as_deref().filter(|h| !h.is_empty()) else {
        return pull(Actor::Unknown, Reason::MissingHead);
    };
    if pr.draft {
        return pull(
            if pr.wants_ready {
                Actor::Contributor
            } else {
                Actor::Unknown
            },
            Reason::Draft,
        );
    }
    match pr.stack {
        Stack::Blocked => return pull(Actor::Unknown, Reason::StackBlocked),
        Stack::Unknown => return pull(Actor::Unknown, Reason::StackUnknown),
        Stack::Clear => {}
    }
    match pr.conflict {
        Some(true) => return pull(Actor::Contributor, Reason::Conflict),
        None => return pull(Actor::Unknown, Reason::ConflictUnknown),
        Some(false) => {}
    }
    let thread = current(&pr.unresolved_contributor_request, head, now, max_age);
    if let Some(thread) = thread.filter(|obs| obs.value) {
        return out(
            Actor::Contributor,
            Reason::ThreadRequested,
            Source::Thread,
            thread.observed_at,
        );
    }
    let review = current(&pr.review, head, now, max_age);
    if let Some(review) = review.filter(|obs| obs.value == Review::ChangesRequested) {
        return out(
            Actor::Contributor,
            Reason::ReviewRequested,
            Source::Review,
            review.observed_at,
        );
    }
    let check = current(&pr.check, head, now, max_age);
    if let Some(check) = check {
        match check.value {
            Check::Failed(actor) => {
                return out(
                    actionable_actor(actor),
                    Reason::ExactHeadCheckFailed,
                    Source::Check,
                    check.observed_at,
                )
            }
            Check::Running => {
                return out(
                    Actor::Automation,
                    Reason::ExactHeadCheckRunning,
                    Source::Check,
                    check.observed_at,
                )
            }
            Check::Approval(actor) => {
                return out(
                    actionable_actor(actor),
                    Reason::WorkflowApproval,
                    Source::Check,
                    check.observed_at,
                )
            }
            Check::Passed | Check::Unknown => {}
        }
    }
    if thread.is_none_or(|obs| obs.value) || !check.is_some_and(|obs| obs.value == Check::Passed) {
        return pull(Actor::Unknown, Reason::IncompleteEvidence);
    }
    match review {
        Some(review) if review.value == Review::Waiting => out(
            Actor::Maintainer,
            Reason::AwaitingReview,
            Source::Review,
            review.observed_at,
        ),
        Some(review) if review.value == Review::Approved => out(
            Actor::None,
            Reason::Approved,
            Source::Review,
            review.observed_at,
        ),
        _ => pull(Actor::Unknown, Reason::IncompleteEvidence),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obs<T>(value: T) -> Observation<T> {
        Observation {
            value,
            head: "fixture-head".into(),
            observed_at: 90,
        }
    }
    fn healthy() -> Pull {
        Pull {
            state: State::Open,
            observed_at: 95,
            head: Some("fixture-head".into()),
            draft: false,
            wants_ready: false,
            conflict: Some(false),
            stack: Stack::Clear,
            review: Some(obs(Review::Waiting)),
            check: Some(obs(Check::Passed)),
            unresolved_contributor_request: Some(obs(false)),
        }
    }
    fn action(pr: &Pull) -> Action {
        recommend(pr, 100, 30)
    }

    #[test]
    fn action_golden_table_preserves_actor_reason_source_and_head() {
        for (check, review, thread, actor, reason, source) in [
            (
                Check::Passed,
                Review::Waiting,
                false,
                Actor::Maintainer,
                Reason::AwaitingReview,
                Source::Review,
            ),
            (
                Check::Passed,
                Review::Approved,
                false,
                Actor::None,
                Reason::Approved,
                Source::Review,
            ),
            (
                Check::Passed,
                Review::ChangesRequested,
                false,
                Actor::Contributor,
                Reason::ReviewRequested,
                Source::Review,
            ),
            (
                Check::Failed(Actor::Unknown),
                Review::Waiting,
                true,
                Actor::Contributor,
                Reason::ThreadRequested,
                Source::Thread,
            ),
            (
                Check::Failed(Actor::Unknown),
                Review::Waiting,
                false,
                Actor::Unknown,
                Reason::ExactHeadCheckFailed,
                Source::Check,
            ),
            (
                Check::Running,
                Review::Waiting,
                false,
                Actor::Automation,
                Reason::ExactHeadCheckRunning,
                Source::Check,
            ),
            (
                Check::Approval(Actor::Unknown),
                Review::Waiting,
                false,
                Actor::Unknown,
                Reason::WorkflowApproval,
                Source::Check,
            ),
            (
                Check::Unknown,
                Review::Approved,
                false,
                Actor::Unknown,
                Reason::IncompleteEvidence,
                Source::Pull,
            ),
        ] {
            let mut pr = healthy();
            pr.check = Some(obs(check));
            pr.review = Some(obs(review));
            pr.unresolved_contributor_request = Some(obs(thread));
            assert_eq!(
                action(&pr),
                Action {
                    actor,
                    reason,
                    source,
                    observed_at: if source == Source::Pull { 95 } else { 90 },
                    head: pr.head.clone(),
                }
            );
        }
    }

    #[test]
    fn stale_and_old_head_never_assign_wrong_actor() {
        let mut pr = healthy();
        pr.check = Some(Observation {
            value: Check::Failed(Actor::Contributor),
            head: "old".into(),
            observed_at: 90,
        });
        assert_eq!(action(&pr).reason, Reason::IncompleteEvidence);
        pr.observed_at = 1;
        assert_eq!(action(&pr).reason, Reason::StalePr);
        pr.observed_at = 101;
        assert_eq!(action(&pr).reason, Reason::StalePr);

        for observed_at in [0, 69, 101] {
            let mut pr = healthy();
            pr.check.as_mut().unwrap().observed_at = observed_at;
            assert_eq!(action(&pr).reason, Reason::IncompleteEvidence);
            let mut pr = healthy();
            pr.review.as_mut().unwrap().observed_at = observed_at;
            assert_eq!(action(&pr).reason, Reason::IncompleteEvidence);
            let mut pr = healthy();
            pr.unresolved_contributor_request
                .as_mut()
                .unwrap()
                .observed_at = observed_at;
            assert_eq!(action(&pr).reason, Reason::IncompleteEvidence);
        }
        for observed_at in [70, 100] {
            let mut pr = healthy();
            pr.review.as_mut().unwrap().observed_at = observed_at;
            let result = action(&pr);
            assert_eq!(result.reason, Reason::AwaitingReview);
            assert_eq!(result.source, Source::Review);
            assert_eq!(result.observed_at, observed_at);
        }
    }

    #[test]
    fn check_actor_and_freshness_preserved() {
        for actor in [Actor::Contributor, Actor::External, Actor::Unknown] {
            let mut pr = healthy();
            pr.check = Some(obs(Check::Failed(actor)));
            let result = action(&pr);
            assert_eq!(result.actor, actor);
            assert_eq!(result.reason, Reason::ExactHeadCheckFailed);
            assert_eq!(result.source, Source::Check);
            assert_eq!(result.observed_at, 90);
        }
    }

    #[test]
    fn review_threads_and_waiting() {
        let mut pr = healthy();
        assert_eq!(action(&pr).actor, Actor::Maintainer);
        pr.review = Some(obs(Review::ChangesRequested));
        assert_eq!(action(&pr).reason, Reason::ReviewRequested);
        pr.unresolved_contributor_request = Some(obs(true));
        assert_eq!(action(&pr).reason, Reason::ThreadRequested);
        pr.unresolved_contributor_request = Some(obs(false));
        pr.review = Some(obs(Review::Approved));
        assert_eq!(action(&pr).reason, Reason::Approved);
        for (check, reason) in [
            (
                Check::Failed(Actor::None),
                Reason::ExactHeadCheckFailed,
            ),
            (
                Check::Approval(Actor::None),
                Reason::WorkflowApproval,
            ),
        ] {
            pr.check = Some(obs(check));
            let result = action(&pr);
            assert_eq!(result.actor, Actor::Unknown);
            assert_eq!(result.reason, reason);
            assert_eq!(result.source, Source::Check);
            assert_eq!(result.observed_at, 90);
        }
    }

    #[test]
    fn incomplete_stack_conflict_and_deleted_head() {
        let mut pr = healthy();
        pr.stack = Stack::Blocked;
        assert_eq!(action(&pr).reason, Reason::StackBlocked);
        pr.stack = Stack::Unknown;
        assert_eq!(action(&pr).reason, Reason::StackUnknown);
        pr.stack = Stack::Clear;
        pr.conflict = Some(true);
        assert_eq!(action(&pr).reason, Reason::Conflict);
        pr.conflict = None;
        assert_eq!(action(&pr).reason, Reason::ConflictUnknown);
        pr.head = None;
        assert_eq!(action(&pr).reason, Reason::MissingHead);
    }

    #[test]
    fn closed_reopened_draft_and_workflow_approval() {
        let mut pr = healthy();
        pr.state = State::Merged;
        assert_eq!(action(&pr).reason, Reason::Merged);
        pr.state = State::Closed;
        assert_eq!(action(&pr).reason, Reason::ClosedUnmerged);
        pr.state = State::Open;
        pr.draft = true;
        assert_eq!(action(&pr).actor, Actor::Unknown);
        pr.wants_ready = true;
        assert_eq!(action(&pr).actor, Actor::Contributor);
        pr.draft = false;
        pr.check = Some(obs(Check::Approval(Actor::Maintainer)));
        assert_eq!(action(&pr).reason, Reason::WorkflowApproval);
        pr.check = Some(obs(Check::Running));
        assert_eq!(action(&pr).actor, Actor::Automation);
    }
}
