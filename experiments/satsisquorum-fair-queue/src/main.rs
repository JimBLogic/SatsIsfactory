use satsisquorum_fair_queue::{
    mix, reserve, schedule, Case, Outcome, Reservation, CREDIT, POPULATION, SHIFTS,
};
use std::{
    env, fs,
    io::{self, BufWriter, Write},
    path::Path,
};

fn simulate(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let mut log = BufWriter::new(fs::File::create(dir.join("cases.csv"))?);
    writeln!(log,"seed,availability,confirmation,panel,load,cancel_pct,policy,case,arrival,cancel_at,status,slot,wait,credits,seats")?;
    for seed in 0..50_u64 {
        for availability in [2, 5, 10] {
            for confirmation in [60, 90] {
                let pools: Vec<Vec<u32>> = (0..SHIFTS + 2)
                    .map(|t| {
                        let mut pool: Vec<_> = (0..POPULATION)
                            .filter(|&p| {
                                let key = seed * 100_000 + u64::from(t) * 1000 + u64::from(p);
                                mix(key * 3) % 100 < availability
                                    && mix(key * 3 + 1) % 100 < confirmation
                            })
                            .collect();
                        pool.sort_by_key(|&p| {
                            (
                                mix(seed * 100_000
                                    + u64::from(t) * 1000
                                    + u64::from(p)
                                    + 1_000_000_000),
                                p,
                            )
                        });
                        pool
                    })
                    .collect();
                for panel in [9, 12] {
                    for load in [1, 4, 12] {
                        for cancel_pct in [0, 10] {
                            let cases: Vec<_> = (0..SHIFTS * load)
                                .map(|id| {
                                    let arrival = id / load;
                                    let cancel = (mix(2_000_000_000 + seed * 1000 + u64::from(id))
                                        % 100
                                        < cancel_pct)
                                        .then_some(arrival + 1);
                                    Case {
                                        id,
                                        arrival,
                                        cancel,
                                    }
                                })
                                .collect();
                            for (policy, max_wait) in [("immediate", 0), ("fifo", 2)] {
                                let r = schedule(&cases, &pools, panel, max_wait);
                                for c in &cases {
                                    let (status, slot, credits, seats) = match &r[&c.id] {
                                        Outcome::Reserved { slot, seats } => (
                                            "reserved",
                                            *slot,
                                            CREDIT * seats.len() as u64,
                                            seats
                                                .iter()
                                                .map(u32::to_string)
                                                .collect::<Vec<_>>()
                                                .join("|"),
                                        ),
                                        Outcome::Cancelled { slot } => {
                                            ("cancelled", *slot, 0, String::new())
                                        }
                                        Outcome::Expired { slot } => {
                                            ("expired", *slot, 0, String::new())
                                        }
                                    };
                                    writeln!(log,"{seed},{availability},{confirmation},{panel},{load},{cancel_pct},{policy},{},{},{},{status},{slot},{},{credits},{seats}", c.id,c.arrival,c.cancel.map(|v|v.to_string()).unwrap_or_default(),slot-c.arrival)?;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    log.flush()
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("simulate") if a.len() == 3 => simulate(Path::new(&a[2]))?,
        Some("reserve") if a.len() >= 6 => {
            let r = Reservation {
                case: a[3].parse()?,
                slot: a[4].parse()?,
                seats: a[5..].iter().map(|s| s.parse()).collect::<Result<_, _>>()?,
            };
            println!("{:?}", reserve(Path::new(&a[2]), r)?);
        }
        Some("inspect-interrupted") if a.len() >= 6 => {
            let r = Reservation {
                case: a[3].parse()?,
                slot: a[4].parse()?,
                seats: a[5..].iter().map(|s| s.parse()).collect::<Result<_, _>>()?,
            };
            let observed = satsisquorum_fair_queue::recovery::inspect_interrupted(Path::new(&a[2]), r)?;
            println!("RESEARCH_ONLY {:?}; no retry, unlock or payment authority", observed);
        }
        _ => {
            return Err("usage: simulate OUTPUT | reserve LOCAL_TEST_DIR CASE SLOT SEAT... | inspect-interrupted QUIESCENT_TEST_DIR CASE SLOT SEAT...".into())
        }
    }
    Ok(())
}
