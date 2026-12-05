//! Single-thread wall-clock comparison on the same dictionary and probe order.
use super::{LANGS, Rows, Words, legacy};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};

fn median_ns(mut work: impl FnMut(), operations: usize) -> f64 {
    work();
    let mut samples = [0.0_f64; 7];
    for sample in &mut samples {
        let start = Instant::now();
        let mut n = 0;
        loop {
            work();
            n += operations;
            let elapsed = start.elapsed();
            if elapsed >= Duration::from_millis(50) {
                *sample = elapsed.as_nanos() as f64 / n as f64;
                break;
            }
        }
    }
    samples.sort_unstable_by(f64::total_cmp);
    samples[3]
}

pub fn run(rows: &Rows<'_>, pack: &[u8]) {
    println!("Median wall time of seven batches of at least 50 ms");
    for (code, source) in LANGS.into_iter().zip(rows) {
        let old = legacy(code, source);
        let new = Words::open(pack, code).unwrap();
        let mut keys: Vec<_> = old.iter().cloned().collect();
        keys.sort();
        let probes: Vec<_> = keys
            .into_iter()
            .flat_map(|word| {
                let miss = format!("~{word}");
                assert!(!old.contains(&miss) && !new.contains(&miss));
                [word, miss]
            })
            .collect();
        let old_open = median_ns(
            || {
                black_box(legacy(code, source));
            },
            1,
        );
        let new_open = median_ns(
            || {
                black_box(Words::open(pack, code).unwrap());
            },
            1,
        );
        let old_hit = median_ns(
            || {
                for w in &probes {
                    black_box(old.contains(black_box(w.as_str())));
                }
            },
            probes.len(),
        );
        let new_hit = median_ns(
            || {
                for w in &probes {
                    black_box(new.contains(black_box(w.as_str())));
                }
            },
            probes.len(),
        );
        println!(
            "{code} initialize/drop us {:.2} -> {:.2}, mixed lookup ns {:.2} -> {:.2}",
            old_open / 1000.,
            new_open / 1000.,
            old_hit,
            new_hit
        );
    }
}
