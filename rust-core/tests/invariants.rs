#![allow(clippy::unwrap_used, clippy::expect_used)]
use satsisfactory_core::{
    Error, EscrowTerms, LARGE_TRADE, MAX_MONEY, MAX_TIMESTAMP, Outcome, Panel, Sats, Shares,
    Submission, Tally,
};

fn s(value: u64) -> Sats {
    Sats::new(value).unwrap()
}

#[test]
fn money_bounds_overflow_underflow() {
    assert_eq!(Sats::new(MAX_MONEY + 1), Err(Error::Amount));
    assert_eq!(s(MAX_MONEY).checked_add(s(1)), Err(Error::Amount));
    assert_eq!(s(0).checked_sub(s(1)), Err(Error::Arithmetic));
    assert_eq!(s(MAX_MONEY).checked_mul(u64::MAX), Err(Error::Arithmetic));
    assert_eq!(s(MAX_MONEY).checked_mul(2), Err(Error::Amount));
}

#[test]
fn exact_fee_rounding_no_float() {
    assert_eq!(s(50_000_003).ceil_fraction(2, 10_000), Ok(s(10_001)));
    assert_eq!(s(7).ceil_fraction(0, 1), Ok(s(0)));
    assert_eq!(
        s(MAX_MONEY).ceil_fraction(u64::MAX, u64::MAX),
        Ok(s(MAX_MONEY))
    );
    assert_eq!(s(1).ceil_fraction(1, u64::MAX), Ok(s(1)));
    assert_eq!(s(1).ceil_fraction(1, 0), Err(Error::Fee));
    assert_eq!(s(1).ceil_fraction(2, 1), Err(Error::Fee));
}

#[test]
fn all_payouts_conserve_every_sat() {
    for amount in (1..=10_000).chain([
        LARGE_TRADE - 1,
        LARGE_TRADE,
        LARGE_TRADE + 1,
        1_000_000_000,
        MAX_MONEY,
    ]) {
        for o in [Outcome::Seller100, Outcome::Buyer100, Outcome::Seller70] {
            let allocation = Shares::for_outcome(s(amount), o).unwrap();
            assert_eq!(
                allocation.buyer.checked_add(allocation.seller),
                Ok(s(amount))
            );
            let expected = match o {
                Outcome::Seller100 => amount,
                Outcome::Buyer100 => 0,
                Outcome::Seller70 => amount * 7 / 10,
            };
            assert_eq!(allocation.seller.get(), expected);
        }
        let half = Shares::preagreed_half(s(amount)).unwrap();
        assert_eq!(half.seller.get(), amount / 2);
        assert_eq!(half.buyer.get() + half.seller.get(), amount);
    }
    assert_eq!(
        Shares::for_outcome(s(0), Outcome::Seller100),
        Err(Error::Amount)
    );
}

#[test]
fn threshold_and_escrow_validations() {
    assert_eq!(Panel::for_amount(s(0)), Err(Error::Amount));
    assert_eq!(Panel::for_amount(s(LARGE_TRADE - 1)), Ok(Panel::Seven));
    assert_eq!(Panel::for_amount(s(LARGE_TRADE)), Ok(Panel::Ten));
    assert_eq!(Panel::from_size(5), Err(Error::Panel));
    assert_eq!(Panel::Seven.budget(s(10_000)), Ok(s(70_000)));
    assert_eq!(
        EscrowTerms::new(s(9_999), s(1_000), Panel::Seven, 2),
        Err(Error::Amount)
    );
    assert_eq!(
        EscrowTerms::new(s(10_000), s(2_001), Panel::Seven, 2),
        Err(Error::Fee)
    );
    assert_eq!(
        EscrowTerms::new(s(10_000), s(999), Panel::Seven, 2),
        Err(Error::Fee)
    );
    assert_eq!(
        EscrowTerms::new(s(10_000), s(1_000), Panel::Seven, 1),
        Err(Error::Delay)
    );
    assert_eq!(
        EscrowTerms::new(s(10_000), s(1_000), Panel::Seven, 145),
        Err(Error::Delay)
    );
    assert_eq!(
        EscrowTerms::linked(s(LARGE_TRADE), s(2_000), Panel::Seven, 2),
        Err(Error::Panel)
    );
    let good = EscrowTerms::linked(s(LARGE_TRADE), s(2_000), Panel::Ten, 144).unwrap();
    assert_eq!(good.funded(), Ok(s(LARGE_TRADE + 2_000)));
}

