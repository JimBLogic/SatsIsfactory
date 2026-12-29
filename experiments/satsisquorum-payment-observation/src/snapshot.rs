//! F1b: an in-memory, synthetic, immutable-plan readback snapshot.
//! No persistence, wallet, network, authorization or real payment execution.
use super::{
    Assessment, Intent, Observation, Receipt, Receiver, Record, Sender, Totals, assess, read_batch,
};
use std::collections::BTreeMap;

/// One current observation, never evidence of authority or a new operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Readback {
    pub intent: Intent,
    pub sender: Sender,
    pub receiver: Receiver,
}

/// Private retained evidence; callers cannot inject a prior confirmation here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Slot {
    intent: Intent,
    confirmation: Option<Receipt>,
    assessment: Assessment,
    review_required: bool,
}
impl Slot {
    pub fn intent(&self) -> Intent {
        self.intent
    }
    pub fn assessment(&self) -> Assessment {
        self.assessment
    }
    /// Sticky contradiction flag. Later successful or missing observations
    /// do not clear a historical discrepancy.
    pub fn review_required(&self) -> bool {
        self.review_required
    }
}

/// A local value, not a trusted journal, epoch, lock, or persistent ledger.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    case: u64,
    budget: u64,
    slots: Vec<Slot>,
    totals: Totals,
}
impl Snapshot {
    /// Freeze an independently supplied synthetic plan. A plan must be nonempty;
    /// every intent is validated and its allocation remains reserved.
    pub fn new(case: u64, budget: u64, intents: &[Intent]) -> Result<Self, &'static str> {
        if intents.is_empty() {
            return Err("empty synthetic plan");
        }
        let mut records: Vec<_> = intents
            .iter()
            .map(|&intent| Record {
                intent,
                prior_confirmed: None,
                sender: Sender::Unavailable,
                receiver: Receiver::Unavailable,
            })
            .collect();
        records.sort_by_key(|r| r.intent.seat);
        let totals = read_batch(case, budget, &records)?;
        let slots = records
            .into_iter()
            .map(|r| {
                Ok(Slot {
                    intent: r.intent,
                    confirmation: None,
                    assessment: assess(r)?,
                    review_required: false,
                })
            })
            .collect::<Result<Vec<_>, &'static str>>()?;
        Ok(Self {
            case,
            budget,
            slots,
            totals,
        })
    }

    /// Return a fresh snapshot; invalid updates fail as a whole, leaving the
    /// old snapshot untouched. Missing seats are treated as unavailable, not
    /// removed from the plan. Inputs must exactly bind the original intents.
    pub fn observe(&self, updates: &[Readback]) -> Result<Self, &'static str> {
        let mut by_seat = BTreeMap::new();
        for update in updates {
            let slot = self
                .slots
                .binary_search_by_key(&update.intent.seat, |s| s.intent.seat)
                .ok()
                .map(|i| &self.slots[i])
                .ok_or("unknown synthetic seat")?;
            if slot.intent != update.intent || by_seat.insert(update.intent.seat, update).is_some()
            {
                return Err("changed intent or duplicate readback");
            }
        }
        let mut slots = Vec::with_capacity(self.slots.len());
        let mut records = Vec::with_capacity(self.slots.len());
        for slot in &self.slots {
            let update = by_seat.get(&slot.intent.seat);
            let record = Record {
                intent: slot.intent,
                prior_confirmed: slot.confirmation,
                sender: update.map_or(Sender::Unavailable, |u| u.sender),
                receiver: update.map_or(Receiver::Unavailable, |u| u.receiver),
            };
            let assessment = assess(record)?;
            let confirmation = match (slot.confirmation, assessment.observation, record.sender) {
                (Some(prior), _, _) => Some(prior),
                (None, Observation::Confirmed, Sender::Succeeded(receipt)) => Some(receipt),
                _ => None,
            };
            let review_required = slot.review_required
                || matches!(
                    assessment.observation,
                    Observation::Inconsistent | Observation::PriorConfirmationDisputed
                );
            slots.push(Slot {
                intent: slot.intent,
                confirmation,
                assessment,
                review_required,
            });
            records.push(record);
        }
        let totals = read_batch(self.case, self.budget, &records)?;
        Ok(Self {
            case: self.case,
            budget: self.budget,
            slots,
            totals,
        })
    }

    pub fn totals(&self) -> Totals {
        self.totals
    }

    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }

    pub fn review_required(&self) -> bool {
        self.slots.iter().any(Slot::review_required)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn good(i: Intent) -> Readback {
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
    fn plan() -> Snapshot {
        Snapshot::new(77, 50_000, &(1..=7).map(intent).collect::<Vec<_>>()).unwrap()
    }
    fn assert_totals(s: &Snapshot, expected: (u64, u64, u64, u64)) {
        let t = s.totals();
        assert_eq!(
            (
                t.confirmed_sat,
                t.unresolved_sat,
                t.unallocated_sat,
                t.confirmed_fee_msat
            ),
            expected
        );
        assert_eq!(
            t.confirmed_sat + t.unresolved_sat + t.unallocated_sat,
            50_000
        );
        assert!(!t.retry_authority && !t.funds_moved);
    }
    #[test]
    fn omitted_seats_and_empty_readback_do_not_release_allocations() {
        let initial = plan();
        assert_totals(&initial, (0, 49_994, 6, 0));
        let next = initial.observe(&[good(intent(3))]).unwrap();
        assert_totals(&next, (7142, 42_852, 6, 1007));
        let missing = next.observe(&[]).unwrap();
        assert_totals(&missing, (7142, 42_852, 6, 1007));
        assert_eq!(
            missing.slots()[2].assessment().observation,
            Observation::PriorConfirmationRetained
        );
        assert!(!missing.review_required());
        assert_eq!(missing.observe(&[]).unwrap(), missing);
        // Existing partial helper remains a raw subset sum: this value must not
        // be treated as the unallocated budget of a complete plan.
        let raw_subset = read_batch(77, 50_000, &[]).unwrap();
        assert_eq!(raw_subset.unallocated_sat, 50_000);
    }
    #[test]
    fn delayed_one_sided_ack_never_promotes_until_exact_dual_readback() {
        let i = intent(1);
        let pair = good(i);
        let initial = plan();
        let receiver_only = Readback {
            sender: Sender::Unavailable,
            ..pair
        };
        let sender_only = Readback {
            receiver: Receiver::Unavailable,
            ..pair
        };
        for updates in [[receiver_only, sender_only], [sender_only, receiver_only]] {
            let s = initial
                .observe(&updates[..1])
                .unwrap()
                .observe(&updates[1..])
                .unwrap();
            assert_totals(&s, (0, 49_994, 6, 0));
            let exact = s.observe(&[pair]).unwrap();
            assert_totals(&exact, (7142, 42_852, 6, 1007));
        }
    }
    #[test]
    fn ordering_and_repeated_observations_are_idempotent() {
        let initial = plan();
        let all: Vec<_> = (1..=7).map(|s| good(intent(s))).collect();
        let mut backwards = all.clone();
        backwards.reverse();
        let a = initial.observe(&all).unwrap();
        let b = initial.observe(&backwards).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.observe(&all).unwrap(), a);
        assert_totals(&a, (49_994, 0, 6, 7049));
    }
    #[test]
    fn stale_or_contradictory_observations_retain_receipt_and_sticky_review() {
        let pair = good(intent(1));
        let s = plan().observe(&[pair]).unwrap();
        let conflict = s
            .observe(&[Readback {
                sender: Sender::Failed,
                receiver: Receiver::Open,
                ..pair
            }])
            .unwrap();
        assert_eq!(
            conflict.slots()[0].assessment().observation,
            Observation::PriorConfirmationDisputed
        );
        assert!(conflict.review_required());
        let recovered = conflict.observe(&[pair]).unwrap();
        assert_eq!(
            recovered.slots()[0].assessment().observation,
            Observation::Confirmed
        );
        assert!(recovered.review_required());
        let missing = recovered.observe(&[]).unwrap();
        assert!(missing.review_required());
        assert_totals(&missing, (7142, 42_852, 6, 1007));
    }
    #[test]
    fn mismatch_and_duplicate_updates_fail_without_mutating_previous_snapshot() {
        let initial = plan().observe(&[good(intent(1))]).unwrap();
        let preserved = initial.clone();
        let a = good(intent(2));
        for changed in [
            Intent {
                case: 78,
                ..a.intent
            },
            Intent {
                attempt: 999,
                ..a.intent
            },
            Intent {
                invoice: 999,
                ..a.intent
            },
            Intent {
                amount_sat: 7141,
                ..a.intent
            },
            Intent {
                fee_cap_msat: 1,
                ..a.intent
            },
            Intent {
                seat: 99,
                ..a.intent
            },
        ] {
            assert!(
                initial
                    .observe(&[
                        good(intent(3)),
                        Readback {
                            intent: changed,
                            ..a
                        }
                    ])
                    .is_err()
            );
            assert_eq!(initial, preserved);
        }
        assert!(initial.observe(&[a, a]).is_err());
        assert_eq!(initial, preserved);
    }
    #[test]
    fn invalid_plan_rejected_and_conflict_before_confirmation_remains_visible() {
        let a = intent(1);
        assert!(Snapshot::new(77, 50_000, &[]).is_err());
        assert!(Snapshot::new(77, 50_000, &[a, a]).is_err());
        assert!(Snapshot::new(77, 1, &[a]).is_err());
        let pair = good(a);
        let flagged = plan()
            .observe(&[Readback {
                receiver: Receiver::Open,
                ..pair
            }])
            .unwrap();
        assert!(flagged.review_required());
        assert_totals(&flagged, (0, 49_994, 6, 0));
        let later = flagged.observe(&[pair]).unwrap();
        assert!(later.review_required());
        assert_totals(&later, (7142, 42_852, 6, 1007));
    }
    #[test]
    fn exhaustive_three_round_readbacks_preserve_budget_and_confirmation() {
        let i = intent(1);
        let exact = good(i);
        let Sender::Succeeded(receipt) = exact.sender else {
            unreachable!()
        };
        let senders = [
            Sender::Unavailable,
            Sender::Pending,
            Sender::Failed,
            exact.sender,
            Sender::Succeeded(Receipt {
                amount_sat: i.amount_sat + 1,
                ..receipt
            }),
        ];
        let receivers = [
            Receiver::Unavailable,
            Receiver::Open,
            exact.receiver,
            Receiver::Settled {
                invoice: 999,
                amount_sat: i.amount_sat,
            },
        ];
        let combinations: Vec<_> = senders
            .into_iter()
            .flat_map(|sender| {
                receivers.into_iter().map(move |receiver| Readback {
                    intent: i,
                    sender,
                    receiver,
                })
            })
            .collect();
        let initial = plan();
        let mut sequences = 0;
        let mut ever_confirmed = 0;
        for &a in &combinations {
            for &b in &combinations {
                for &c in &combinations {
                    let mut s = initial.clone();
                    let mut confirmed = false;
                    for update in [a, b, c] {
                        let previous_review = s.review_required();
                        s = s.observe(&[update]).unwrap();
                        confirmed |= update == exact;
                        assert_totals(
                            &s,
                            if confirmed {
                                (7142, 42_852, 6, 1007)
                            } else {
                                (0, 49_994, 6, 0)
                            },
                        );
                        assert!(!previous_review || s.review_required());
                    }
                    sequences += 1;
                    ever_confirmed += usize::from(confirmed);
                }
            }
        }
        assert_eq!((sequences, ever_confirmed), (8000, 1141));
        println!(
            "F1b 8000 three-round sequences; 1141 contain exact dual readback; 24000 steps conserve the same plan, no retry authority"
        );
    }
    #[test]
    fn all_128_seat_omission_patterns_before_and_after_confirmation() {
        let initial = plan();
        let all: Vec<_> = (1..=7).map(|seat| good(intent(seat))).collect();
        let fully_confirmed = initial.observe(&all).unwrap();
        let mut patterns = 0;
        for mask in 0_u8..128 {
            let present: Vec<_> = all
                .iter()
                .enumerate()
                .filter(|(index, _)| mask & (1_u8 << index) != 0)
                .map(|(_, u)| *u)
                .collect();
            let count = u64::from(mask.count_ones());
            let partial = initial.observe(&present).unwrap();
            assert_totals(
                &partial,
                (7142 * count, 7142 * (7 - count), 6, 1007 * count),
            );
            assert_eq!(partial.observe(&present).unwrap(), partial);
            let missing_after_success = fully_confirmed.observe(&present).unwrap();
            assert_totals(&missing_after_success, (49_994, 0, 6, 7049));
            assert_eq!(
                missing_after_success.observe(&present).unwrap(),
                missing_after_success
            );
            assert!(!partial.review_required() && !missing_after_success.review_required());
            patterns += 1;
        }
        assert_eq!(patterns, 128);
        println!(
            "F1b 128 seven-seat omission masks, each tested before and after confirmation and repeated"
        );
    }
}
