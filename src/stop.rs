//! Match normalized stopwords before lossy folding. In Arabic, على must not remove the name علي.

use crate::lang::Lang;
use crate::normalize::normalize;
use std::collections::HashSet;
use std::sync::OnceLock;

const AR: &str = include_str!("../data/stopwords/ar.txt");
const EN: &str = include_str!("../data/stopwords/en.txt");
const FR: &str = include_str!("../data/stopwords/fr.txt");
const FA: &str = include_str!("../data/stopwords/fa.txt");
const UR: &str = include_str!("../data/stopwords/ur.txt");

pub(crate) fn stopwords(lang: Lang) -> &'static HashSet<String> {
    static SETS: [OnceLock<HashSet<String>>; 5] = [const { OnceLock::new() }; 5];
    let (i, raw) = match lang {
        Lang::Arabic => (0, AR),
        Lang::English => (1, EN),
        Lang::French => (2, FR),
        Lang::Persian => (3, FA),
        Lang::Urdu => (4, UR),
    };
    SETS[i].get_or_init(|| {
        let mut set = HashSet::new();
        for line in raw.lines() {
            // a zero-width non-joiner becomes a space in normalize(), so «می‌شود» gives two entries
            for w in normalize(line).split_whitespace() {
                if lang != Lang::Arabic {
                    set.insert(crate::fold(w));
                }
                set.insert(w.to_string());
            }
        }
        set
    })
}
