use rs_ar_sum::{Budget, ContextError, Method, Summarizer, sentences};

#[test]
fn labeled_focus_and_required_context_are_separate_checks() {
    for (line, row) in include_str!("coverage.tsv").lines().enumerate() {
        if row.starts_with('#') {
            continue;
        }
        let col: Vec<_> = row.split('\t').collect();
        assert_eq!(col.len(), 6);
        let (query, text) = (col[2], col[5]);
        let spans = sentences(text);
        let expected = if col[3] == "-" {
            None
        } else {
            Some(col[3].parse::<usize>().unwrap())
        };
        let required: Vec<_> = col[4]
            .split(',')
            .filter(|i| *i != "-")
            .map(|i| spans[i.parse::<usize>().unwrap()])
            .collect();
        for method in [
            Method::Centroid,
            Method::TextRank {
                damping: 0.85,
                iterations: 30,
            },
        ] {
            let s = Summarizer {
                method,
                ..Default::default()
            };
            let e = s.evidence(text, Some(query), Budget::Sentences(1)).unwrap();
            assert_eq!(
                e.selected().first().map(|r| r.index),
                expected,
                "line {} {method:?}",
                line + 1
            );
            assert_eq!(e.source().as_bytes(), text.as_bytes());
            let automatic = e.automatic_context(usize::MAX).unwrap();
            if expected.is_none() {
                assert!(automatic.is_none());
                continue;
            }
            let window = automatic.unwrap();
            let included: Vec<_> = spans
                .iter()
                .copied()
                .filter(|s| window.span.start <= s.start && s.end <= window.span.end)
                .collect();
            assert_eq!(
                included,
                required,
                "context on line {} {method:?}",
                line + 1
            );
            for r in &required {
                assert!(
                    window.span.start <= r.start && r.end <= window.span.end,
                    "missing context on line {}",
                    line + 1
                );
            }
            assert_eq!(window.span.text(text), window.text);
            let context = e.context(&required, usize::MAX).unwrap();
            for r in &required {
                assert!(context.contains(r.text(text)));
            }
            let n = context.chars().count();
            assert_eq!(
                e.context(&required, n - 1),
                Err(ContextError::InsufficientBudget { required_chars: n })
            );
        }
    }
}

#[test]
fn full_source_policy_preserves_even_difficult_discourse() {
    // These are retention tests. No inference about the missing context is assumed.
    for (ar, en) in [
        (
            "ليس صحيحا أنه لم يحضر.",
            "It is false that he did not attend.",
        ),
        ("لا يدخل إلا الموظفون.", "Only staff may enter."),
        (
            "لا يجب التسجيل. لكنه مستحسن.",
            "Registration is not mandatory. It is recommended.",
        ),
        (
            "لا يجوز الدخول. يستثنى من ذلك يوم الجمعة.",
            "Entry is prohibited. Fridays are exempt.",
        ),
        (
            "إذا اكتمل الطلب قُبل. وإلا رُفض.",
            "If complete, the request is accepted. Otherwise it is denied.",
        ),
        (
            "قد يفتح الفرع. لم يؤكد المدير ذلك.",
            "The branch may open. Its manager has not confirmed this.",
        ),
        (
            "نقل خالد قول علي. ثم نفاه علي.",
            "Khalid quoted Ali. Ali later denied it.",
        ),
        (
            "ارتفع العدد إلى ١٠٠. الزيادة ٥ فقط.",
            "The count rose to 100. The increase was only 5.",
        ),
        (
            "الجرس عند ٠٨:٣٠ بتوقيت دبي.",
            "The bell rings at 08:30 Dubai time.",
        ),
        (
            "النسبة أقل من ٣٫٥٪ وليست ٣٥٪.",
            "The rate is below 3.5%, not 35%.",
        ),
        ("الحد الأدنى ٥ كغ شامل الحد.", "At least 5 kg, inclusive."),
        (
            "نُشر في يناير. يسري من مارس.",
            "Published in January. Effective from March.",
        ),
        (
            "أُلغي البند السابق بموجب المادة ٤.",
            "Article 4 repealed the previous clause.",
        ),
        (
            "البند الأول:\nأ) مسموح.\nب) بشرط موافقة ولي الأمر.",
            "Section 1:\n(a) Allowed.\n(b) Subject to guardian consent.",
        ),
        (
            "المبلغ | العملة\n١٠ | درهم\n* قبل الضريبة",
            "Amount | Currency\n10 | AED\n* Before tax",
        ),
        (
            "مريم أعطت سلمى كتابها. ثم غادرت.",
            "Mary gave Salma her book. Then she left.",
        ),
        (
            "تزامن الحدثان. لا دليل على السببية.",
            "The events coincided. Causation is unproven.",
        ),
        ("لم يصل كل الطلاب.", "Not all students arrived."),
        ("مش لازم تروح. ما رحتش.", "You needn't go. I didn't go."),
        (
            "قال المحقق: «النص مختلف فيه». [حاشية ٢]",
            "The editor wrote “the text is disputed.” [note 2]",
        ),
        (
            "نص تجريبي۝١٢\nشرح منفصل، مرجع ٣:٤.",
            "Sample passage. Separate commentary, reference 3:4.",
        ),
        (
            "تحديث API v2.0 غير متاح في EU.",
            "API v2.0 is unavailable in the EU.",
        ),
    ] {
        for text in [ar, en] {
            let e = Summarizer::default()
                .evidence(text, None, Budget::Sentences(1))
                .unwrap();
            assert_eq!(
                e.context(&[], text.chars().count()).unwrap().as_bytes(),
                text.as_bytes()
            );
            assert!(e.context(&[], text.chars().count() - 1).is_err());
        }
    }
}

#[test]
fn do_not_match_a_different_explicit_number_or_negated_obligation() {
    for (text, q) in [
        ("The rate was 3.6 percent.", "rate 3.5"),
        ("الدفعة ١٣ مؤجلة.", "الدفعة ١٢"),
        ("The balance was -5.", "balance 5"),
        ("Visitors must not enter.", "must enter"),
        ("يجب أن لا يدخل الزوار.", "يجب أن يدخل الزوار"),
    ] {
        assert!(
            Summarizer::default()
                .summarize(text, Some(q), Budget::Sentences(1))
                .is_empty(),
            "{text}"
        );
    }
}
