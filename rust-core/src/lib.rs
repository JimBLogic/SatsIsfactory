//! Pure deterministic research policy. No networking, keys, signing or
//! broadcasts. Never treat a tally as proof of signatures or of real-world facts.
#![forbid(unsafe_code)]

use std::fmt;
pub mod beneficiary_proofs;
mod json_guard;
pub mod lnd_proof;
pub mod reward_binding;
pub mod rpc_doctor;
pub mod run_report;
pub mod settlement;
pub mod signed;

pub const MAX_MONEY: u64 = 21_000_000 * 100_000_000;
pub const LARGE_TRADE: u64 = 100_000_000;
pub const MAX_TIMESTAMP: u64 = i64::MAX as u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Amount,
    Arithmetic,
    Fee,
    Delay,
    Panel,
    Timing,
    Juror,
    Finalized,
    Ambiguous,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}

/// Integral satoshis, bounded by the Bitcoin monetary supply.
/// Zero is valid for an output share, not for a contract principal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sats(u64);
impl Sats {
    pub fn new(value: u64) -> Result<Self, Error> {
        if value > MAX_MONEY {
            Err(Error::Amount)
        } else {
            Ok(Self(value))
        }
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub fn checked_add(self, other: Self) -> Result<Self, Error> {
        Self::new(self.0.checked_add(other.0).ok_or(Error::Arithmetic)?)
    }

    pub fn checked_sub(self, other: Self) -> Result<Self, Error> {
        Self::new(self.0.checked_sub(other.0).ok_or(Error::Arithmetic)?)
    }

    /// Exact ceil(amount * numerator / denominator); never floating point.
    /// Caller supplies a fraction between zero and one (e.g. 2/10000).
    pub fn ceil_fraction(self, numerator: u64, denominator: u64) -> Result<Self, Error> {
        if denominator == 0 || numerator > denominator {
            return Err(Error::Fee);
        }
        let product = u128::from(self.0) * u128::from(numerator);
        let value = product.div_ceil(u128::from(denominator));
        Self::new(u64::try_from(value).map_err(|_| Error::Arithmetic)?)
    }

    fn floor_fraction(self, numerator: u64, denominator: u64) -> Result<Self, Error> {
        if denominator == 0 || numerator > denominator {
            return Err(Error::Amount);
        }
        let value = u128::from(self.0) * u128::from(numerator) / u128::from(denominator);
        Self::new(u64::try_from(value).map_err(|_| Error::Arithmetic)?)
    }

    pub fn checked_mul(self, factor: u64) -> Result<Self, Error> {
        Self::new(self.0.checked_mul(factor).ok_or(Error::Arithmetic)?)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Seller100,
    Buyer100,
    Seller70,
}
impl Outcome {
    const ALL: [Self; 3] = [Self::Seller100, Self::Buyer100, Self::Seller70];
    const fn index(self) -> usize {
        match self {
            Self::Seller100 => 0,
            Self::Buyer100 => 1,
            Self::Seller70 => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shares {
    pub buyer: Sats,
    pub seller: Sats,
}

impl Shares {
    pub fn for_outcome(principal: Sats, outcome: Outcome) -> Result<Self, Error> {
        if principal.get() == 0 {
            return Err(Error::Amount);
        }
        let seller = match outcome {
            Outcome::Seller100 => principal,
            Outcome::Buyer100 => Sats(0),
            Outcome::Seller70 => principal.floor_fraction(70, 100)?,
        };
        Ok(Self {
            buyer: principal.checked_sub(seller)?,
            seller,
        })
    }

    /// This is a mutually agreed lab template, NEVER an automatic judgement.
    pub fn preagreed_half(principal: Sats) -> Result<Self, Error> {
        if principal.get() == 0 {
            return Err(Error::Amount);
        }
        let seller = principal.floor_fraction(1, 2)?;
        Ok(Self {
            buyer: principal.checked_sub(seller)?,
            seller,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Seven,
    Ten,
}
impl Panel {
    pub fn from_size(n: u8) -> Result<Self, Error> {
        match n {
            7 => Ok(Self::Seven),
            10 => Ok(Self::Ten),
            _ => Err(Error::Panel),
        }
    }
    pub fn for_amount(amount: Sats) -> Result<Self, Error> {
        if amount.get() == 0 {
            return Err(Error::Amount);
        }
        Ok(if amount.get() < LARGE_TRADE {
            Self::Seven
        } else {
            Self::Ten
        })
    }
    pub const fn size(self) -> u8 {
        match self {
            Self::Seven => 7,
            Self::Ten => 10,
        }
    }
    pub const fn quorum(self) -> u8 {
        match self {
            Self::Seven => 5,
            Self::Ten => 7,
        }
    }
    pub const fn reserves(self) -> u8 {
        match self {
            Self::Seven => 5,
            Self::Ten => 6,
        }
    }
    /// Maximum total modeled remuneration, reserved for every selected juror.
    pub fn budget(self, per_juror: Sats) -> Result<Sats, Error> {
        per_juror.checked_mul(u64::from(self.size()))
    }
}

/// Mirrors the Python escrow fixture limits, not every admissible Bitcoin trade.
/// Standalone legacy fixtures can choose a supported panel explicitly; linked
/// agreements must additionally match the amount-based jury policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EscrowTerms {
    principal: Sats,
    spend_fee: Sats,
    panel: Panel,
    delay: u16,
}
impl EscrowTerms {
    pub fn new(principal: Sats, spend_fee: Sats, panel: Panel, delay: u16) -> Result<Self, Error> {
        let amount = principal.get();
        if !(10_000..=1_000_000_000).contains(&amount) {
            return Err(Error::Amount);
        }
        if !(1_000..=100_000.min(amount / 5)).contains(&spend_fee.get()) {
            return Err(Error::Fee);
        }
        if !(2..=144).contains(&delay) {
            return Err(Error::Delay);
        }
        Ok(Self {
            principal,
            spend_fee,
            panel,
            delay,
        })
    }
    pub fn linked(
        principal: Sats,
        spend_fee: Sats,
        panel: Panel,
        delay: u16,
    ) -> Result<Self, Error> {
        if Panel::for_amount(principal)? != panel {
            return Err(Error::Panel);
        }
        Self::new(principal, spend_fee, panel, delay)
    }
    pub fn funded(self) -> Result<Sats, Error> {
        self.principal.checked_add(self.spend_fee)
    }
    pub fn shares(self, outcome: Outcome) -> Result<Shares, Error> {
        Shares::for_outcome(self.principal, outcome)
    }
    pub fn recovery_template(self) -> Result<Shares, Error> {
        Shares::preagreed_half(self.principal)
    }
    pub const fn panel(self) -> Panel {
        self.panel
    }
    pub const fn delay(self) -> u16 {
        self.delay
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ballot {
    Missing,
    Cast(Outcome),
    Equivocated,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Submission {
    Accepted,
    Duplicate,
    Equivocation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TallyResult {
    /// None means no verdict. It is not a payout authorization.
    pub verdict: Option<Outcome>,
    pub counts: [u8; 3],
    pub completed: u8,
    pub equivocated: u8,
    pub missing: u8,
    pub compensation: Sats,
    pub settlement_modelled: Option<Shares>,
}

#[derive(Debug)]
pub struct Tally {
    panel: Panel,
    principal: Sats,
    per_juror: Sats,
    open: u64,
    deadline: u64,
    last_observed: u64,
    ballots: [Ballot; 10],
    finalized: Option<TallyResult>,
}

impl Tally {
    pub fn new(principal: Sats, per_juror: Sats, open: u64, deadline: u64) -> Result<Self, Error> {
        let panel = Panel::for_amount(principal)?;
        if per_juror > principal {
            return Err(Error::Fee);
        }
        panel.budget(per_juror)?;
        if open >= deadline || deadline > MAX_TIMESTAMP {
            return Err(Error::Timing);
        }
        Ok(Self {
            panel,
            principal,
            per_juror,
            open,
            deadline,
            last_observed: open,
            ballots: [Ballot::Missing; 10],
            finalized: None,
        })
    }

    /// ONLY for votes whose identity, case binding, signature and payload have
    /// already been checked externally. This does NOT verify cryptography.
    /// 'juror' is the zero-based slot of an already-frozen roster.
    pub fn submit_validated_fixture(
        &mut self,
        juror: u8,
        outcome: Outcome,
        signed_at: u64,
        observed_at: u64,
    ) -> Result<Submission, Error> {
        if self.finalized.is_some() {
            return Err(Error::Finalized);
        }
        if juror >= self.panel.size() {
            return Err(Error::Juror);
        }
        if observed_at < self.last_observed
            || observed_at >= self.deadline
            || signed_at < self.open
            || signed_at > observed_at
        {
            return Err(Error::Timing);
        }
        self.last_observed = observed_at;
        let slot = &mut self.ballots[usize::from(juror)];
        match *slot {
            Ballot::Missing => {
                *slot = Ballot::Cast(outcome);
                Ok(Submission::Accepted)
            }
            Ballot::Cast(previous) if previous == outcome => Ok(Submission::Duplicate),
            Ballot::Cast(_) => {
                *slot = Ballot::Equivocated;
                Ok(Submission::Equivocation)
            }
            Ballot::Equivocated => Ok(Submission::Equivocation),
        }
    }

    pub fn finalize(&mut self, now: u64) -> Result<TallyResult, Error> {
        if now < self.deadline || now > MAX_TIMESTAMP {
            return Err(Error::Timing);
        }
        if let Some(result) = self.finalized {
            return Ok(result);
        }
        let mut counts = [0_u8; 3];
        let mut missing = 0_u8;
        let mut equivocated = 0_u8;
        for ballot in &self.ballots[..usize::from(self.panel.size())] {
            match ballot {
                Ballot::Missing => missing += 1,
                Ballot::Equivocated => equivocated += 1,
                Ballot::Cast(outcome) => counts[outcome.index()] += 1,
            }
        }
        let mut verdict = None;
        for outcome in Outcome::ALL {
            if counts[outcome.index()] >= self.panel.quorum() {
                if verdict.is_some() {
                    return Err(Error::Ambiguous);
                }
                verdict = Some(outcome);
            }
        }
        let completed = counts.iter().sum::<u8>();
        let compensation = self.per_juror.checked_mul(u64::from(completed))?;
        let settlement_modelled = verdict
            .map(|o| Shares::for_outcome(self.principal, o))
            .transpose()?;
        let result = TallyResult {
            verdict,
            counts,
            completed,
            equivocated,
            missing,
            compensation,
            settlement_modelled,
        };
        self.finalized = Some(result);
        Ok(result)
    }
}
