//! Script-based language handling. Every word is stemmed by the stemmer of its own script, so mixed
//! Arabic/English text works without configuration.

use rust_stemmers::Algorithm;

/// Languages with a stemmer and a stopword list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Lang {
    Arabic,
    English,
}

impl Lang {
    pub(crate) fn algorithm(self) -> Algorithm {
        match self {
            Lang::Arabic => Algorithm::Arabic,
            Lang::English => Algorithm::English,
        }
    }
}

/// True for letters of the Arabic script blocks (Arabic, Supplement, Extended-A, presentation forms).
pub(crate) fn is_arabic(c: char) -> bool {
    matches!(c, '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' | '\u{08A0}'..='\u{08FF}'
        | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
}

/// The dominant language of `text` by letter count (Arabic script vs Latin script). Ties and text
/// without letters return Arabic.
pub fn detect(text: &str) -> Lang {
    let (mut ar, mut latin) = (0usize, 0usize);
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        if is_arabic(c) {
            ar += 1;
        } else if c.is_ascii_alphabetic() || matches!(c, '\u{00C0}'..='\u{024F}') {
            latin += 1;
        }
    }
    if latin > ar {
        Lang::English
    } else {
        Lang::Arabic
    }
}
