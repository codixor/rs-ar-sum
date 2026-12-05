use rs_ar_sum::{Budget, ContextError, Method, RankError, Span, Summarizer, sentences, terms};
const ONE: Budget = Budget::Sentences(1);

#[test]
fn streaming_offsets_preserve_closers_verse_numbers_and_the_final_tail() {
    let text = "  !!!\n\u{2003}Mme. É. lit 3.14…»]\r\n آية۝1٢۳”  اردو۔  آخر؟!  End  ";
    let expected = ["Mme. É. lit 3.14…»]", "آية۝1٢۳”", "اردو۔", "آخر؟!", "End"];
    let mut stream = rs_ar_sum::sentence_spans(text);
    let mut ranges = Vec::new();
    for sentence in expected {
        let span = stream.next().unwrap();
        assert_eq!(span.start, text.find(sentence).unwrap());
        assert_eq!(span.get(text), Some(sentence));
        ranges.push(span);
    }
    assert_eq!(stream.next(), None);
    assert_eq!(stream.next(), None);
    assert_eq!(sentences(text), ranges);
    assert_eq!(rs_ar_sum::sentence_spans("!?\n  ").next(), None);
}

#[test]
fn sentence_cutoff_precedes_analysis_of_the_tail() {
    let s = Summarizer::default();
    let mut text = "a!".repeat(50_000);
    assert_eq!(s.try_score(&text, None).unwrap().0.len(), 50_000);
    text.push_str("b!");
    text.push_str(&"z".repeat(4097));
    assert_eq!(
        s.try_score(&text, None),
        Err(RankError::LimitExceeded("sentences"))
    );
}

#[test]
fn word_limits_count_normalized_utf8_and_joiners() {
    let s = Summarizer::default();
    let word = "بَ".repeat(2048);
    assert!(s.try_score(&format!("{word}\u{200c}{word}"), None).is_ok());
    assert_eq!(
        s.try_score(&format!("{word}\u{200d}x"), None),
        Err(RankError::LimitExceeded("word bytes"))
    );
    // Lowercase İ expands to i and a combining mark, which separates words.
    assert!(s.try_score(&"İ".repeat(2100), None).is_ok());
    assert_eq!(
        s.try_score(&"x ".repeat(300_001), None),
        Err(RankError::LimitExceeded("input words"))
    );
}

#[test]
fn debug_omits_private_text_even_inside_wrappers() {
    let source = "ConfidentialToken visitors bring السرالخاص today.";
    let evidence = Summarizer::default().evidence(source, None, ONE).unwrap();
    let window = evidence.automatic_context(256).unwrap().unwrap();
    assert_eq!(evidence.source(), source);
    assert_eq!(window.text, source);
    let objects = (Some(&evidence), Ok::<_, ContextError>(&window));
    for output in [format!("{objects:?}"), format!("{objects:#?}")] {
        assert!(output.contains("source_bytes") && output.contains("link_count"));
        assert!(!output.contains("ConfidentialToken"));
        assert!(!output.contains("السرالخاص"));
    }
}

#[test]
fn adjacent_quoted_endings_keep_exact_offsets_and_hit_the_sentence_limit() {
    let unit = "ن.”";
    let text = unit.repeat(4096);
    let spans = sentences(&text);
    assert_eq!(spans.len(), 4096);
    for (i, span) in spans.iter().enumerate() {
        assert_eq!(span.start, i * unit.len());
        assert_eq!(span.text(&text), unit);
    }
    let over_limit = unit.repeat(50_001);
    assert_eq!(
        Summarizer::default().try_summarize(&over_limit, None, ONE),
        Err(RankError::LimitExceeded("sentences"))
    );
}

#[test]
fn bounded_abbreviation_scan_preserves_initials_and_rejects_suffix_matches() {
    for text in [
        "(Prof. Martin)",
        "É. Martin arrived.",
        "رقم\u{2003}Mme. Dupont",
    ] {
        assert_eq!(sentences(text).len(), 1, "{text}");
    }
    assert_eq!(sentences("UnrelatedProf. Next.").len(), 2);
}

