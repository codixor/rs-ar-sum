use rs_ar_sum::{Budget, Lang, Summarizer, detect, terms};

#[test]
fn detects_each_language() {
    assert_eq!(
        detect("Les prières sont obligatoires pour chaque musulman."),
        Lang::French
    );
    assert_eq!(detect("Prayer is a pillar of Islam."), Lang::English);
    assert_eq!(detect("کتاب‌ها را در کتابخانه می‌خوانیم"), Lang::Persian);
    assert_eq!(detect("مسلمانوں کے لیے نماز فرض ہے"), Lang::Urdu);
    assert_eq!(detect("الصلاة ركن من أركان الإسلام"), Lang::Arabic);
}

#[test]
fn french_stems_plural_and_singular_alike() {
    assert_eq!(terms("prières"), terms("prière"));
    assert!(
        terms("Le jeûne du ramadan")
            .iter()
            .all(|t| t != "le" && t != "du")
    );
}

#[test]
fn persian_light_stemmer_and_zwnj() {
    // «کتاب‌ها» (with ZWNJ) and «کتابها» both reduce to «كتاب»
    assert_eq!(terms("کتاب‌ها"), ["كتاب"]);
    assert_eq!(terms("نمازهای واجب"), ["نماز", "واجب"]);
    // ان is only stripped from long words, so «انسان» stays whole
    assert_eq!(terms("انسان واجب"), ["انسان", "واجب"]);
}

#[test]
fn urdu_light_stemmer() {
    assert_eq!(
        terms("مسلمانوں کے لیے نماز فرض ہے"),
        ["مسلمان", "نماز", "فرض"]
    );
    assert_eq!(terms("کتابیں پڑھنا"), ["كتاب", "پڑھنا"]);
}

#[test]
fn query_focus_in_french_persian_urdu() {
    let s = Summarizer::default();
    let fr = "La prière est un pilier de l'islam. Le jeûne a lieu pendant le mois de ramadan. \
              L'aumône est donnée aux pauvres et aux nécessiteux.";
    let p = s.summarize(fr, Some("Quand a lieu le jeûne ?"), Budget::Sentences(1));
    assert!(p[0].text(fr).contains("jeûne"), "{}", p[0].text(fr));

    let fa = "نماز ستون دین است و هر مسلمان باید آن را بخواند. روزه در ماه رمضان واجب می‌شود. \
              زکات به فقیران و مسکینان داده می‌شود.";
    let p = s.summarize(fa, Some("روزه کی واجب است؟"), Budget::Sentences(1));
    assert!(p[0].text(fa).contains("روزه"), "{}", p[0].text(fa));

    let ur = "نماز دین کا ستون ہے اور ہر مسلمان پر فرض ہے۔ روزہ رمضان کے مہینے میں رکھا جاتا ہے۔ \
              زکوٰۃ غریبوں اور مسکینوں کو دی جاتی ہے۔";
    let p = s.summarize(ur, Some("روزہ کب رکھا جاتا ہے؟"), Budget::Sentences(1));
    assert!(p[0].text(ur).contains("روزہ"), "{}", p[0].text(ur));
}

#[test]
fn urdu_full_stop_splits() {
    let ur = "نماز فرض ہے۔ روزہ بھی فرض ہے۔";
    assert_eq!(rs_ar_sum::sentences(ur).len(), 2);
}

#[test]
fn forced_language_overrides_detection() {
    let s = Summarizer {
        lang: Some(Lang::Urdu),
        ..Default::default()
    };
    let text = "نماز فرض ہے۔ روزہ رمضان میں ہے۔ زکوٰۃ غریبوں کو دی جاتی ہے۔";
    assert_eq!(s.summarize(text, None, Budget::Sentences(1)).len(), 1);
}

#[test]
fn french_abbreviation_does_not_split() {
    let t = "Mme. Dupont est arrivée. Elle a prié.";
    assert_eq!(rs_ar_sum::sentences(t).len(), 2);
}
