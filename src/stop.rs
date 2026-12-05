//! The source TSV and pack builder stay outside the runtime dependency graph.
use crate::{lang::Lang, stop_pack::Words};
use std::sync::OnceLock;

const PACK: &[u8] = include_bytes!("../data/stopwords/stopwords.bin");

pub(crate) fn stopwords(lang: Lang) -> &'static Words {
    static SETS: [OnceLock<Words>; 5] = [const { OnceLock::new() }; 5];
    let index = match lang {
        Lang::Arabic => 0,
        Lang::English => 1,
        Lang::French => 2,
        Lang::Persian => 3,
        Lang::Urdu => 4,
    };
    SETS[index]
        .get_or_init(|| Words::open(PACK, lang.code()).expect("invalid embedded stopword pack"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_blocks_are_distinct_and_reused() {
        for (lang, word) in [
            (Lang::Arabic, "على"),
            (Lang::English, "the"),
            (Lang::French, "les"),
            (Lang::Persian, "از"),
            (Lang::Urdu, "ہے"),
        ] {
            let words = stopwords(lang);
            assert!(words.contains(word), "{lang:?}: {word}");
            assert!(std::ptr::eq(words, stopwords(lang)));
            assert!(!words.contains("") && !words.contains(&"a".repeat(256)));
        }
        assert!(!stopwords(Lang::Arabic).contains("علي"));
    }
}