#[test]
fn original_and_reviewed_context_are_lossless_or_refused() {
    for text in [
        "  بيان أول.\r\nيدخل الزوار صباحا.\nباستثناء يوم الجمعة.  ",
        "\u{feff}Notice.\nVisitors enter mornings.\r\nExcept on Fridays.\t",
        "«يُسمح بالدخول» ۝١٢\nلكن القرار أُلغي.",
        "Costs fell 5%.\nCorrection: costs rose 5%.",
        "",
        "\u{200f}\t\n",
    ] {
        let e = Summarizer::default().evidence(text, None, ONE).unwrap();
        assert_eq!(e.source().as_bytes(), text.as_bytes());
        assert_eq!(
            e.context(&[], usize::MAX).unwrap().as_bytes(),
            text.as_bytes()
        );
        let n = text.chars().count();
        if n > 0 {
            assert_eq!(
                e.context(&[], n - 1),
                Err(ContextError::InsufficientBudget { required_chars: n })
            );
        }
    }
    let text = "Background. Visitors enter mornings.\nConditions apply. Except on Fridays. Footer.";
    let e = Summarizer::default()
        .evidence(text, Some("visitors"), ONE)
        .unwrap();
    let ranges = sentences(text);
    assert_eq!(
        e.context(&ranges[3..4], 100).unwrap(),
        "Visitors enter mornings.\nConditions apply. Except on Fridays."
    );
    assert!(matches!(
        e.context(&ranges[3..4], 20),
        Err(ContextError::InsufficientBudget { .. })
    ));
    assert_eq!(
        e.context(
            &[Span {
                start: 1,
                end: usize::MAX
            }],
            100
        ),
        Err(ContextError::InvalidSpan)
    );
}

#[test]
fn invalid_and_misaligned_ranges_are_checked() {
    for span in [
        Span { start: 2, end: 1 },
        Span { start: 1, end: 2 },
        Span { start: 0, end: 99 },
    ] {
        assert_eq!(span.get("نص"), None);
    }
    let s = Summarizer::default().summarize("نص.", None, ONE);
    assert!(s[0].get("").is_none());
}

#[test]
fn every_unicode_separator_and_verse_digit_preserves_source() {
    for space in [
        ' ', '\t', '\r', '\n', '\u{85}', '\u{a0}', '\u{1680}', '\u{2000}', '\u{2028}', '\u{2029}',
        '\u{202f}', '\u{205f}', '\u{3000}',
    ] {
        for digits in ["", "12", "١٢", "۱۲"] {
            let text = format!("نص{space}عربي. «كلام۝{digits}» ثم انتهى۝{digits}");
            let spans = sentences(&text);
            assert!(spans.windows(2).all(|w| w[0].end <= w[1].start));
            assert!(spans.iter().all(|s| s.get(&text).is_some()));
            assert_eq!(
                spans.last().unwrap().text(&text),
                format!("ثم انتهى۝{digits}")
            );
            assert_eq!(
                spans[spans.len() - 2].text(&text),
                format!("«كلام۝{digits}»")
            );
            assert_eq!(Summarizer::default().score(&text, None).0, spans);
        }
    }
}

#[test]
fn honors_hard_budgets_even_on_first_choice() {
    let s = Summarizer::default();
    for budget in [
        Budget::Chars(0),
        Budget::Chars(1),
        Budget::Ratio(0.0),
        Budget::Sentences(0),
    ] {
        assert!(s.try_summarize("نص.", None, budget).unwrap().is_empty());
    }
    assert_eq!(s.summarize("نص.", None, Budget::Chars(3)).len(), 1);
    let text = "تشرق الشمس صباحا فوق الجبال. نص.";
    assert_eq!(
        s.summarize(text, None, Budget::Chars(3))[0].text(text),
        "نص."
    );
}

