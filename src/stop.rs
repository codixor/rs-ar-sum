//! Stopwords: stopwords-iso Arabic and English lists (MIT, see NOTICE), stored normalised and folded.

use crate::normalize::{fold, normalize};
use std::collections::HashSet;
use std::sync::OnceLock;

const AR: &str = include_str!("../data/stopwords/ar.txt");
const EN: &str = include_str!("../data/stopwords/en.txt");

pub(crate) fn stopwords() -> &'static HashSet<String> {
    static SET: OnceLock<HashSet<String>> = OnceLock::new();
    SET.get_or_init(|| {
        let mut set = HashSet::new();
        for w in AR.lines().chain(EN.lines()) {
            let n = normalize(w.trim());
            if !n.is_empty() {
                set.insert(fold(&n));
                set.insert(n);
            }
        }
        set
    })
}
