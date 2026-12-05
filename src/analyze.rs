use crate::{Lang, detect_arabic_script, detect_latin, fold, normalize};
use crate::{lang::is_arabic, light, stop::stopwords};
use rust_stemmers::Stemmer;
use std::collections::BTreeSet;

pub(crate) struct Analyzer {
    ar: (Lang, Option<Stemmer>),
    latin: (Lang, Option<Stemmer>),
}

#[derive(Default)]
pub(crate) struct Analysis {
    pub terms: Vec<String>,
    pub surfaces: Vec<String>,
    pub topics: BTreeSet<String>,
    pub anchors: BTreeSet<(&'static str, String)>,
    numbers: BTreeSet<String>,
    // French post-verbal negation and clause-final Persian/Urdu particles
    // often have no following content word. Require the cue at sentence level.
    markers: BTreeSet<&'static str>,
}

impl Analysis {
    pub fn matches(&self, query: &Self) -> bool {
        // For an explicitly qualified action, reject a different qualification
        // of that action (e.g. "must enter" versus "must not enter").
        !query.topics.is_disjoint(&self.topics)
            && query.markers.is_subset(&self.markers)
            && query.numbers.is_subset(&self.numbers)
            && query.anchors.is_subset(&self.anchors)
            && query.anchors.iter().all(|(_, word)| {
                let negative = ("negative", word.clone());
                self.anchors.contains(&negative) == query.anchors.contains(&negative)
            })
    }
}

// Compare complete decimal literals rather than matching just one digit group.
// No conversions between different units, dates or thousands conventions.
fn numbers(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let signed = matches!(c, '-' | '−' | '+') && chars.peek().is_some_and(char::is_ascii_digit);
        if !c.is_ascii_digit() && !signed {
            continue;
        }
        let mut token = String::from(if c == '−' { '-' } else { c });
        while chars.peek().is_some_and(char::is_ascii_digit) {
            token.push(chars.next().unwrap());
        }
        if matches!(chars.peek(), Some('.' | '٫')) {
            chars.next();
            if chars.peek().is_some_and(char::is_ascii_digit) {
                token.push('.');
                while chars.peek().is_some_and(char::is_ascii_digit) {
                    token.push(chars.next().unwrap());
                }
            }
        }
        out.insert(token);
    }
    out
}

fn qualifier(w: &str) -> bool {
    matches!(
        w,
        "اول"
            | "الاول"
            | "الاولي"
            | "الاولى"
            | "الثاني"
            | "الثانية"
            | "الثالث"
            | "الثالثة"
            | "first"
            | "second"
            | "third"
            | "zero"
            | "one"
            | "two"
            | "three"
            | "four"
            | "five"
            | "six"
            | "seven"
            | "eight"
            | "nine"
            | "ten"
            | "صفر"
            | "واحد"
            | "اثنان"
            | "ثلاثة"
            | "اربعة"
            | "خمسة"
            | "ستة"
            | "سبعة"
            | "ثمانية"
            | "تسعة"
            | "عشرة"
            | "may"
            | "might"
            | "more"
            | "less"
            | "until"
            | "حتى"
            | "دون"
            | "ربما"
            | "قد"
    )
}

fn marker(lang: Lang, w: &str) -> Option<&'static str> {
    match (lang, w) {
        (Lang::French, "pas" | "jamais" | "aucun" | "aucune" | "sans" | "ni")
        | (Lang::Persian, "نه" | "نيست" | "هرگز" | "نمي" | "نبايد" | "بدون" | "نشد" | "ندارد")
        | (Lang::Urdu, "نہ" | "نہيں" | "بغير") => Some("negative"),
        (Lang::French, "sauf" | "excepté") | (Lang::Persian, "مگر") | (Lang::Urdu, "سوائے") => {
            Some("exception")
        }
        (Lang::French, "si") | (Lang::Persian | Lang::Urdu, "اگر") => Some("condition"),
        (Lang::French, "doit" | "doivent") | (Lang::Persian, "بايد") | (Lang::Urdu, "لازم") => {
            Some("obligation")
        }
        _ => None,
    }
}

