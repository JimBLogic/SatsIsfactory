//! Bounded synthetic peer graph. No native LN nodes, network, invoices or real funds.
use serde_json::{Value, json};
use std::collections::{BTreeSet, VecDeque};
use std::error::Error;
const N: usize = 500;
const CAP: u64 = 10_000_000;
const HALF: u64 = CAP / 2;
const OFFSETS: [usize; 3] = [1, 7, 31];
fn reward(h: u64) -> u64 {
    5_000_000_000 >> (h / 150)
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Channel {
    a: usize,
    b: usize,
    a_balance: u64,
    b_balance: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Mesh {
    channels: Vec<Channel>,
    adj: Vec<Vec<(usize, usize)>>,
    online: Vec<bool>,
    wallets: Vec<u64>,
    treasury: Vec<u64>,
    reserve: u64,
    settled: BTreeSet<u64>,
    fee_attribution: Vec<u64>,
}
impl Mesh {
    fn new() -> Self {
        let mut channels = Vec::new();
        let mut adj = vec![Vec::new(); N];
        for a in 0..N {
            for offset in OFFSETS {
                let b = (a + offset) % N;
                let id = channels.len();
                channels.push(Channel {
                    a,
                    b,
                    a_balance: HALF,
                    b_balance: HALF,
                });
                adj[a].push((b, id));
                adj[b].push((a, id));
            }
        }
        let wallets = (1..=N as u64).map(|h| reward(h) / 5).collect();
        let treasury = (1..=N as u64)
            .map(|h| reward(h) - reward(h) / 5 - 6 * HALF)
            .collect();
        Self {
            channels,
            adj,
            online: vec![true; N],
            wallets,
            treasury,
            reserve: (501..=600).map(reward).sum(),
            settled: BTreeSet::new(),
            fee_attribution: vec![0; N],
        }
    }
    fn total(&self) -> u64 {
        self.wallets.iter().sum::<u64>()
            + self.treasury.iter().sum::<u64>()
            + self
                .channels
                .iter()
                .map(|c| c.a_balance + c.b_balance)
                .sum::<u64>()
            + self.reserve
    }
    fn verify(&self) -> bool {
        self.total() == (1..=600).map(reward).sum::<u64>()
            && self.channels.len() == 1500
            && self
                .channels
                .iter()
                .all(|c| c.a_balance + c.b_balance == CAP)
            && self
                .channels
                .iter()
                .map(|c| (c.a.min(c.b), c.a.max(c.b)))
                .collect::<BTreeSet<_>>()
                .len()
                == 1500
    }
    fn route(&self, src: usize, dst: usize, amount: u64) -> Result<Vec<usize>, &'static str> {
        if src >= N
            || dst >= N
            || src == dst
            || amount == 0
            || amount > CAP
            || !self.online[src]
            || !self.online[dst]
        {
            return Err("invalid or offline endpoints");
        }
        // Bounded BFS chooses an amount-capable path; an additional fee check occurs during preflight.
        let mut parent = vec![None; N];
        let mut visited = vec![false; N];
        let mut queue = VecDeque::from([src]);
        visited[src] = true;
        while let Some(u) = queue.pop_front() {
            if u == dst {
                break;
            }
            for &(v, i) in &self.adj[u] {
                let c = &self.channels[i];
                let balance = if c.a == u { c.a_balance } else { c.b_balance };
                if !visited[v] && self.online[v] && balance >= amount {
                    visited[v] = true;
                    parent[v] = Some(u);
                    queue.push_back(v);
                }
            }
        }
        if !visited[dst] {
            return Err("no amount-capable connected path");
        }
        let mut path = vec![dst];
        let mut current = dst;
        while current != src {
            current = parent[current].ok_or("broken predecessor")?;
            path.push(current);
        }
        path.reverse();
        Ok(path)
    }
    fn send(&mut self, path: &[usize], amount: u64) -> Result<u64, &'static str> {
        if path.len() < 2
            || amount == 0
            || amount > CAP
            || path.iter().any(|i| *i >= N || !self.online[*i])
            || path.iter().copied().collect::<BTreeSet<_>>().len() != path.len()
        {
            return Err("invalid path");
        }
        let mut edges = Vec::new();
        let mut needed = amount;
        for (idx, pair) in path.windows(2).enumerate().rev() {
            let (u, v) = (pair[0], pair[1]);
            let (_, id) = self.adj[u]
                .iter()
                .find(|(n, _)| *n == v)
                .ok_or("not adjacent")?;
            let c = &self.channels[*id];
            let balance = if c.a == u { c.a_balance } else { c.b_balance };
            if balance < needed {
                return Err("insufficient directional channel liquidity");
            }
            edges.push((*id, u, needed));
            if idx > 0 {
                needed = needed
                    .checked_add(1 + needed / 1_000_000)
                    .ok_or("fee overflow")?;
            }
        }
        for (i, u, value) in edges {
            let c = &mut self.channels[i];
            if c.a == u {
                c.a_balance -= value;
                c.b_balance += value;
            } else {
                c.b_balance -= value;
                c.a_balance += value;
            }
        }
        // Calculate and attribute each intermediary's earned sats from backward required amounts.
        let mut downstream = amount;
        for node in path[1..path.len() - 1].iter().rev() {
            let fee = 1 + downstream / 1_000_000;
            self.fee_attribution[*node] += fee;
            downstream += fee;
        }
        Ok(needed - amount)
    }
    fn settle(
        &mut self,
        id: u64,
        buyer: usize,
        seller: usize,
        principal: u64,
        jury: &[usize],
    ) -> Result<Value, &'static str> {
        if self.settled.contains(&id) {
            return Err("duplicate case");
        }
        if buyer >= N
            || seller >= N
            || buyer == seller
            || ![50_000_000, 100_000_000].contains(&principal)
            || !self.online[buyer]
            || !self.online[seller]
        {
            return Err("invalid trade");
        }
        let expected = if principal == 50_000_000 { 7 } else { 10 };
        let distinct = jury.iter().copied().collect::<BTreeSet<_>>();
        if jury.len() != expected
            || distinct.len() != expected
            || distinct.contains(&buyer)
            || distinct.contains(&seller)
            || distinct.iter().any(|i| *i >= N)
        {
            return Err("invalid jury");
        }
        if self.wallets[buyer] < principal {
            return Err("insufficient wallet");
        }
        if !self.verify() {
            return Err("accounting invariant before");
        }
        let mut next = self.clone();
        let amount = principal / 1000 / expected as u64;
        let mut fees = 0;
        let mut hops = Vec::new();
        for &juror in jury {
            let path = next.route(buyer, juror, amount)?;
            fees += next.send(&path, amount)?;
            hops.push(path.len() - 1);
        }
        next.wallets[buyer] -= principal;
        next.wallets[seller] += principal;
        next.settled.insert(id);
        if !next.verify() {
            return Err("accounting invariant after");
        }
        *self = next;
        Ok(
            json!({"case_id":id,"buyer_index":buyer,"buyer_alias":crate::mined_identities::fixture_alias(buyer+1),"seller_index":seller,"seller_alias":crate::mined_identities::fixture_alias(seller+1),"principal_sats":principal,"juror_indices":jury,"juror_aliases":jury.iter().map(|j|crate::mined_identities::fixture_alias(j+1)).collect::<Vec<_>>(),"per_juror_sats":amount,"reward_paid_sats":amount*expected as u64,"illustrative_fee_sats":fees,"payment_hops":hops}),
        )
    }
}
fn pick(s: &mut u64) -> usize {
    *s = s
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*s >> 32) % N as u64) as usize
}
pub fn run() -> Result<Value, Box<dyn Error>> {
    let mut m = Mesh::new();
    let mut seed = 0x5a75_2026;
    let initial = m.total();
    let wallet_total = m.wallets.iter().sum::<u64>();
    let treasury_total = m.treasury.iter().sum::<u64>();
    let mut records = Vec::new();
    for id in 1..=32 {
        let principal = if id % 2 == 0 { 100_000_000 } else { 50_000_000 };
        let buyer = pick(&mut seed);
        let mut distinct = BTreeSet::from([buyer]);
        let seller = loop {
            let n = pick(&mut seed);
            if distinct.insert(n) {
                break n;
            }
        };
        let count = if principal == 50_000_000 { 7 } else { 10 };
        let mut jury = Vec::new();
        while jury.len() < count {
            let n = pick(&mut seed);
            if distinct.insert(n) {
                jury.push(n);
            }
        }
        records.push(m.settle(id, buyer, seller, principal, &jury)?);
    }
    Ok(
        json!({"status":"PASS_OFFLINE_PEER_MESH_ACCOUNTING_ONLY","actors":N,"modeled_nodes":N,"central_router":false,"offsets":OFFSETS,"channels":m.channels.len(),"degree_each":6,"channel_capacity_each_sats":CAP,"total_channel_capacity_sats":CAP*m.channels.len() as u64,"initial_wallet_total_sats":wallet_total,"unallocated_liquidity_treasury_sats":treasury_total,"separate_reserve_sats":m.reserve,"initial_total_sats":initial,"final_total_sats":m.total(),"attributed_forwarding_fee_sats_not_additional_issuance":m.fee_attribution.iter().sum::<u64>(),"fixture_cases":records,"limitations":["Synthetic fixed degree graph, not social acquaintances, live LN routing, actual node participation or decentralization proof.","Each endpoint contributes 5m sats per incident channel from its assigned 80% reward liquidity budget. The remaining treasury is unallocated.","BFS chooses an amount-capable path; fee-adjusted preflight may reject it and no alternative-route search occurs.","Integer sat forwarding fee is illustrative (1 sat base plus floor 1ppm); real fees are msat and policy-dependent.","Model preflights a cloned complete case; live LN payments are not batch-atomic. No on-chain fees, channel reserves, actual invoices, or production funds."]}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn topology() {
        let m = Mesh::new();
        assert!(m.verify());
        assert!(m.adj.iter().all(|a| a.len() == 6));
        assert_eq!(m.channels.len(), 1500);
    }
    #[test]
    fn disconnected() {
        let mut m = Mesh::new();
        m.online[1..].fill(false);
        let before = m.clone();
        assert!(m.route(0, 20, 1000).is_err());
        assert_eq!(m, before);
    }
    #[test]
    fn insufficient() {
        let mut m = Mesh::new();
        let before = m.clone();
        assert!(m.send(&[0, 1], HALF + 1).is_err());
        assert_eq!(m, before);
    }
    #[test]
    fn duplicate_path() {
        let mut m = Mesh::new();
        let before = m.clone();
        assert!(m.send(&[0, 1, 0, 7], 1000).is_err());
        assert_eq!(m, before);
    }
    #[test]
    fn duplicate_case() -> Result<(), Box<dyn Error>> {
        let mut m = Mesh::new();
        let jury = [2, 3, 4, 5, 6, 7, 8];
        m.settle(1, 0, 1, 50_000_000, &jury)?;
        let before = m.clone();
        assert!(m.settle(1, 0, 1, 50_000_000, &jury).is_err());
        assert_eq!(m, before);
        Ok(())
    }
    #[test]
    fn exact_forwarding() -> Result<(), Box<dyn Error>> {
        let mut m = Mesh::new();
        let total = m.total();
        assert_eq!(m.send(&[0, 1, 2], 10_000)?, 1);
        assert_eq!(m.fee_attribution[1], 1);
        assert_eq!(m.total(), total);
        Ok(())
    }
    #[test]
    fn report() -> Result<(), Box<dyn Error>> {
        let r = run()?;
        assert_eq!(r["initial_total_sats"], r["final_total_sats"]);
        assert_eq!(r["fixture_cases"].as_array().ok_or("cases")?.len(), 32);
        Ok(())
    }
}
