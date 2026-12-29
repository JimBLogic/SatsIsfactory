//! F1: synthetic acknowledgement observation, not payment execution or authority.
//! No network, invoice decoding, wallets, keys, persistent writes or actual funds.
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Intent {
    pub case: u64,
    pub seat: u16,
    pub attempt: u64,
    pub invoice: u64,
    pub amount_sat: u64,
    pub fee_cap_msat: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Receipt {
    pub attempt: u64,
    pub invoice: u64,
    pub amount_sat: u64,
    pub fee_msat: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Sender {
    Unavailable,
    Pending,
    Failed,
    Succeeded(Receipt),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Receiver {
    Unavailable,
    Open,
    Settled { invoice: u64, amount_sat: u64 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Observation {
    Unknown,
    FailedObserved,
    Inconsistent,
    Confirmed,
    PriorConfirmationRetained,
    PriorConfirmationDisputed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Record {
    pub intent: Intent,
    // Abstract durable previously verified synthetic evidence; not an actual LND receipt.
    pub prior_confirmed: Option<Receipt>,
    pub sender: Sender,
    pub receiver: Receiver,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Assessment {
    pub observation: Observation,
    pub confirmed_sat: u64,
    pub unresolved_sat: u64,
    pub confirmed_fee_msat: u64,
    pub retry_authority: bool,
}
fn matches(i: Intent, r: Receipt) -> bool {
    r.attempt == i.attempt
        && r.invoice == i.invoice
        && r.amount_sat == i.amount_sat
        && r.fee_msat <= i.fee_cap_msat
}

pub fn assess(record: Record) -> Result<Assessment, &'static str> {
    let i = record.intent;
    if i.amount_sat == 0 || i.case == 0 || i.attempt == 0 || i.invoice == 0 {
        return Err("invalid synthetic intent");
    }
    let prior = record.prior_confirmed;
    if prior.is_some_and(|p| !matches(i, p)) {
        return Err("invalid prior confirmation");
    }
    let sender_exact = matches!(record.sender,Sender::Succeeded(r) if matches(i,r));
    let receiver_exact = matches!(record.receiver,Receiver::Settled{invoice,amount_sat} if invoice==i.invoice && amount_sat==i.amount_sat);
    let inconsistent = matches!(record.sender,Sender::Succeeded(r) if !matches(i,r))
        || matches!(record.receiver,Receiver::Settled{invoice,amount_sat} if invoice!=i.invoice || amount_sat!=i.amount_sat)
        || (record.sender == Sender::Failed && receiver_exact)
        || (sender_exact && record.receiver == Receiver::Open)
        || (record.sender == Sender::Pending && receiver_exact);
    // A prior confirmed record remains an accounting fact even when subsequent
    // queries fail. Contradictory observations flag a review; do not reverse it.
    if let Some(p) = prior {
        let changed_fee = matches!(record.sender,Sender::Succeeded(r) if r!=p);
        let contradiction = inconsistent
            || changed_fee
            || matches!(record.sender, Sender::Failed | Sender::Pending)
            || record.receiver == Receiver::Open;
        return Ok(Assessment {
            observation: if contradiction {
                Observation::PriorConfirmationDisputed
            } else if sender_exact && receiver_exact {
                Observation::Confirmed
            } else {
                Observation::PriorConfirmationRetained
            },
            confirmed_sat: i.amount_sat,
            unresolved_sat: 0,
            confirmed_fee_msat: p.fee_msat,
            retry_authority: false,
        });
    }
    if !inconsistent && sender_exact && receiver_exact {
        let Sender::Succeeded(r) = record.sender else {
            return Err("invalid sender");
        };
        return Ok(Assessment {
            observation: Observation::Confirmed,
            confirmed_sat: i.amount_sat,
            unresolved_sat: 0,
            confirmed_fee_msat: r.fee_msat,
            retry_authority: false,
        });
    }
    Ok(Assessment {
        observation: if inconsistent {
            Observation::Inconsistent
        } else if record.sender == Sender::Failed {
            Observation::FailedObserved
        } else {
            Observation::Unknown
        },
        confirmed_sat: 0,
        unresolved_sat: i.amount_sat,
        confirmed_fee_msat: 0,
        retry_authority: false,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Totals {
    pub confirmed_sat: u64,
    pub unresolved_sat: u64,
    pub unallocated_sat: u64,
    pub confirmed_fee_msat: u64,
    pub retry_authority: bool,
    pub funds_moved: bool,
}
/// Pure readback of synthetic allocations. Invalid or duplicate entries fail
/// the entire batch. Unresolved attempts retain their full allocated amount.
pub fn read_batch(case: u64, budget: u64, records: &[Record]) -> Result<Totals, &'static str> {
    let mut seats = BTreeSet::new();
    let mut attempts = BTreeSet::new();
    let mut invoices = BTreeSet::new();
    let (mut confirmed, mut unresolved, mut fee) = (0_u64, 0_u64, 0_u64);
    for r in records {
        let i = r.intent;
        if i.case != case
            || !seats.insert(i.seat)
            || !attempts.insert(i.attempt)
            || !invoices.insert(i.invoice)
        {
            return Err("wrong case or duplicate observation identity");
        }
        let a = assess(*r)?;
        confirmed = confirmed
            .checked_add(a.confirmed_sat)
            .ok_or("amount overflow")?;
        unresolved = unresolved
            .checked_add(a.unresolved_sat)
            .ok_or("amount overflow")?;
        fee = fee
            .checked_add(a.confirmed_fee_msat)
            .ok_or("fee overflow")?;
    }
    let allocated = confirmed.checked_add(unresolved).ok_or("amount overflow")?;
    let unallocated = budget.checked_sub(allocated).ok_or("budget exceeded")?;
    Ok(Totals {
        confirmed_sat: confirmed,
        unresolved_sat: unresolved,
        unallocated_sat: unallocated,
        confirmed_fee_msat: fee,
        retry_authority: false,
        funds_moved: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(seat: u16) -> Record {
        let i = Intent {
            case: 77,
            seat,
            attempt: 100 + u64::from(seat),
            invoice: 200 + u64::from(seat),
            amount_sat: 7142,
            fee_cap_msat: 100_000,
        };
        Record {
            intent: i,
            prior_confirmed: None,
            sender: Sender::Unavailable,
            receiver: Receiver::Unavailable,
        }
    }
    fn receipt(r: Record) -> Receipt {
        Receipt {
            attempt: r.intent.attempt,
            invoice: r.intent.invoice,
            amount_sat: r.intent.amount_sat,
            fee_msat: 1007,
        }
    }
    fn settled(r: Record) -> Receiver {
        Receiver::Settled {
            invoice: r.intent.invoice,
            amount_sat: r.intent.amount_sat,
        }
    }
    #[test]
    fn all_twenty_sender_receiver_combinations() {
        let base = fixture(1);
        let good = receipt(base);
        let sender = [
            Sender::Unavailable,
            Sender::Pending,
            Sender::Failed,
            Sender::Succeeded(good),
            Sender::Succeeded(Receipt {
                amount_sat: 7143,
                ..good
            }),
        ];
        let receiver = [
            Receiver::Unavailable,
            Receiver::Open,
            settled(base),
            Receiver::Settled {
                invoice: 999,
                amount_sat: 7142,
            },
        ];
        let mut confirms = 0;
        for s in sender {
            for r in receiver {
                let a = assess(Record {
                    sender: s,
                    receiver: r,
                    ..base
                })
                .unwrap();
                assert!(!a.retry_authority);
                assert_eq!(a.confirmed_sat + a.unresolved_sat, 7142);
                if a.observation == Observation::Confirmed {
                    confirms += 1;
                    assert_eq!(s, Sender::Succeeded(good));
                    assert_eq!(r, settled(base));
                }
            }
        }
        assert_eq!(confirms, 1);
        println!("F1 20 combinations: exact dual readback=1, no retry authority=20");
    }
    #[test]
    fn insufficient_or_wrong_readback_never_confirms() {
        let b = fixture(1);
        for bad in [
            Receipt {
                attempt: 999,
                ..receipt(b)
            },
            Receipt {
                invoice: 999,
                ..receipt(b)
            },
            Receipt {
                amount_sat: 7141,
                ..receipt(b)
            },
            Receipt {
                fee_msat: 100001,
                ..receipt(b)
            },
        ] {
            let a = assess(Record {
                sender: Sender::Succeeded(bad),
                receiver: settled(b),
                ..b
            })
            .unwrap();
            assert_eq!(a.observation, Observation::Inconsistent);
            assert_eq!(a.unresolved_sat, 7142);
            assert!(!a.retry_authority);
        }
    }
    #[test]
    fn prior_confirmed_retained_on_missing_receipts() {
        let b = fixture(1);
        let a = assess(Record {
            prior_confirmed: Some(receipt(b)),
            ..b
        })
        .unwrap();
        assert_eq!(a.observation, Observation::PriorConfirmationRetained);
        assert_eq!(
            (a.confirmed_sat, a.unresolved_sat, a.confirmed_fee_msat),
            (7142, 0, 1007)
        );
        assert!(!a.retry_authority);
    }
    #[test]
    fn contradictory_observation_flags_not_reverses_prior_confirmation() {
        let b = fixture(1);
        let a = assess(Record {
            prior_confirmed: Some(receipt(b)),
            sender: Sender::Failed,
            receiver: Receiver::Open,
            ..b
        })
        .unwrap();
        assert_eq!(a.observation, Observation::PriorConfirmationDisputed);
        assert_eq!(a.confirmed_sat, 7142);
        assert!(!a.retry_authority);
        let revised = Receipt {
            fee_msat: 1008,
            ..receipt(b)
        };
        let a = assess(Record {
            prior_confirmed: Some(receipt(b)),
            sender: Sender::Succeeded(revised),
            receiver: settled(b),
            ..b
        })
        .unwrap();
        assert_eq!(a.observation, Observation::PriorConfirmationDisputed);
        assert_eq!(a.confirmed_fee_msat, 1007);
    }
    #[test]
    fn invalid_prior_evidence_rejected() {
        let b = fixture(1);
        assert!(
            assess(Record {
                prior_confirmed: Some(Receipt {
                    invoice: 999,
                    ..receipt(b)
                }),
                ..b
            })
            .is_err()
        );
    }
    #[test]
    fn seven_seats_conserve_budget_with_unknowns_and_conflicts() {
        let mut records: Vec<_> = (1..=7).map(fixture).collect();
        for r in &mut records[..4] {
            r.sender = Sender::Succeeded(receipt(*r));
            r.receiver = settled(*r);
        }
        records[4].sender = Sender::Succeeded(receipt(records[4])); // missing receiver
        records[5].sender = Sender::Failed;
        records[6].receiver = Receiver::Settled {
            invoice: 999,
            amount_sat: 7142,
        };
        let t = read_batch(77, 50_000, &records).unwrap();
        assert_eq!(
            (t.confirmed_sat, t.unresolved_sat, t.unallocated_sat),
            (28_568, 21_426, 6)
        );
        assert_eq!(t.confirmed_fee_msat, 4028);
        assert!(!t.retry_authority && !t.funds_moved);
        println!(
            "F1 seven seats: confirmed_sat=28568 unresolved_sat=21426 unallocated_sat=6, no movements"
        );
        // Repeat readback does not accumulate or change a balance.
        assert_eq!(read_batch(77, 50_000, &records).unwrap(), t);
    }
    #[test]
    fn duplicates_wrong_cases_overspend_and_overflow_fail_entire_batch() {
        let a = fixture(1);
        let b = fixture(2);
        for duplicate in [
            Record {
                intent: Intent {
                    seat: a.intent.seat,
                    ..b.intent
                },
                ..b
            },
            Record {
                intent: Intent {
                    attempt: a.intent.attempt,
                    ..b.intent
                },
                ..b
            },
            Record {
                intent: Intent {
                    invoice: a.intent.invoice,
                    ..b.intent
                },
                ..b
            },
            Record {
                intent: Intent {
                    case: 78,
                    ..b.intent
                },
                ..b
            },
        ] {
            assert!(read_batch(77, 50000, &[a, duplicate]).is_err());
        }
        assert!(read_batch(77, 7141, &[a]).is_err());
        let huge = Record {
            intent: Intent {
                amount_sat: u64::MAX,
                ..a.intent
            },
            ..a
        };
        assert!(read_batch(77, u64::MAX, &[huge, b]).is_err());
    }
    #[test]
    fn invalid_intent_and_no_implicit_authority() {
        let b = fixture(1);
        assert!(
            assess(Record {
                intent: Intent {
                    amount_sat: 0,
                    ..b.intent
                },
                ..b
            })
            .is_err()
        );
        let a = assess(Record {
            sender: Sender::Failed,
            ..b
        })
        .unwrap();
        assert_eq!(a.observation, Observation::FailedObserved);
        assert_eq!(a.unresolved_sat, 7142);
        assert!(!a.retry_authority);
    }
}

pub mod replay;
pub mod snapshot;