// These labels are lexical cues. They cannot resolve grammatical scope or entailment.
fn cue(word: &str) -> Option<&'static str> {
    match word {
        "لا" | "ولا" | "لم" | "ولم" | "لن" | "ولن" | "ليس" | "ليست" | "ليسوا" | "غير" | "بدون"
        | "not" | "no" | "never" | "cannot" | "without" => Some("negative"),
        "الا" | "باستثناء" | "عدا" | "except" | "unless" => Some("exception"),
        "يجب" | "يلزم" | "must" | "shall" => Some("obligation"),
        "فقط" | "only" => Some("restriction"),
        "اذا" | "بشرط" | "if" => Some("condition"),
        "قبل" | "before" => Some("before"),
        "بعد" | "after" => Some("after"),
        _ => None,
    }
}

impl Analyzer {
    pub fn new(text: &str, forced: Option<Lang>) -> Self {
        let ar = forced
            .filter(|l| l.arabic_script())
            .unwrap_or_else(|| detect_arabic_script(text));
        let latin = forced
            .filter(|l| !l.arabic_script())
            .unwrap_or_else(|| detect_latin(text));
        let pair = |l: Lang| (l, l.algorithm().map(Stemmer::create));
        Self {
            ar: pair(ar),
            latin: pair(latin),
        }
    }

    pub fn analyze(&self, text: &str) -> Analysis {
        let mut result = Analysis::default();
        let mut pending = BTreeSet::new();
        let normalized = normalize(text)
            .replace("n't", " not")
            .replace("n’t", " not");
        result.numbers = numbers(&normalized);
        for w in normalized
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
        {
            let (lang, stemmer) = if w.chars().any(is_arabic) {
                &self.ar
            } else {
                &self.latin
            };
            let mut w = w;
            if *lang == Lang::Persian {
                if let Some(verb) = w.strip_prefix("نمي").filter(|v| v.chars().count() >= 3) {
                    result.markers.insert("negative");
                    result.terms.push("نمي".into());
                    w = verb;
                }
            }
            if let Some(kind) = marker(*lang, w) {
                result.markers.insert(kind);
                result.terms.push(w.to_owned());
                continue;
            }
            if matches!(lang, Lang::Arabic | Lang::English) {
                if let Some(kind) = cue(w) {
                    pending.insert(kind);
                    result.terms.push(w.to_owned());
                    continue;
                }
            }
            let stop = stopwords(*lang);
            let number = w.bytes().all(|b| b.is_ascii_digit());
            if !number
                && !qualifier(w)
                && (stop.contains(w)
                    || (*lang != Lang::Arabic && stop.contains(&fold(w)))
                    || w.chars().count() == 1)
            {
                continue;
            }
            let stem = match (lang, stemmer) {
                (Lang::Arabic, Some(st)) => st.stem(light::arabic_prefixes(w)).into_owned(),
                (Lang::Persian, _) => light::persian(w).to_owned(),
                (Lang::Urdu, _) => light::urdu(w).to_owned(),
                (_, Some(st)) => st.stem(w).into_owned(),
                _ => w.to_owned(),
            };
            let stem = fold(if stem.is_empty() { w } else { &stem });
            for kind in std::mem::take(&mut pending) {
                result.anchors.insert((kind, stem.clone()));
            }
            result.topics.insert(stem.clone());
            result.terms.push(stem);
            result.surfaces.push(w.to_owned());
        }
        result
    }
}

/// Primary terms, including protected cues. Ranking also uses normalized surface forms
/// and the next content word after each cue. Language detection uses this input alone.
pub fn terms(text: &str) -> Vec<String> {
    Analyzer::new(text, None).analyze(text).terms
}