#[test]
fn tally_rejects_bad_time_nonmembers_and_finalization_errors() {
    assert!(matches!(
        Tally::new(s(100), s(101), 10, 20),
        Err(Error::Fee)
    ));
    assert!(matches!(
        Tally::new(s(100), s(1), 20, 20),
        Err(Error::Timing)
    ));
    assert!(matches!(
        Tally::new(s(100), s(1), 10, MAX_TIMESTAMP + 1),
        Err(Error::Timing)
    ));
    assert!(matches!(
        Tally::new(s(MAX_MONEY), s(MAX_MONEY), 10, 20),
        Err(Error::Amount)
    ));
    let mut t = Tally::new(s(100), s(1), 10, 20).unwrap();
    let o = Outcome::Seller100;
    assert_eq!(t.submit_validated_fixture(7, o, 10, 10), Err(Error::Juror));
    assert_eq!(t.submit_validated_fixture(0, o, 9, 10), Err(Error::Timing));
    assert_eq!(t.submit_validated_fixture(0, o, 12, 11), Err(Error::Timing));
    assert_eq!(t.submit_validated_fixture(0, o, 20, 20), Err(Error::Timing));
    assert_eq!(
        t.submit_validated_fixture(0, o, 10, 12),
        Ok(Submission::Accepted)
    );
    assert_eq!(t.submit_validated_fixture(1, o, 10, 11), Err(Error::Timing));
    assert_eq!(t.finalize(19), Err(Error::Timing));
    let a = t.finalize(20).unwrap();
    assert_eq!(a.verdict, None);
    assert_eq!(a.settlement_modelled, None);
    assert_eq!(a.compensation, s(1));
    assert_eq!(t.finalize(21), Ok(a));
    assert_eq!(
        t.submit_validated_fixture(1, o, 10, 12),
        Err(Error::Finalized)
    );
}

#[test]
fn duplicate_never_counts_equivocation_never_recovers() {
    let mut t = Tally::new(s(50_000_003), s(10_000), 10, 20).unwrap();
    for i in 0..5 {
        t.submit_validated_fixture(i, Outcome::Seller70, 10, 11)
            .unwrap();
    }
    assert_eq!(
        t.submit_validated_fixture(0, Outcome::Seller70, 10, 12),
        Ok(Submission::Duplicate)
    );
    assert_eq!(
        t.submit_validated_fixture(0, Outcome::Buyer100, 11, 12),
        Ok(Submission::Equivocation)
    );
    assert_eq!(
        t.submit_validated_fixture(0, Outcome::Seller70, 12, 12),
        Ok(Submission::Equivocation)
    );
    let r = t.finalize(20).unwrap();
    assert_eq!(r.verdict, None);
    assert_eq!(
        (r.completed, r.equivocated, r.missing, r.compensation.get()),
        (4, 1, 2, 40_000)
    );
}

#[test]
fn all_1331_unordered_panel_state_distributions() {
    let mut scenarios = 0;
    for (n, q, amount) in [(7, 5, LARGE_TRADE - 1), (10, 7, LARGE_TRADE)] {
        for a in 0..=n {
            for b in 0..=n - a {
                for c in 0..=n - a - b {
                    for e in 0..=n - a - b - c {
                        let m = n - a - b - c - e;
                        let mut t = Tally::new(s(amount), s(123), 10, 20).unwrap();
                        let mut i = 0;
                        for (count, outcome) in [
                            (a, Outcome::Seller100),
                            (b, Outcome::Buyer100),
                            (c, Outcome::Seller70),
                        ] {
                            for _ in 0..count {
                                t.submit_validated_fixture(i, outcome, 10, 11).unwrap();
                                i += 1;
                            }
                        }
                        for _ in 0..e {
                            t.submit_validated_fixture(i, Outcome::Seller100, 10, 11)
                                .unwrap();
                            t.submit_validated_fixture(i, Outcome::Buyer100, 10, 11)
                                .unwrap();
                            i += 1;
                        }
                        let r = t.finalize(20).unwrap();
                        let expected = if a >= q {
                            Some(Outcome::Seller100)
                        } else if b >= q {
                            Some(Outcome::Buyer100)
                        } else if c >= q {
                            Some(Outcome::Seller70)
                        } else {
                            None
                        };
                        assert_eq!(r.verdict, expected);
                        assert_eq!(r.counts, [a, b, c]);
                        assert_eq!(r.completed, a + b + c);
                        assert_eq!(r.equivocated, e);
                        assert_eq!(r.missing, m);
                        assert_eq!(r.compensation.get(), 123 * u64::from(a + b + c));
                        assert_eq!(r.settlement_modelled.is_some(), expected.is_some());
                        scenarios += 1;
                    }
                }
            }
        }
    }
    // C(7+4,4)+C(10+4,4)
    assert_eq!(scenarios, 1331);
}
