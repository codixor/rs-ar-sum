use rs_ar_sum::{Budget, Summarizer, sentences, terms};

fn pieces(src: &str) -> Vec<&str> {
    sentences(src).iter().map(|s| s.text(src)).collect()
}

#[test]
fn unicode_spaces_do_not_panic() {
    for ws in ['\u{a0}', '\u{2009}', '\u{202f}', '\u{3000}'] {
        let text = format!("نص{ws}عربي.");
        assert_eq!(pieces(&text), vec![text.as_str()]);
    }
}

#[test]
fn arabic_negation_changes_terms() {
    assert_ne!(
        terms("يدخل الزوار المبنى صباحا"),
        terms("لا يدخل الزوار المبنى صباحا")
    );
}

#[test]
fn english_negation_changes_terms() {
    assert_ne!(
        terms("Visitors enter the building"),
        terms("Visitors do not enter the building")
    );
}

#[test]
fn focused_negative_statement_outranks_affirmative() {
    let text = "يدخل الزوار المبنى صباحا. لا يدخل الزوار المبنى صباحا.";
    let picked = Summarizer::default().summarize(
        text,
        Some("لا يدخل الزوار المبنى صباحا"),
        Budget::Sentences(1),
    );
    assert_eq!(picked.first().map(|r| r.index), Some(1));
}

#[test]
fn ayah_numbers_stay_with_preceding_verse() {
    let s = "نص أول۝١٢ نص ثان۝١٣";
    assert_eq!(pieces(s), vec!["نص أول۝١٢", "نص ثان۝١٣"]);
}

#[test]
fn preserve_person_name_ali() {
    assert!(!terms("علي").is_empty());
}

#[test]
fn article_does_not_change_ministry_term() {
    assert_eq!(terms("وزارة"), terms("الوزارة"));
}

#[test]
fn zero_sentences_means_zero() {
    let got = Summarizer::default().summarize("نص عربي.", None, Budget::Sentences(0));
    assert!(got.is_empty());
}

#[test]
fn character_budget_considers_shorter_alternatives() {
    let s = Summarizer {
        min_terms: 0,
        lead_bonus: 10.0,
        mmr_lambda: 1.0,
        ..Default::default()
    };
    let text = "قطار. رحلة طويلة عبر جبال المدينة الجميلة. مطر.";
    let limit = "قطار.".chars().count() + "مطر.".chars().count();
    let got = s.summarize(text, None, Budget::Chars(limit));
    assert_eq!(got.iter().map(|r| r.index).collect::<Vec<_>>(), vec![0, 2]);
}

#[test]
fn identical_sentences_are_not_repeated() {
    let text = "تشرق الشمس صباحا فوق الجبال. تشرق الشمس صباحا فوق الجبال.";
    assert_eq!(
        Summarizer::default()
            .summarize(text, None, Budget::Sentences(2))
            .len(),
        1
    );
}

#[test]
fn exact_short_query_match_is_eligible_in_focused_mode() {
    let text = "الزكاة واجبة. تشرق الشمس صباحا فوق الجبال.";
    let got = Summarizer::default().summarize(text, Some("الزكاة"), Budget::Sentences(1));
    assert_eq!(got.first().map(|r| r.index), Some(0));
}

#[test]
fn query_only_can_abstain_when_no_term_matches() {
    let s = Summarizer {
        query_weight: 1.0,
        lead_bonus: 0.0,
        ..Default::default()
    };
    let got = s.summarize(
        "تشرق الشمس صباحا فوق الجبال.",
        Some("الزكاة"),
        Budget::Sentences(1),
    );
    assert!(got.is_empty());
}
