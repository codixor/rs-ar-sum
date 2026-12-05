#![no_main]
#![forbid(unsafe_code)]
use libfuzzer_sys::fuzz_target;
use rs_ar_sum::{Budget, Method, Summarizer};
use std::collections::HashSet;
fuzz_target!(|input: &[u8]| {
    let Some((&flags, rest)) = input.split_first() else {
        return;
    };
    let text = String::from_utf8_lossy(rest);
    let (query, text) = text
        .split_once('|')
        .map_or((None, text.as_ref()), |(q, t)| (Some(q), t));
    let method = if flags & 1 == 0 {
        Method::Centroid
    } else {
        Method::TextRank {
            damping: 0.85,
            iterations: 3,
        }
    };
    let s = Summarizer {
        method,
        ..Default::default()
    };
    let budget = Budget::Chars(flags as usize);
    let evidence = s.evidence(text, query, budget).unwrap();
    if let Some(window) = evidence.automatic_context(usize::MAX).unwrap() {
        assert_eq!(window.span.get(text), Some(window.text));
        assert!(
            evidence
                .selected()
                .iter()
                .all(|r| window.span.start <= r.span.start && r.span.end <= window.span.end)
        );
        assert!(
            evidence
                .automatic_context(window.text.chars().count() - 1)
                .is_err()
        );
    } else {
        assert!(evidence.selected().is_empty());
    }
    assert_eq!(
        evidence.context(&[], usize::MAX).unwrap().as_bytes(),
        text.as_bytes()
    );
    let result = s.try_summarize(text, query, budget).unwrap();
    assert_eq!(result, evidence.selected());
    let mut count = 0;
    let mut seen = HashSet::new();
    for r in &result {
        let sentence = r.get(text).unwrap();
        assert!(r.score.is_finite() && seen.insert(sentence));
        count += sentence.chars().count();
    }
    assert!(count <= flags as usize);
    assert!(result.windows(2).all(|w| w[0].index < w[1].index));
    assert_eq!(result, s.summarize(text, query, budget));
});
