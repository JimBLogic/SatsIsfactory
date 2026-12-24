//! Deterministic, offline reservation capacity model for a single synthetic 24h slot.
//! Not a real jury scheduler, proof of availability, selection fairness, or Sybil defense.
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const ELIGIBLE: usize = 198;
const SLOT_HOURS: u32 = 24;
const LARGE_PRINCIPAL_SAT: u64 = 100_000_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Policy {
    primary: usize,
    standby: usize,
    quorum: usize,
}
impl Policy {
    fn for_principal(sats: u64) -> Self {
        if sats < LARGE_PRINCIPAL_SAT {
            Self {
                primary: 7,
                standby: 5,
                quorum: 5,
            }
        } else {
            Self {
                primary: 10,
                standby: 6,
                quorum: 7,
            }
        }
    }

    fn width(self) -> usize {
        self.primary + self.standby
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct Reservation {
    policy: Policy,
    primary: Vec<usize>,
    standby: Vec<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Referral {
    InsufficientCapacity,
    DuplicateCase,
}

struct Slot {
    /// IDs 2..200 only: buyer=0 and seller=1 are excluded in this fixture.
    available: BTreeSet<usize>,
    reservations: BTreeMap<u64, Reservation>,
}

impl Slot {
    fn deterministic(percent: usize) -> Self {
        assert!(percent <= 100);
        let count = ELIGIBLE * percent / 100;
        Self {
            available: (2..2 + count).collect(),
            reservations: BTreeMap::new(),
        }
    }

    fn reserve(&mut self, case: u64, policy: Policy) -> Result<&Reservation, Referral> {
        if self.reservations.contains_key(&case) {
            return Err(Referral::DuplicateCase);
        }
        if self.available.len() < policy.width() {
            return Err(Referral::InsufficientCapacity);
        }
        // Ordered synthetic fixture, not a random draw or recommendation.
        let roster: Vec<_> = self
            .available
            .iter()
            .take(policy.width())
            .copied()
            .collect();
        for candidate in &roster {
            self.available.remove(candidate);
        }
        let reservation = Reservation {
            policy,
            primary: roster[..policy.primary].to_vec(),
            standby: roster[policy.primary..].to_vec(),
        };
        // Rosters cannot be modified or partially resized in the slot.
        // No release/rotation procedure is modeled. Conservatively hold for full slot.
        Ok(self.reservations.entry(case).or_insert(reservation))
    }

    fn unique(&self) -> bool {
        let mut assigned = BTreeSet::new();
        self.reservations.values().all(|r| {
            r.primary.len() == r.policy.primary
                && r.standby.len() == r.policy.standby
                && r.primary.iter().chain(&r.standby).all(|candidate| {
                    (2..200).contains(candidate)
                        && !self.available.contains(candidate)
                        && assigned.insert(*candidate)
                })
        })
    }
}

fn homogeneous(percent: usize, policy: Policy) -> Value {
    let mut slot = Slot::deterministic(percent);
    let initial = slot.available.len();
    let mut next_case = 0;
    while slot.reserve(next_case, policy).is_ok() {
        next_case += 1;
    }
    json!({
        "available_candidates": initial,
        "max_whole_cases_same_slot": slot.reservations.len(),
        "unused_candidates": slot.available.len(),
        "overcapacity_action": "REFERRAL_REQUIRED_NO_AUTOMATIC_DECISION",
        "reserved_candidates_unique": slot.unique(),
        "jury_size": policy.primary,
        "standby_slots": policy.standby,
        "quorum": policy.quorum,
    })
}

pub fn run() -> Result<Value, Box<dyn std::error::Error>> {
    let small = Policy::for_principal(50_000_000);
    let large = Policy::for_principal(100_000_000);
    let rows: Vec<_> = [25, 50, 75, 100]
        .into_iter()
        .map(|percent| {
            json!({
                "synthetic_available_percent": percent,
                "small_cases": homogeneous(percent, small),
                "large_cases": homogeneous(percent, large),
            })
        })
        .collect();
    let mut mixed = Slot::deterministic(25);
    for (case, policy) in [(1, small), (2, large), (3, small)] {
        mixed
            .reserve(case, policy)
            .map_err(|e| format!("fixture allocation failed: {e:?}"))?;
    }
    let before = mixed.reservations.clone();
    let insufficient = mixed.reserve(4, large) == Err(Referral::InsufficientCapacity);
    let duplicate = mixed.reserve(1, small) == Err(Referral::DuplicateCase);
    Ok(json!({
        "mode": "OFFLINE_SYNTHETIC_SLOT_CAPACITY",
        "slot_hours": SLOT_HOURS,
        "eligible_candidates_assumed": ELIGIBLE,
        "availability_counts_are_floor_of_fixture_percent": true,
        "reservation_held_for_entire_slot": true,
        "availability_or_human_presence_verified": false,
        "selection_fairness_or_sybil_resistance_verified": false,
        "payment_authorized": false,
        "capacity_table": rows,
        "mixed_case_fixture": {
            "available_candidates": 49,
            "small_cases_reserved": 2,
            "large_cases_reserved": 1,
            "reserved_unique": mixed.unique(),
            "unassigned_candidates": mixed.available.len(),
            "next_large_case_refused": insufficient,
            "duplicate_case_refused": duplicate,
            "existing_rosters_unchanged": mixed.reservations == before,
            "insufficient_capacity_action": "EXPLICIT_REFERRAL_NO_SILENT_ROSTER_SHRINKING",
        },
        "limits": [
            "Candidate roles are presumed eligible and available in a deterministic fixture.",
            "Capacity counts are arithmetic upper bounds for this conservative policy, not demand or attendance predictions.",
            "No overlapping-slot policy, actual reallocation or human availability verification is present.",
            "No payment, live identity, real randomness or cryptographic lottery."
        ]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_floor_counts_and_capacity() {
        for (percent, count, small_max, large_max) in [
            (25, 49, 4, 3),
            (50, 99, 8, 6),
            (75, 148, 12, 9),
            (100, 198, 16, 12),
        ] {
            let small = homogeneous(percent, Policy::for_principal(50_000_000));
            let large = homogeneous(percent, Policy::for_principal(100_000_000));
            assert_eq!(small["available_candidates"], count);
            assert_eq!(large["available_candidates"], count);
            assert_eq!(small["max_whole_cases_same_slot"], small_max);
            assert_eq!(large["max_whole_cases_same_slot"], large_max);
            assert_eq!(small["reserved_candidates_unique"], true);
            assert_eq!(large["reserved_candidates_unique"], true);
            assert_eq!(small["unused_candidates"], count - small_max * 12);
            assert_eq!(large["unused_candidates"], count - large_max * 16);
        }
    }

    #[test]
    fn freeze_mixed_rosters_and_refuse_overbooking() {
        let mut slot = Slot::deterministic(25);
        let small = Policy::for_principal(50_000_000);
        let large = Policy::for_principal(100_000_000);
        assert!(slot.reserve(1, small).is_ok());
        assert!(slot.reserve(2, large).is_ok());
        assert!(slot.reserve(3, small).is_ok());
        let before = slot.reservations.clone();
        let available_before = slot.available.clone();
        assert!(slot.unique());
        assert_eq!(slot.available.len(), 9);
        assert_eq!(slot.reserve(4, large), Err(Referral::InsufficientCapacity));
        assert_eq!(slot.reserve(5, small), Err(Referral::InsufficientCapacity));
        assert_eq!(slot.reserve(1, large), Err(Referral::DuplicateCase));
        assert_eq!(slot.reservations, before);
        assert_eq!(slot.available, available_before);
    }

    #[test]
    fn no_available_candidates_or_silent_roster_reduction() {
        let mut slot = Slot::deterministic(0);
        let policy = Policy::for_principal(LARGE_PRINCIPAL_SAT);
        assert_eq!(slot.reserve(8, policy), Err(Referral::InsufficientCapacity));
        assert!(slot.reservations.is_empty());
    }

    #[test]
    fn threshold_boundary_keeps_required_quorum_and_standbys() {
        assert_eq!(
            Policy::for_principal(LARGE_PRINCIPAL_SAT - 1),
            Policy {
                primary: 7,
                standby: 5,
                quorum: 5
            }
        );
        assert_eq!(
            Policy::for_principal(LARGE_PRINCIPAL_SAT),
            Policy {
                primary: 10,
                standby: 6,
                quorum: 7
            }
        );
    }

    #[test]
    fn aggregate_is_synthetic_not_financial_or_real_world_claim() {
        let result = run();
        assert!(result.is_ok());
        if let Ok(value) = result {
            assert_eq!(value["payment_authorized"], false);
            assert_eq!(value["availability_or_human_presence_verified"], false);
            assert_eq!(
                value["selection_fairness_or_sybil_resistance_verified"],
                false
            );
            assert_eq!(
                value["mixed_case_fixture"]["existing_rosters_unchanged"],
                true
            );
        }
    }
}
