//! F1c: pure replay from an independently supplied synthetic plan and local log.
//! The caller supplies the completeness envelope; no authentication, durability,
//! actual receipt verification, payment execution or recovery authority.

use crate::Intent;
use crate::snapshot::{Readback, Snapshot};

pub const MAX_REPLAY_SEATS: usize = 512;
pub const MAX_REPLAY_ROUNDS: usize = 1024;
pub const MAX_REPLAY_READBACKS: usize = 65_536;

/// Chronological, one-based sequence. Observations within a round are
/// unordered and must be uniquely bound to planned seats.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecordedRound<'a> {
    pub sequence: usize,
    pub observations: &'a [Readback],
}

/// Caller-supplied expected observation count for each round, independent of
/// the supplied log. A zero-entry round is explicitly recorded, not silently
/// skipped. This is a completeness assertion, not a cryptographic commitment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReplayPlan<'a> {
    pub case: u64,
    pub budget_sat: u64,
    pub intents: &'a [Intent],
    pub expected_counts: &'a [usize],
}

/// Re-fold the whole bounded log from the immutable synthetic plan. A
/// structurally incomplete, out-of-order or invalid log returns an error,
/// never a partial snapshot. A genuine empty log with zero expected rounds
/// leaves every planned amount unresolved. No successful result is authority
/// to pay, retry, unlock or resume an interrupted process.
pub fn replay(
    plan: ReplayPlan<'_>,
    rounds: &[RecordedRound<'_>],
) -> Result<Snapshot, &'static str> {
    if plan.intents.len() > MAX_REPLAY_SEATS
        || plan.expected_counts.len() > MAX_REPLAY_ROUNDS
        || rounds.len() > MAX_REPLAY_ROUNDS
    {
        return Err("synthetic replay bound exceeded");
    }
    if rounds.len() != plan.expected_counts.len() {
        return Err("missing or extra synthetic round");
    }

    // Validate the entire sequence envelope before folding any state.
    let mut total = 0_usize;
    for (index, (&expected, round)) in plan.expected_counts.iter().zip(rounds).enumerate() {
        if round.sequence != index + 1 {
            return Err("synthetic round sequence not contiguous");
        }
        if expected != round.observations.len() || expected > plan.intents.len() {
            return Err("synthetic round count mismatch");
        }
        total = total
            .checked_add(expected)
            .ok_or("synthetic replay bound exceeded")?;
        if total > MAX_REPLAY_READBACKS {
            return Err("synthetic replay bound exceeded");
        }
    }

    let mut snapshot = Snapshot::new(plan.case, plan.budget_sat, plan.intents)?;
    for round in rounds {
        snapshot = snapshot.observe(round.observations)?;
    }
    Ok(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Observation, Receipt, Receiver, Sender};

    fn intent(seat: u16) -> Intent {
        Intent {
            case: 77,
            seat,
            attempt: 100 + u64::from(seat),
            invoice: 200 + u64::from(seat),
            amount_sat: 7142,
            fee_cap_msat: 100_000,
        }
    }

    fn exact(i: Intent) -> Readback {
        Readback {
            intent: i,
            sender: Sender::Succeeded(Receipt {
                attempt: i.attempt,
                invoice: i.invoice,
                amount_sat: i.amount_sat,
                fee_msat: 1007,
            }),
            receiver: Receiver::Settled {
                invoice: i.invoice,
                amount_sat: i.amount_sat,
            },
        }
    }

    #[test]
    fn replay_from_empty_state_matches_live_confirmation_and_sticky_review() {
        let intents: Vec<_> = (1..=7).map(intent).collect();
        let a = exact(intents[0]);
        let b = exact(intents[1]);
        let sender_only = [Readback {
            receiver: Receiver::Unavailable,
            ..a
        }];
        let both = [a, b];
        let conflict = [Readback {
            sender: Sender::Failed,
            receiver: Receiver::Open,
            ..a
        }];
        let recovered = [a];
        let observations = [
            &sender_only[..],
            &both[..],
            &conflict[..],
            &recovered[..],
            &[],
        ];
        let counts: Vec<_> = observations.iter().map(|r| r.len()).collect();
        let plan = ReplayPlan {
            case: 77,
            budget_sat: 50_000,
            intents: &intents,
            expected_counts: &counts,
        };
        let rounds: Vec<_> = observations
            .iter()
            .enumerate()
            .map(|(index, &observations)| RecordedRound {
                sequence: index + 1,
                observations,
            })
            .collect();
        let mut live = Snapshot::new(plan.case, plan.budget_sat, plan.intents).unwrap();
        for r in &rounds {
            live = live.observe(r.observations).unwrap();
        }
        let rebuilt = replay(plan, &rounds).unwrap();
        assert_eq!(rebuilt, live);
        assert_eq!(replay(plan, &rounds).unwrap(), rebuilt);
        let t = rebuilt.totals();
        assert_eq!(
            (
                t.confirmed_sat,
                t.unresolved_sat,
                t.unallocated_sat,
                t.confirmed_fee_msat
            ),
            (14284, 35710, 6, 2014)
        );
        assert!(rebuilt.review_required());
        assert!(rebuilt.slots()[0].review_required());
        assert!(!rebuilt.slots()[1].review_required());
        assert_eq!(
            rebuilt.slots()[0].assessment().observation,
            Observation::PriorConfirmationRetained
        );
        assert!(!t.retry_authority && !t.funds_moved);
    }

    #[test]
    fn every_missing_or_truncated_round_rejected_no_partial_snapshot() {
        let intents = [intent(1), intent(2)];
        let a = [exact(intents[0]), exact(intents[1])];
        let b = [exact(intents[0])];
        let rounds = [
            RecordedRound {
                sequence: 1,
                observations: &a,
            },
            RecordedRound {
                sequence: 2,
                observations: &[],
            },
            RecordedRound {
                sequence: 3,
                observations: &b,
            },
        ];
        let plan = ReplayPlan {
            case: 77,
            budget_sat: 50_000,
            intents: &intents,
            expected_counts: &[2, 0, 1],
        };
        assert!(replay(plan, &rounds).is_ok());
        for omitted in 0..rounds.len() {
            let shorter: Vec<_> = rounds
                .iter()
                .enumerate()
                .filter(|(index, _)| *index != omitted)
                .map(|(_, r)| *r)
                .collect();
            assert!(replay(plan, &shorter).is_err());
        }
        for truncated in [
            [
                RecordedRound {
                    observations: &a[..1],
                    ..rounds[0]
                },
                rounds[1],
                rounds[2],
            ],
            [
                rounds[0],
                rounds[1],
                RecordedRound {
                    observations: &[],
                    ..rounds[2]
                },
            ],
        ] {
            assert!(replay(plan, &truncated).is_err());
        }
        assert!(replay(plan, &rounds[..2]).is_err());
        assert!(replay(plan, &[]).is_err());
        let extra = [
            rounds[0],
            rounds[1],
            rounds[2],
            RecordedRound {
                sequence: 4,
                observations: &[],
            },
        ];
        assert!(replay(plan, &extra).is_err());
    }

    #[test]
    fn duplicate_reordered_and_gap_sequence_rejected() {
        let intents = [intent(1)];
        let a = [exact(intents[0])];
        let rounds = [
            RecordedRound {
                sequence: 1,
                observations: &a,
            },
            RecordedRound {
                sequence: 2,
                observations: &a,
            },
            RecordedRound {
                sequence: 3,
                observations: &a,
            },
        ];
        let plan = ReplayPlan {
            case: 77,
            budget_sat: 50_000,
            intents: &intents,
            expected_counts: &[1, 1, 1],
        };
        let permutations = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let mut accepted = 0;
        for order in permutations {
            let seq = order.map(|idx| rounds[idx]);
            let result = replay(plan, &seq);
            assert_eq!(result.is_ok(), order == [0, 1, 2]);
            accepted += usize::from(result.is_ok());
        }
        assert_eq!(accepted, 1);
        for bad in [
            [rounds[0], rounds[0], rounds[2]],
            [
                rounds[0],
                rounds[1],
                RecordedRound {
                    sequence: 4,
                    ..rounds[2]
                },
            ],
            [
                RecordedRound {
                    sequence: 0,
                    ..rounds[0]
                },
                rounds[1],
                rounds[2],
            ],
        ] {
            assert!(replay(plan, &bad).is_err());
        }
    }

    #[test]
    fn malformed_later_round_never_returns_earlier_partial_snapshot() {
        let intents = [intent(1), intent(2)];
        let a = [exact(intents[0])];
        let dup = [exact(intents[1]), exact(intents[1])];
        let wrong = [
            exact(Intent {
                case: 88,
                ..intents[1]
            }),
            exact(intents[0]),
        ];
        let plan = ReplayPlan {
            case: 77,
            budget_sat: 50_000,
            intents: &intents,
            expected_counts: &[1, 2],
        };
        for malformed in [dup, wrong] {
            let rounds = [
                RecordedRound {
                    sequence: 1,
                    observations: &a,
                },
                RecordedRound {
                    sequence: 2,
                    observations: &malformed,
                },
            ];
            assert!(replay(plan, &rounds).is_err());
        }
    }

    #[test]
    fn genuine_empty_log_and_explicit_empty_round_keep_all_seats_unresolved() {
        let intents = [intent(1), intent(2)];
        let initial = ReplayPlan {
            case: 77,
            budget_sat: 50_000,
            intents: &intents,
            expected_counts: &[],
        };
        let s = replay(initial, &[]).unwrap();
        let t = s.totals();
        assert_eq!(
            (t.confirmed_sat, t.unresolved_sat, t.unallocated_sat),
            (0, 14284, 35716)
        );
        assert!(!t.retry_authority && !t.funds_moved);
        let with_empty = ReplayPlan {
            expected_counts: &[0],
            ..initial
        };
        assert_eq!(
            replay(
                with_empty,
                &[RecordedRound {
                    sequence: 1,
                    observations: &[]
                }]
            )
            .unwrap(),
            s
        );
        assert!(replay(with_empty, &[]).is_err());
    }

    #[test]
    fn replay_bounds_reject_before_folding() {
        let intents: Vec<_> = (1..=(MAX_REPLAY_SEATS + 1) as u16).map(intent).collect();
        let plan = ReplayPlan {
            case: 77,
            budget_sat: 50_000,
            intents: &intents,
            expected_counts: &[],
        };
        assert_eq!(replay(plan, &[]), Err("synthetic replay bound exceeded"));
        let too_many = vec![0; MAX_REPLAY_ROUNDS + 1];
        assert_eq!(
            replay(
                ReplayPlan {
                    intents: &intents[..1],
                    expected_counts: &too_many,
                    ..plan
                },
                &[]
            ),
            Err("synthetic replay bound exceeded")
        );
        let allowed_intents = &intents[..MAX_REPLAY_SEATS];
        let exact_all: Vec<_> = allowed_intents.iter().copied().map(exact).collect();
        let count = MAX_REPLAY_READBACKS / MAX_REPLAY_SEATS + 1;
        let counts = vec![MAX_REPLAY_SEATS; count];
        let rounds: Vec<_> = (1..=count)
            .map(|sequence| RecordedRound {
                sequence,
                observations: &exact_all,
            })
            .collect();
        assert_eq!(
            replay(
                ReplayPlan {
                    intents: allowed_intents,
                    expected_counts: &counts,
                    budget_sat: u64::MAX,
                    ..plan
                },
                &rounds
            ),
            Err("synthetic replay bound exceeded")
        );
    }
}