#[test]
fn query_only_has_no_lead_and_reports_missing_evidence() {
    let s = Summarizer {
        query_weight: 1.0,
        ..Default::default()
    };
    let text = "Visitors enter mornings. Visitors do not enter mornings.";
    let scores = s.explain(text, Some("not enter")).unwrap();
    assert!(!scores[0].matches_focus);
    assert!(scores[1].matches_focus);
    assert_eq!(scores[1].lead, 0.0);
    assert_eq!(Some(scores[1].relevance), scores[1].query_similarity);
    for q in ["", "the", "not", "not flying", "unrelatedlexeme"] {
        assert!(s.summarize(text, Some(q), ONE).is_empty());
    }
    let no_focus = Summarizer {
        query_weight: 0.0,
        ..s
    };
    assert_eq!(
        no_focus.score(text, Some("missing")),
        no_focus.score(text, None)
    );
}

#[test]
fn cues_bind_to_the_following_word_in_either_sentence_order() {
    for (yes, no, q) in [
        ("يدخل الزوار.", "لم يدخل الزوار.", "لم يدخل"),
        ("يدخل الزوار.", "لن يدخل الزوار.", "لن يدخل"),
        ("يحضر سامي.", "يحضر الزوار إلا سامي.", "إلا سامي"),
        ("Visitors enter.", "Visitors must enter.", "must enter"),
        ("Visitors enter.", "Visitors never enter.", "never enter"),
        ("Visitors enter.", "Visitors don't enter.", "not enter"),
        (
            "Visitors enter.",
            "Visitors enter unless closed.",
            "unless closed",
        ),
        (
            "Do not leave. Visitors enter.",
            "Do not enter.",
            "not enter",
        ),
    ] {
        for text in [format!("{yes} {no}"), format!("{no} {yes}")] {
            let r = Summarizer::default()
                .try_summarize(&text, Some(q), ONE)
                .unwrap();
            assert_eq!(r.len(), 1, "{text}");
            assert_eq!(r[0].text(&text), no);
        }
    }
    assert!(terms("على").is_empty());
}

#[test]
fn finite_settings_and_graph_limits_are_checked() {
    assert_eq!(
        Summarizer::default().try_score(&"x".repeat(4097), None),
        Err(RankError::LimitExceeded("word bytes"))
    );
    for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.1, 1.1] {
        let s = Summarizer::default();
        assert!(s.try_summarize("a", None, Budget::Ratio(x)).is_err());
        for bad in [
            Summarizer {
                query_weight: x,
                ..s.clone()
            },
            Summarizer {
                mmr_lambda: x,
                ..s.clone()
            },
            Summarizer {
                method: Method::TextRank {
                    damping: x,
                    iterations: 1,
                },
                ..s.clone()
            },
        ] {
            assert!(bad.try_score("x", None).is_err());
            assert!(bad.score("x", None).1.is_empty());
        }
    }
    assert!(
        Summarizer {
            lead_bonus: f32::NAN,
            ..Default::default()
        }
        .validate()
        .is_err()
    );
    for iterations in [0, 101, usize::MAX] {
        assert!(
            Summarizer {
                method: Method::TextRank {
                    damping: 0.85,
                    iterations
                },
                ..Default::default()
            }
            .validate()
            .is_err()
        );
    }
    let s = Summarizer {
        method: Method::TextRank {
            damping: 0.85,
            iterations: 2,
        },
        ..Default::default()
    };
    assert_eq!(
        s.try_score("x", Some(&"z".repeat(8193))),
        Err(RankError::LimitExceeded("query bytes"))
    );
    let scores = s.try_score(&"x\n".repeat(1024), None).unwrap().1;
    assert_eq!(scores.len(), 1024);
    assert!(scores.iter().all(|x| x.is_finite()));
    assert_eq!(
        s.try_score(&"x\n".repeat(50001), None),
        Err(RankError::LimitExceeded("sentences"))
    );
}

#[test]
fn deterministic_with_ties_and_repeated_text() {
    let s = Summarizer {
        min_terms: 0,
        lead_bonus: 0.0,
        ..Default::default()
    };
    let text = "مطر. بحر. مطر. نهر.";
    let expected = s.summarize(text, None, Budget::Sentences(2));
    assert_eq!(expected.iter().map(|r| r.index).collect::<Vec<_>>(), [0, 1]);
    for _ in 0..10 {
        assert_eq!(s.summarize(text, None, Budget::Sentences(2)), expected);
    }
}
