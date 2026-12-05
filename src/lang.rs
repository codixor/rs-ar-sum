//! Language handling. Every word is analysed by the language chosen for its script: one language for
//! Arabic-script words (Arabic, Persian or Urdu) and one for Latin-script words (English or French), so
//! mixed text works without configuration.

use crate::normalize::normalize;
use crate::stop::stopwords;
use rust_stemmers::Algorithm;

/// Supported languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Lang {
    Arabic,
    English,
    French,
    Persian,
    Urdu,
}

impl Lang {
    /// ISO 639-1 code.
    pub fn code(self) -> &'static str {
        match self {
            Lang::Arabic => "ar",
            Lang::English => "en",
            Lang::French => "fr",
            Lang::Persian => "fa",
            Lang::Urdu => "ur",
        }
    }

    /// True for languages written in the Arabic script.
    pub fn arabic_script(self) -> bool {
        matches!(self, Lang::Arabic | Lang::Persian | Lang::Urdu)
    }

    /// The Snowball algorithm, when one exists. Persian and Urdu use this crate's light stemmers.
    pub(crate) fn algorithm(self) -> Option<Algorithm> {
        match self {
            Lang::Arabic => Some(Algorithm::Arabic),
            Lang::English => Some(Algorithm::English),
            Lang::French => Some(Algorithm::French),
            Lang::Persian | Lang::Urdu => None,
        }
    }
}

/// True for letters of the Arabic script blocks (Arabic, Supplement, Extended-A, presentation forms).
pub(crate) fn is_arabic(c: char) -> bool {
    matches!(c, '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' | '\u{08A0}'..='\u{08FF}'
        | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
}

fn is_latin(c: char) -> bool {
    c.is_ascii_alphabetic() || matches!(c, '\u{00C0}'..='\u{024F}')
}

/// The dominant language of `text`: the script with more letters decides between
/// [`detect_arabic_script`] and [`detect_latin`]. Ties and text without letters count as Arabic script.
pub fn detect(text: &str) -> Lang {
    let (mut ar, mut latin) = (0usize, 0usize);
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        if is_arabic(c) {
            ar += 1;
        } else if is_latin(c) {
            latin += 1;
        }
    }
    if latin > ar {
        detect_latin(text)
    } else {
        detect_arabic_script(text)
    }
}

/// Arabic, Persian or Urdu, from letters that only some of them use.
/// Urdu: ٹ ڈ ڑ ں ھ ہ ے ۓ. Persian/Urdu: پ چ ژ گ and the Persian forms ی ک. Arabic: ة ى ي ك أ إ ؤ ئ.
/// Noon ghunna or bari ye is strong Urdu evidence. Otherwise require two
/// Urdu markers. Persian wins when its letters outnumber the
/// Arabic-only ones.
pub fn detect_arabic_script(text: &str) -> Lang {
    let (mut ur, mut fa, mut ar) = (0usize, 0usize, 0usize);
    for c in text.chars() {
        match c {
            'ں' | 'ے' | 'ۓ' => return Lang::Urdu,
            'ٹ' | 'ڈ' | 'ڑ' | 'ھ' | 'ہ' => ur += 1,
            'پ' | 'چ' | 'ژ' | 'گ' | 'ی' | 'ک' => fa += 1,
            'ة' | 'ى' | 'ي' | 'ك' | 'أ' | 'إ' | 'ؤ' | 'ئ' => ar += 1,
            _ => {}
        }
    }
    if ur >= 2 {
        Lang::Urdu
    } else if fa > ar {
        Lang::Persian
    } else {
        Lang::Arabic
    }
}

/// English or French: stopwords found in only one of the two lists, plus French accented letters.
pub fn detect_latin(text: &str) -> Lang {
    let (en, fr) = (stopwords(Lang::English), stopwords(Lang::French));
    let norm = normalize(text);
    let (mut se, mut sf) = (0usize, 0usize);
    for w in norm
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        match (en.contains(w), fr.contains(w)) {
            (true, false) => se += 1,
            (false, true) => sf += 1,
            _ => {}
        }
    }
    sf += norm
        .chars()
        .filter(|c| {
            matches!(
                c,
                'é' | 'è' | 'ê' | 'à' | 'â' | 'ç' | 'ù' | 'û' | 'î' | 'ô' | 'œ'
            )
        })
        .count();
    if sf > se { Lang::French } else { Lang::English }
}
