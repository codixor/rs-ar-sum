//! Keep this as the only test in its executable so unrelated tests cannot
//! inflate the Linux process high-water mark. The input is resident first.
#![cfg(target_os = "linux")]

use rs_ar_sum::{RankError, Summarizer, sentences};

fn kib(field: &str) -> usize {
    std::fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix(field))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

#[test]
fn splitting_and_limit_rejection_have_bounded_peak_memory() {
    let mut text = "a".repeat(4 * 1024 * 1024);
    let resident = kib("VmRSS:");
    let spans = sentences(&text);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].end, text.len());
    let single = kib("VmHWM:");

    // Reuse the resident allocation. A collector that checks the limit only
    // after splitting would keep two million spans (32 MiB on 64-bit Linux).
    text.clear();
    for _ in 0..2 * 1024 * 1024 {
        text.push_str("a!");
    }
    assert_eq!(
        Summarizer::default().try_score(&text, None),
        Err(RankError::LimitExceeded("sentences"))
    );
    let peak = kib("VmHWM:");
    println!(
        "split RSS KiB, resident={resident}, single_peak={single}, combined_peak={peak}, growth={}",
        peak.saturating_sub(resident)
    );
    // Leave room for the allocator and test harness. The old per-character
    // table alone required 64 MiB for the single sentence on 64-bit Linux.
    assert!(
        peak.saturating_sub(resident) < 12 * 1024,
        "split memory budget exceeded"
    );
}
