//! Offline fixture: lifecycle and abstract evidence conditions, not actual CAPTCHA,
//! authentication, observable work, financial settlement, or proof of subjective truth.
use serde_json::{Value, json};
use std::collections::BTreeSet;

const PAUSE: u64 = 144; // logical blocks only; not guaranteed elapsed 24h.
const DEADLINE: u64 = 300;
const NOTICE_CUTOFF: u64 = DEADLINE + 5;
const GRACE_LEN: u64 = 30;
const APPEAL_LEN: u64 = 30;
const GRACE_END: u64 = DEADLINE + GRACE_LEN; // on-time fixture only
const APPEAL_END: u64 = GRACE_END + APPEAL_LEN; // on-time fixture only
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Check {
    Pass,
    AttentionNeeded,
    AccessibilityIssue,
    TechnicalIssue,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Precheck { stage: u8, attempts: u8 },
    DecisionNeeded,
    Ready,
    Withdrawn,
    Paused(u64),
    Committed,
    Grace,
    Appeal,
    Completed,
    RefundedIncomplete,
    ProvenMiss,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Check(Check),
    Withdraw,
    Pause,
    Resume,
    Commit,
    Submit {
        workflow_complete: bool,
    },
    RecordMiss {
        objective_miss_fixture: bool,
        access_fixture: bool,
        technical_or_accessibility_issue: bool,
    },
    CloseWithoutNotice,
    EndGrace,
    ResolveAppeal {
        appeal_accepted: bool,
        independent_proof_fixture: bool,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Error {
    WrongBinding,
    Duplicate,
    Stale,
    ClockRegression,
    InvalidTransition,
    InvalidTerms,
    Deadline,
    Incomplete,
    InvalidRoster,
    NoStandby,
}
#[derive(Clone, Copy)]
struct Token {
    case: u64,
    actor: u64,
    revision: u64,
    id: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ModelAccounting {
    reserved: u64,
    returned: u64,
    forfeited: u64,
    locked: u64,
    reward_eligible: u64,
}
struct Application {
    case: u64,
    actor: u64,
    revision: u64,
    now: u64,
    seen: BTreeSet<u64>,
    state: State,
    reward: u64,
    deposit: u64,
    proof_candidate: bool,
    notice_height: Option<u64>,
    grace_deadline: Option<u64>,
    appeal_deadline: Option<u64>,
}
impl Application {
    fn new(case: u64, actor: u64, reward: u64, deposit: u64) -> Result<Self, Error> {
        if actor < 2 || reward == 0 || deposit > reward {
            return Err(Error::InvalidTerms);
        }
        Ok(Self {
            case,
            actor,
            revision: 0,
            now: 0,
            seen: BTreeSet::new(),
            state: State::Precheck {
                stage: 0,
                attempts: 0,
            },
            reward,
            deposit,
            proof_candidate: false,
            notice_height: None,
            grace_deadline: None,
            appeal_deadline: None,
        })
    }
    fn token(&self, id: u64) -> Token {
        Token {
            case: self.case,
            actor: self.actor,
            revision: self.revision,
            id,
        }
    }
    fn apply(&mut self, token: Token, now: u64, action: Action) -> Result<(), Error> {
        if token.case != self.case || token.actor != self.actor {
            return Err(Error::WrongBinding);
        }
        if self.seen.contains(&token.id) {
            return Err(Error::Duplicate);
        }
        if token.revision != self.revision {
            return Err(Error::Stale);
        }
        if now < self.now {
            return Err(Error::ClockRegression);
        }
        let mut next_proof = self.proof_candidate;
        let mut next_notice = self.notice_height;
        let mut next_grace = self.grace_deadline;
        let mut next_appeal = self.appeal_deadline;
        let next = match (self.state, action) {
            (State::Precheck { stage, attempts }, Action::Check(outcome)) => {
                if outcome == Check::Pass {
                    if stage == 0 {
                        State::Precheck {
                            stage: 1,
                            attempts: 0,
                        }
                    } else {
                        State::Ready
                    }
                } else if attempts == 0 {
                    // Same free, accessible second opportunity for every abstract issue.
                    State::Precheck { stage, attempts: 1 }
                } else {
                    State::DecisionNeeded
                }
            }
            (State::Precheck { .. } | State::Ready | State::DecisionNeeded, Action::Withdraw) => {
                State::Withdrawn
            }
            (State::DecisionNeeded, Action::Pause) => {
                State::Paused(now.checked_add(PAUSE).ok_or(Error::Deadline)?)
            }
            (State::Paused(until), Action::Resume) if now >= until => State::Precheck {
                stage: 0,
                attempts: 0,
            },
            (State::Ready, Action::Commit) if now < DEADLINE => State::Committed,
            (State::Committed | State::Grace, Action::Submit { workflow_complete }) => {
                let cutoff = if self.state == State::Grace {
                    self.grace_deadline.ok_or(Error::InvalidTransition)?
                } else {
                    NOTICE_CUTOFF
                };
                if now >= cutoff {
                    return Err(Error::Deadline);
                }
                if !workflow_complete {
                    return Err(Error::Incomplete);
                }
                State::Completed
            }
            (
                State::Committed,
                Action::RecordMiss {
                    objective_miss_fixture,
                    access_fixture,
                    technical_or_accessibility_issue,
                },
            ) => {
                if !(DEADLINE..NOTICE_CUTOFF).contains(&now) {
                    return Err(Error::Deadline);
                }
                // A missing step or failed abstract check alone never proves a breach.
                next_proof =
                    objective_miss_fixture && access_fixture && !technical_or_accessibility_issue;
                next_notice = Some(now);
                next_grace = Some(now.checked_add(GRACE_LEN).ok_or(Error::Deadline)?);
                State::Grace
            }
            (State::Committed, Action::CloseWithoutNotice) if now >= NOTICE_CUTOFF => {
                State::RefundedIncomplete
            }
            (State::Grace, Action::EndGrace)
                if self.grace_deadline.is_some_and(|end| now >= end) =>
            {
                if self.proof_candidate {
                    // Full appeal interval starts when the appeal is actually opened, not at a stale fixed deadline.
                    next_appeal = Some(now.checked_add(APPEAL_LEN).ok_or(Error::Deadline)?);
                    State::Appeal
                } else {
                    State::RefundedIncomplete
                }
            }
            (
                State::Appeal,
                Action::ResolveAppeal {
                    appeal_accepted,
                    independent_proof_fixture,
                },
            ) if self.appeal_deadline.is_some_and(|end| now >= end) => {
                if !appeal_accepted && independent_proof_fixture && self.proof_candidate {
                    State::ProvenMiss
                } else {
                    State::RefundedIncomplete
                }
            }
            _ => return Err(Error::InvalidTransition),
        };
        let revision = self
            .revision
            .checked_add(1)
            .ok_or(Error::InvalidTransition)?;
        self.state = next;
        self.revision = revision;
        self.now = now;
        self.proof_candidate = next_proof;
        self.notice_height = next_notice;
        self.grace_deadline = next_grace;
        self.appeal_deadline = next_appeal;
        self.seen.insert(token.id);
        Ok(())
    }
    fn do_step(&mut self, id: u64, now: u64, action: Action) -> Result<(), Error> {
        let token = self.token(id);
        self.apply(token, now, action)
    }
    fn accounting(&self) -> ModelAccounting {
        let (reserved, returned, forfeited, locked, reward_eligible) = match self.state {
            State::Precheck { .. }
            | State::DecisionNeeded
            | State::Ready
            | State::Withdrawn
            | State::Paused(_) => (0, 0, 0, 0, 0),
            State::Committed | State::Grace | State::Appeal => {
                (self.deposit, 0, 0, self.deposit, 0)
            }
            State::Completed => (self.deposit, self.deposit, 0, 0, self.reward),
            State::RefundedIncomplete => (self.deposit, self.deposit, 0, 0, 0),
            State::ProvenMiss => (self.deposit, 0, self.deposit, 0, 0),
        };
        ModelAccounting {
            reserved,
            returned,
            forfeited,
            locked,
            reward_eligible,
        }
    }
    fn trace(&self) -> Value {
        let a = self.accounting();
        json!({"model_state":format!("{:?}",self.state),"reserved_deposit_sat":a.reserved,
        "returned_deposit_sat":a.returned,"forfeited_deposit_sat":a.forfeited,"locked_deposit_sat":a.locked,
        "modeled_review_reward_eligible_sat":a.reward_eligible,"conserved":a.reserved==a.returned+a.forfeited+a.locked,
        "notice_height":self.notice_height,"grace_end_exclusive":self.grace_deadline,"appeal_end_exclusive":self.appeal_deadline,
        "actual_payment_or_truth_verified":false})
    }
}

struct Roster {
    case: u64,
    primary: Vec<u64>,
    standby: Vec<u64>,
    active: Vec<u64>,
    unavailable: BTreeSet<u64>,
    next_backup: usize,
    quorum: usize,
    voting: bool,
    closed: bool,
    completed: BTreeSet<u64>,
}
impl Roster {
    fn new(case: u64, primary: Vec<u64>, standby: Vec<u64>, quorum: usize) -> Result<Self, Error> {
        let unique = primary
            .iter()
            .chain(&standby)
            .copied()
            .collect::<BTreeSet<_>>();
        let supported = matches!(
            (primary.len(), standby.len(), quorum),
            (7, 5, 5) | (10, 6, 7)
        );
        if !supported
            || unique.len() != primary.len() + standby.len()
            || unique.iter().any(|id| *id < 2)
        {
            return Err(Error::InvalidRoster);
        }
        Ok(Self {
            case,
            active: primary.clone(),
            primary,
            standby,
            unavailable: BTreeSet::new(),
            next_backup: 0,
            quorum,
            voting: false,
            closed: false,
            completed: BTreeSet::new(),
        })
    }
    fn declare_unavailable(&mut self, id: u64) -> Result<(), Error> {
        if self.voting || self.closed || !self.active.contains(&id) || !self.unavailable.insert(id)
        {
            return Err(Error::InvalidTransition);
        }
        Ok(())
    }
    fn replace(&mut self, id: u64) -> Result<u64, Error> {
        if self.voting || self.closed || !self.unavailable.contains(&id) {
            return Err(Error::InvalidTransition);
        }
        let slot = self
            .active
            .iter()
            .position(|&i| i == id)
            .ok_or(Error::InvalidTransition)?;
        let replacement = *self.standby.get(self.next_backup).ok_or(Error::NoStandby)?;
        self.next_backup += 1;
        self.active[slot] = replacement;
        Ok(replacement)
    }
    fn start_voting(&mut self) -> Result<(), Error> {
        if self.voting || self.closed {
            return Err(Error::InvalidTransition);
        }
        self.voting = true;
        Ok(())
    }
    fn record_completion(&mut self, a: &Application) -> Result<(), Error> {
        if !self.voting
            || self.closed
            || a.case != self.case
            || !self.active.contains(&a.actor)
            || self.unavailable.contains(&a.actor)
            || a.state != State::Completed
        {
            return Err(Error::InvalidTransition);
        }
        if !self.completed.insert(a.actor) {
            return Err(Error::Duplicate);
        }
        Ok(())
    }
    fn close(&mut self) -> Result<Value, Error> {
        if !self.voting || self.closed {
            return Err(Error::InvalidTransition);
        }
        self.closed = true;
        Ok(json!({
            "primary_original":self.primary,"standby_original":self.standby,"frozen_active_panel":self.active,
            "model_completed_review_count":self.completed.len(),"quorum_required":self.quorum,
            "modeled_completion_quorum":self.completed.len()>=self.quorum,"zero_completed":self.completed.is_empty(),
            "standby_changes_frozen_after_voting":true,"verdict":Value::Null,
            "actual_vote_signatures_verified":false,"actual_payment_authorized":false,
            "status":if self.completed.len()>=self.quorum{"MODEL_QUORUM_ONLY"}else{"REFERRAL_NO_QUORUM"}
        }))
    }
}
fn ready(actor: u64) -> Result<Application, Error> {
    let mut a = Application::new(77, actor, 1000, 100)?;
    a.do_step(1, 1, Action::Check(Check::Pass))?;
    a.do_step(2, 2, Action::Check(Check::Pass))?;
    Ok(a)
}
fn committed(actor: u64) -> Result<Application, Error> {
    let mut a = ready(actor)?;
    a.do_step(3, 3, Action::Commit)?;
    Ok(a)
}
fn completed(actor: u64) -> Result<Application, Error> {
    let mut a = committed(actor)?;
    a.do_step(
        4,
        4,
        Action::Submit {
            workflow_complete: true,
        },
    )?;
    Ok(a)
}
fn roster() -> Result<Roster, Error> {
    Roster::new(77, (2..9).collect(), (9..14).collect(), 5)
}
fn core_report() -> Result<Value, Error> {
    let mut free = Application::new(77, 2, 1000, 100)?;
    free.do_step(1, 1, Action::Check(Check::AccessibilityIssue))?;
    free.do_step(2, 2, Action::Check(Check::TechnicalIssue))?;
    free.do_step(3, 3, Action::Withdraw)?;
    let mut pause = Application::new(77, 3, 1000, 100)?;
    pause.do_step(1, 1, Action::Check(Check::AttentionNeeded))?;
    pause.do_step(2, 2, Action::Check(Check::AttentionNeeded))?;
    pause.do_step(3, 3, Action::Pause)?;
    let paused = pause.trace();
    pause.do_step(4, 147, Action::Resume)?;
    let mut issue = committed(4)?;
    issue.do_step(
        4,
        DEADLINE,
        Action::RecordMiss {
            objective_miss_fixture: true,
            access_fixture: true,
            technical_or_accessibility_issue: true,
        },
    )?;
    issue.do_step(5, GRACE_END, Action::EndGrace)?;
    let mut miss = committed(5)?;
    miss.do_step(
        4,
        DEADLINE,
        Action::RecordMiss {
            objective_miss_fixture: true,
            access_fixture: true,
            technical_or_accessibility_issue: false,
        },
    )?;
    miss.do_step(5, GRACE_END, Action::EndGrace)?;
    let appeal = miss.trace();
    miss.do_step(
        6,
        APPEAL_END,
        Action::ResolveAppeal {
            appeal_accepted: false,
            independent_proof_fixture: true,
        },
    )?;
    let mut successful_appeal = committed(6)?;
    successful_appeal.do_step(
        4,
        DEADLINE,
        Action::RecordMiss {
            objective_miss_fixture: true,
            access_fixture: true,
            technical_or_accessibility_issue: false,
        },
    )?;
    successful_appeal.do_step(5, GRACE_END, Action::EndGrace)?;
    successful_appeal.do_step(
        6,
        APPEAL_END,
        Action::ResolveAppeal {
            appeal_accepted: true,
            independent_proof_fixture: true,
        },
    )?;
    let mut no_quorum = roster()?;
    no_quorum.declare_unavailable(2)?;
    no_quorum.replace(2)?;
    no_quorum.start_voting()?;
    for id in [3, 4, 5, 9] {
        no_quorum.record_completion(&completed(id)?)?;
    }
    let no_quorum_trace = no_quorum.close()?;
    let mut zero = roster()?;
    zero.start_voting()?;
    let zero_trace = zero.close()?;
    let mut late = committed(8)?;
    let late_rejected = late.do_step(
        4,
        APPEAL_END + 1,
        Action::RecordMiss {
            objective_miss_fixture: true,
            access_fixture: true,
            technical_or_accessibility_issue: false,
        },
    ) == Err(Error::Deadline);
    late.do_step(4, APPEAL_END + 1, Action::CloseWithoutNotice)?;
    let mut no_notice = committed(8)?;
    no_notice.do_step(4, NOTICE_CUTOFF, Action::CloseWithoutNotice)?;
    let mut edge = committed(8)?;
    edge.do_step(
        4,
        NOTICE_CUTOFF - 1,
        Action::RecordMiss {
            objective_miss_fixture: true,
            access_fixture: true,
            technical_or_accessibility_issue: false,
        },
    )?;
    let later_appeal_open = APPEAL_END + 10;
    edge.do_step(5, later_appeal_open, Action::EndGrace)?;
    let early_appeal_rejected = edge
        .do_step(
            6,
            later_appeal_open,
            Action::ResolveAppeal {
                appeal_accepted: false,
                independent_proof_fixture: true,
            },
        )
        .is_err();
    let relative_pending = edge.trace();
    edge.do_step(
        6,
        later_appeal_open + APPEAL_LEN,
        Action::ResolveAppeal {
            appeal_accepted: false,
            independent_proof_fixture: true,
        },
    )?;
    Ok(json!({
        "mode":"OFFLINE_SYNTHETIC_REVIEW_LIFECYCLE",
        "precommitment_two_opportunities_per_stage":true,"logical_pause_blocks":PAUSE,
        "synthetic_deadlines":{"review":DEADLINE,"notice_cutoff_exclusive":NOTICE_CUTOFF,"grace_length_after_actual_notice":GRACE_LEN,"appeal_length_after_actual_opening":APPEAL_LEN,"on_time_fixture_grace_end":GRACE_END,"on_time_fixture_appeal_end":APPEAL_END},
        "bounded_deposit_fixture_sat":100,"bounded_deposit_fixture_percent_of_reward":10,
        "cases":{
            "accessibility_and_technical_free_withdrawal":free.trace(),"temporary_eligibility_pause":paused,
            "resume_at_exact_boundary":pause.trace(),"technical_or_accessibility_issue_after_commitment":issue.trace(),
            "objective_miss_appeal_pending":appeal,"objective_miss_after_grace_and_appeal":miss.trace(),
            "successful_appeal":successful_appeal.trace(),"complete_review":completed(7)?.trace(),
            "standby_replacement_then_no_quorum":no_quorum_trace,"zero_completed_voters":zero_trace,
            "late_notice_rejected":late_rejected,"late_notice_refund":late.trace(),"no_notice_refund":no_notice.trace(),
            "delayed_appeal_open_same_instant_resolution_rejected":early_appeal_rejected,"relative_windows_pending":relative_pending,"relative_windows_proven_miss_final":edge.trace()
        },
        "limits":["All check and evidence flags are abstract fixture inputs, not actual CAPTCHA, actual access certification, review accuracy or verified identity.",
        "No signature verification or financial integration: reported amounts are modeled accounting only.",
        "A subjective verdict, misunderstanding, accessibility issue or technical timeout alone cannot establish proven missed commitment.",
        "No quorum or zero participants does not imply guilt, verdict or payment authority.",
        "Logical block eligibility pause is not guaranteed wall-clock 24h."]
    }))
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let report = core_report().map_err(|e| format!("fixture error: {e:?}"))?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_opportunities_free_withdraw_or_pause() -> Result<(), Error> {
        let mut a = Application::new(77, 2, 1000, 100)?;
        a.do_step(1, 1, Action::Check(Check::AccessibilityIssue))?;
        a.do_step(2, 2, Action::Check(Check::TechnicalIssue))?;
        assert_eq!(a.state, State::DecisionNeeded);
        assert!(a.do_step(3, 3, Action::Commit).is_err());
        assert_eq!(a.accounting().reserved, 0);
        a.do_step(3, 3, Action::Pause)?;
        assert!(a.do_step(4, 146, Action::Resume).is_err());
        a.do_step(4, 147, Action::Resume)?;
        a.do_step(5, 148, Action::Withdraw)?;
        assert_eq!(a.accounting().reserved, 0);
        assert_eq!(a.accounting().forfeited, 0);
        Ok(())
    }
    #[test]
    fn stale_duplicate_wrong_binding_and_clock_guard() -> Result<(), Error> {
        let mut a = Application::new(77, 2, 1000, 100)?;
        let original = a.token(1);
        let stale = a.token(2);
        let mut wrong = original;
        wrong.actor = 9;
        assert_eq!(
            a.apply(wrong, 1, Action::Check(Check::Pass)),
            Err(Error::WrongBinding)
        );
        a.apply(original, 1, Action::Check(Check::Pass))?;
        assert_eq!(
            a.apply(original, 1, Action::Check(Check::Pass)),
            Err(Error::Duplicate)
        );
        assert_eq!(
            a.apply(stale, 2, Action::Check(Check::Pass)),
            Err(Error::Stale)
        );
        assert_eq!(
            a.do_step(2, 0, Action::Check(Check::Pass)),
            Err(Error::ClockRegression)
        );
        a.do_step(2, 2, Action::Check(Check::Pass))?;
        assert_eq!(a.state, State::Ready);
        Ok(())
    }
    #[test]
    fn no_miss_before_deadline_or_penalty_before_appeal() -> Result<(), Error> {
        let mut a = committed(2)?;
        let action = Action::RecordMiss {
            objective_miss_fixture: true,
            access_fixture: true,
            technical_or_accessibility_issue: false,
        };
        assert_eq!(a.do_step(4, DEADLINE - 1, action), Err(Error::Deadline));
        a.do_step(4, DEADLINE, action)?;
        assert_eq!(a.accounting().forfeited, 0);
        assert!(a.do_step(5, GRACE_END - 1, Action::EndGrace).is_err());
        a.do_step(5, GRACE_END, Action::EndGrace)?;
        let resolve = Action::ResolveAppeal {
            appeal_accepted: false,
            independent_proof_fixture: true,
        };
        assert!(a.do_step(6, APPEAL_END - 1, resolve).is_err());
        assert_eq!(a.accounting().forfeited, 0);
        a.do_step(6, APPEAL_END, resolve)?;
        assert_eq!(a.accounting().forfeited, 100);
        assert_eq!(a.accounting().reward_eligible, 0);
        Ok(())
    }
    #[test]
    fn issue_or_unproven_access_refunds_without_reward() -> Result<(), Error> {
        for (access, issue) in [(true, true), (false, false)] {
            let mut a = committed(2)?;
            a.do_step(
                4,
                DEADLINE,
                Action::RecordMiss {
                    objective_miss_fixture: true,
                    access_fixture: access,
                    technical_or_accessibility_issue: issue,
                },
            )?;
            a.do_step(5, GRACE_END, Action::EndGrace)?;
            assert_eq!(a.state, State::RefundedIncomplete);
            assert_eq!(a.accounting().returned, 100);
            assert_eq!(a.accounting().reward_eligible, 0);
        }
        Ok(())
    }
    #[test]
    fn successful_appeal_or_missing_independent_proof_refunds() -> Result<(), Error> {
        for (accepted, proof) in [(true, true), (false, false)] {
            let mut a = committed(2)?;
            a.do_step(
                4,
                DEADLINE,
                Action::RecordMiss {
                    objective_miss_fixture: true,
                    access_fixture: true,
                    technical_or_accessibility_issue: false,
                },
            )?;
            a.do_step(5, GRACE_END, Action::EndGrace)?;
            a.do_step(
                6,
                APPEAL_END,
                Action::ResolveAppeal {
                    appeal_accepted: accepted,
                    independent_proof_fixture: proof,
                },
            )?;
            assert_eq!(a.state, State::RefundedIncomplete);
            assert_eq!(a.accounting().returned, 100);
        }
        Ok(())
    }
    #[test]
    fn completed_remediation_during_grace_only() -> Result<(), Error> {
        let mut a = committed(2)?;
        assert_eq!(
            a.do_step(
                4,
                4,
                Action::Submit {
                    workflow_complete: false
                }
            ),
            Err(Error::Incomplete)
        );
        a.do_step(
            4,
            DEADLINE,
            Action::RecordMiss {
                objective_miss_fixture: true,
                access_fixture: true,
                technical_or_accessibility_issue: false,
            },
        )?;
        assert_eq!(
            a.do_step(
                5,
                GRACE_END,
                Action::Submit {
                    workflow_complete: true
                }
            ),
            Err(Error::Deadline)
        );
        a.do_step(
            5,
            GRACE_END - 1,
            Action::Submit {
                workflow_complete: true,
            },
        )?;
        assert_eq!(a.accounting().reward_eligible, 1000);
        assert_eq!(a.accounting().returned, 100);
        Ok(())
    }
    #[test]
    fn standby_replace_only_prevote_and_no_duplicates() -> Result<(), Error> {
        let mut r = roster()?;
        assert!(r.replace(2).is_err());
        r.declare_unavailable(2)?;
        assert_eq!(r.replace(2)?, 9);
        assert!(r.replace(2).is_err());
        r.start_voting()?;
        assert!(r.declare_unavailable(3).is_err());
        assert!(r.replace(3).is_err());
        assert!(r.record_completion(&completed(2)?).is_err());
        assert!(r.record_completion(&committed(3)?).is_err());
        r.record_completion(&completed(9)?)?;
        assert_eq!(r.record_completion(&completed(9)?), Err(Error::Duplicate));
        Ok(())
    }
    #[test]
    fn no_quorum_zero_and_completion_independent_of_outcome() -> Result<(), Error> {
        let mut r = roster()?;
        r.start_voting()?;
        let a = completed(2)?;
        r.record_completion(&a)?;
        let result = r.close()?;
        assert_eq!(result["modeled_completion_quorum"], false);
        assert_eq!(result["verdict"], Value::Null);
        assert_eq!(a.accounting().reward_eligible, 1000);
        let mut z = roster()?;
        z.start_voting()?;
        assert_eq!(z.close()?["zero_completed"], true);
        let mut q = roster()?;
        q.start_voting()?;
        for id in 2..7 {
            q.record_completion(&completed(id)?)?;
        }
        assert_eq!(q.close()?["modeled_completion_quorum"], true);
        Ok(())
    }
    #[test]
    fn invalid_rosters_and_stake_bounds() {
        assert!(Roster::new(77, vec![2; 7], (9..14).collect(), 5).is_err());
        assert!(Roster::new(77, (0..7).collect(), (9..14).collect(), 5).is_err());
        assert!(Roster::new(77, (2..9).collect(), (9..13).collect(), 5).is_err());
        assert!(Application::new(77, 2, 1000, 1001).is_err());
    }
    #[test]
    fn all_report_scenarios_conserve_model_accounting() -> Result<(), Error> {
        let report = core_report()?;
        for case in report["cases"]
            .as_object()
            .ok_or(Error::InvalidTransition)?
            .values()
        {
            if let Some(conservation) = case.get("conserved") {
                assert_eq!(conservation, true);
            }
        }
        Ok(())
    }
    #[test]
    fn late_or_no_notice_can_only_refund() -> Result<(), Error> {
        let action = Action::RecordMiss {
            objective_miss_fixture: true,
            access_fixture: true,
            technical_or_accessibility_issue: false,
        };
        for height in [NOTICE_CUTOFF, GRACE_END, APPEAL_END, APPEAL_END + 1] {
            let mut a = committed(2)?;
            assert_eq!(a.do_step(4, height, action), Err(Error::Deadline));
            assert_eq!(a.accounting().forfeited, 0);
            assert!(
                a.do_step(4, NOTICE_CUTOFF - 1, Action::CloseWithoutNotice)
                    .is_err()
            );
            a.do_step(4, height, Action::CloseWithoutNotice)?;
            assert_eq!(a.state, State::RefundedIncomplete);
            assert_eq!(a.accounting().returned, 100);
            assert_eq!(a.accounting().reward_eligible, 0);
        }
        Ok(())
    }
    #[test]
    fn full_notice_relative_grace_and_actual_opening_relative_appeal() -> Result<(), Error> {
        let mut a = committed(2)?;
        a.do_step(
            4,
            NOTICE_CUTOFF - 1,
            Action::RecordMiss {
                objective_miss_fixture: true,
                access_fixture: true,
                technical_or_accessibility_issue: false,
            },
        )?;
        let grace = NOTICE_CUTOFF - 1 + GRACE_LEN;
        assert_eq!(a.grace_deadline, Some(grace));
        assert!(a.do_step(5, grace - 1, Action::EndGrace).is_err());
        let delayed_open = APPEAL_END + 10;
        a.do_step(5, delayed_open, Action::EndGrace)?;
        let appeal = delayed_open + APPEAL_LEN;
        assert_eq!(a.appeal_deadline, Some(appeal));
        for height in [delayed_open, appeal - 1] {
            assert!(
                a.do_step(
                    6,
                    height,
                    Action::ResolveAppeal {
                        appeal_accepted: false,
                        independent_proof_fixture: true
                    }
                )
                .is_err()
            );
            assert_eq!(a.accounting().forfeited, 0);
        }
        a.do_step(
            6,
            appeal,
            Action::ResolveAppeal {
                appeal_accepted: false,
                independent_proof_fixture: true,
            },
        )?;
        assert_eq!(a.accounting().forfeited, 100);
        Ok(())
    }
}
