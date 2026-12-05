use rs_ar_sum::{Budget, Lang, Method, Summarizer, detect, normalize, sentences};

const AR: &str = "الصلاة ركن من أركان الإسلام الخمسة. تجب الصلاة على كل مسلم بالغ عاقل خمس مرات في اليوم. \
والصيام ركن آخر يكون في شهر رمضان من كل عام. يمتنع الصائم عن الطعام والشراب من الفجر إلى المغرب. \
والزكاة حق المال تُعطى للفقراء والمساكين.";

#[test]
fn splits_arabic_and_english_sentences() {
    let src = "قال: نعم؟ ثم ذهب. Dr. Smith paid 3.5 dollars! Done";
    let t: Vec<&str> = sentences(src).iter().map(|x| x.text(src)).collect();
    assert_eq!(
        t,
        [
            "قال: نعم؟",
            "ثم ذهب.",
            "Dr. Smith paid 3.5 dollars!",
            "Done"
        ]
    );
}

#[test]
fn spans_point_into_original_text() {
    for s in sentences(AR) {
        assert!(AR.is_char_boundary(s.start) && AR.is_char_boundary(s.end));
        assert_eq!(s.text(AR), s.text(AR).trim());
    }
}

#[test]
fn normalizes_diacritics_alef_tatweel_digits() {
    assert_eq!(normalize("الصَّلَاةُ"), "الصلاة");
    assert_eq!(normalize("أإآٱ"), "اااا");
    assert_eq!(normalize("كتـــاب ١٢٣"), "كتاب 123");
}

#[test]
fn detects_language() {
    assert_eq!(detect(AR), Lang::Arabic);
    assert_eq!(detect("Prayer is a pillar of Islam."), Lang::English);
}

#[test]
fn summary_is_verbatim_and_in_order() {
    let s = Summarizer::default();
    let picked = s.summarize(AR, None, Budget::Sentences(2));
    assert_eq!(picked.len(), 2);
    assert!(picked[0].index < picked[1].index);
    for p in &picked {
        assert!(AR.contains(p.text(AR)));
    }
}

#[test]
fn query_focus_picks_matching_sentence() {
    let s = Summarizer::default();
    let picked = s.summarize(AR, Some("متى يكون الصيام؟"), Budget::Sentences(1));
    assert!(
        picked[0].text(AR).contains("الصيام"),
        "{}",
        picked[0].text(AR)
    );
    let en = "Prayer is a pillar of Islam. Fasting happens in the month of Ramadan every year. \
              Charity is given to the poor and the needy.";
    let p = s.summarize(en, Some("When is the fasting month?"), Budget::Sentences(1));
    assert!(p[0].text(en).contains("Fasting"));
}

#[test]
fn diacritized_query_matches_plain_text() {
    let s = Summarizer::default();
    let picked = s.summarize(AR, Some("الزَّكَاةُ"), Budget::Sentences(1));
    assert!(picked[0].text(AR).contains("الزكاة"));
}

#[test]
fn textrank_and_budgets() {
    let s = Summarizer {
        method: Method::TextRank {
            damping: 0.85,
            iterations: 30,
        },
        ..Default::default()
    };
    assert_eq!(s.summarize(AR, None, Budget::Ratio(0.4)).len(), 2);
    assert!(!s.summarize(AR, None, Budget::Chars(60)).is_empty());
}

#[test]
fn empty_and_tiny_inputs() {
    let s = Summarizer::default();
    assert!(s.summarize("", None, Budget::Sentences(3)).is_empty());
    assert_eq!(s.summarize("نعم.", None, Budget::Sentences(3)).len(), 1);
}

#[test]
fn conjunction_waw_stripped_but_root_waw_kept() {
    assert_eq!(rs_ar_sum::terms("والصيام"), rs_ar_sum::terms("الصيام"));
    assert_eq!(rs_ar_sum::terms("واجب"), rs_ar_sum::terms("الواجب"));
}
