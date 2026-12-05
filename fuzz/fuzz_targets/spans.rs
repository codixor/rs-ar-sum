#![no_main]
#![forbid(unsafe_code)]
use libfuzzer_sys::fuzz_target;
use rs_ar_sum::{Span, sentence_spans};
fuzz_target!(|input: &[u8]| {
    let text = String::from_utf8_lossy(input);
    let mut end = 0;
    for span in sentence_spans(&text) {
        assert!(span.start >= end && span.end > span.start);
        assert_eq!(span.get(&text), Some(span.text(&text).trim()));
        end = span.end;
    }
    if let [a, b, ..] = input {
        let span = Span {
            start: *a as usize,
            end: *b as usize,
        };
        assert_eq!(span.get(&text), text.get(span.start..span.end));
    }
});
