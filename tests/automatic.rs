use rs_ar_sum::{
    Budget, ContextError, ContextReason, Lang, Summarizer, detect_arabic_script, sentences, terms,
};

#[test]
fn automatic_links_preserve_offsets_and_stop_at_unrelated_text() {
    let examples = [
        (
            "Visitors may enter.",
            "Except on Fridays.",
            "visitors",
            ContextReason::Exception,
        ),
        (
            "The permit remains valid.",
            "It applies if signed.",
            "permit",
            ContextReason::Condition,
        ),
        (
            "The estimate was five.",
            "Correction: the estimate was six.",
            "five",
            ContextReason::Correction,
        ),
        (
            "A witness stated:",
            "“The ferry was delayed.”",
            "ferry",
            ContextReason::Attribution,
        ),
        (
            "Residents means registered tenants.",
            "Residents need a permit.",
            "permit",
            ContextReason::Definition,
        ),
        (
            "Rainfall may increase.",
            "The forecast is uncertain.",
            "rainfall",
            ContextReason::Uncertainty,
        ),
        (
            "A committee approved the bridge.",
            "It opens tomorrow.",
            "bridge",
            ContextReason::Reference,
        ),
        (
            "يسمح بالدخول.",
            "باستثناء يوم السبت.",
            "بالدخول",
            ContextReason::Exception,
        ),
        (
            "صدر الترخيص أمس.",
            "ألغت المحكمة القرار.",
            "الترخيص",
            ContextReason::Correction,
        ),
        (
            "Le musée ouvre demain.",
            "Sauf le lundi.",
            "musée",
            ContextReason::Exception,
        ),
        (
            "ورود آزاد است.",
            "مگر در تعطیلات.",
            "ورود",
            ContextReason::Exception,
        ),
        (
            "دروازہ کھلا ہے۔",
            "اگر اجازت ہو۔",
            "دروازہ",
            ContextReason::Condition,
        ),
        (
            "کتاب دستیاب ہے۔",
            "یہ صرف طلبہ کے لیے ہے۔",
            "کتاب",
            ContextReason::Reference,
        ),
    ];
    for (a, b, q, reason) in examples {
        let wanted = format!("{a}\r\n{b}");
        let text = format!("Unrelated astronomy. {wanted} Distant mountains.");
        let e = Summarizer::default()
            .evidence(&text, Some(q), Budget::Sentences(1))
            .unwrap();
        let n = wanted.chars().count();
        let w = e
            .automatic_context(n)
            .unwrap()
            .unwrap_or_else(|| panic!("missing {q}"));
        assert_eq!(w.text, wanted);
        assert_eq!(w.span.text(&text), wanted);
        assert_eq!(w.links.len(), 1);
        assert_eq!(w.links[0].reason, reason);
        assert_eq!(w.links[0].left.text(&text), a);
        assert_eq!(w.links[0].right.text(&text), b);
        assert_eq!(
            e.automatic_context(n - 1),
            Err(ContextError::InsufficientBudget { required_chars: n })
        );
    }
}

#[test]
fn expands_both_directions_but_stops_at_paragraphs() {
    let text = "Earlier topic.\n\nA source stated. The bridge is reportedly closed. However access may resume. Correction: only buses may cross.\r\n\r\nExcept in another district.";
    let e = Summarizer::default()
        .evidence(text, Some("bridge"), Budget::Sentences(1))
        .unwrap();
    let w = e.automatic_context(1000).unwrap().unwrap();
    assert_eq!(
        w.text,
        "A source stated. The bridge is reportedly closed. However access may resume. Correction: only buses may cross."
    );
    assert_eq!(w.links.len(), 3);
    assert_eq!(e.source(), text);
    assert!(
        Summarizer::default()
            .evidence(text, Some("galaxies"), Budget::Sentences(1))
            .unwrap()
            .automatic_context(0)
            .unwrap()
            .is_none()
    );
}

#[test]
fn retains_intervening_bytes_between_separate_hits() {
    let text = "Bridge inspection started. Trees grew nearby. Bridge repairs finished.";
    let e = Summarizer::default()
        .evidence(text, Some("bridge"), Budget::Sentences(2))
        .unwrap();
    assert_eq!(e.automatic_context(100).unwrap().unwrap().text, text);
}

#[test]
fn soft_wraps_preserve_the_exact_source_and_respect_structure() {
    for text in [
        "The council adopted the following rules for all\r\n    registered residents in the district.",
        "أعلنت اللجنة في اجتماعها الأخير عن مجموعة من القرارات\nالتي ستدخل حيز التنفيذ في الشهر المقبل.",
    ] {
        let spans = sentences(text);
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].text(text), text);
    }
    for suffix in [
        "\n\nnext paragraph",
        "\n(1) first item",
        "\n- bullet",
        "\nSECTION 2.",
    ] {
        let text = format!("The committee discussed the revised application process{suffix}");
        assert_eq!(sentences(&text).len(), 2, "{text}");
    }
}

#[test]
fn generic_prose_adjustments_do_not_penalize_focused_headings() {
    let text = "REGIONAL TRANSIT PROGRAM. This Act may be cited as the Transit Act. The transit authority will extend the regional service to rural districts.";
    let s = Summarizer::default();
    let generic = s.explain(text, None).unwrap();
    assert_eq!(generic.len(), 3);
    assert!(generic[0].structure < generic[2].structure);
    assert!(generic[1].structure < generic[2].structure);
    assert_eq!(s.summarize(text, None, Budget::Sentences(1))[0].index, 2);
    let focused = s.explain(text, Some("program")).unwrap();
    assert!(focused.iter().all(|row| row.structure == 1.0));
    assert_eq!(
        s.summarize(text, Some("program"), Budget::Sentences(1))[0].index,
        0
    );
}

#[test]
fn preserve_new_language_negative_queries_in_both_orders() {
    for (lang, yes, no, q) in [
        (
            Lang::French,
            "Les visiteurs viennent.",
            "Les visiteurs ne viennent pas.",
            "visiteurs ne viennent pas",
        ),
        (
            Lang::French,
            "Le musée ferme.",
            "Le musée ne ferme jamais.",
            "musée jamais",
        ),
        (
            Lang::Persian,
            "ورود مجاز است.",
            "ورود مجاز نیست.",
            "ورود مجاز نیست",
        ),
        (
            Lang::Persian,
            "دانشجویان می‌روند.",
            "دانشجویان نمی‌روند.",
            "دانشجویان نمیروند",
        ),
        (
            Lang::Urdu,
            "داخلہ جائز ہے۔",
            "داخلہ جائز نہیں ہے۔",
            "داخلہ جائز نہیں",
        ),
    ] {
        let s = Summarizer {
            lang: Some(lang),
            ..Default::default()
        };
        assert!(
            s.summarize(yes, Some(q), Budget::Sentences(1)).is_empty(),
            "{q}"
        );
        for text in [format!("{yes} {no}"), format!("{no} {yes}")] {
            let got = s.summarize(&text, Some(q), Budget::Sentences(1));
            assert_eq!(got.first().map(|r| r.text(&text)), Some(no), "{q}");
        }
    }
    assert_eq!(detect_arabic_script("نہیں"), Lang::Urdu);
    assert_ne!(terms("ورود مجاز است"), terms("ورود مجاز نیست"));
}
