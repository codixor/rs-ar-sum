//! Normalisation for analysis only. Summaries always return the original, unnormalised text.

/// Light normalisation applied before stopword lookup and stemming:
/// removes Arabic diacritics (harakat, tanwin, shadda, sukun, dagger alef), Quranic annotation marks,
/// tatweel and invisible direction/joiner characters (a zero-width non-joiner becomes a space); maps alef variants (أ إ آ ٱ) to ا, Persian
/// kaf/yeh to Arabic, ۀ to ه, Arabic-Indic and Persian digits to 0-9; lowercases everything.
/// Meaning-changing letter folds (ة ى ؤ ئ) are left to [`fold`], applied after stemming.
pub fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    out.extend(normalized_chars(text));
    out
}

pub(crate) fn normalized_chars(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().filter_map(light).flat_map(char::to_lowercase)
}

fn light(c: char) -> Option<char> {
    match c {
        // harakat, tanwin, shadda, sukun, Quranic small marks, superscript (dagger) alef
        '\u{0610}'..='\u{061A}' | '\u{064B}'..='\u{065F}' | '\u{0670}' => None,
        '\u{06D6}'..='\u{06DC}'
        | '\u{06DF}'..='\u{06E4}'
        | '\u{06E7}'..='\u{06E8}'
        | '\u{06EA}'..='\u{06ED}' => None,
        '\u{0640}' => None,      // tatweel
        '\u{200C}' => Some(' '), // zero-width non-joiner: a word boundary in Persian and Urdu
        '\u{200B}'
        | '\u{200D}'..='\u{200F}'
        | '\u{061C}'
        | '\u{FEFF}'
        | '\u{202A}'..='\u{202E}'
        | '\u{2066}'..='\u{2069}' => None,
        'أ' | 'إ' | 'آ' | 'ٱ' | 'ٲ' | 'ٳ' => Some('ا'),
        'ک' => Some('ك'),
        'ی' => Some('ي'),
        'ۀ' => Some('ه'),
        '٠'..='٩' => char::from_digit(c as u32 - 0x0660, 10),
        '۰'..='۹' => char::from_digit(c as u32 - 0x06F0, 10),
        _ => Some(c),
    }
}

/// Letter folds that help matching but can change meaning: ة→ه, ى→ي, ؤ→و, ئ→ي.
/// Applied to stems, never to displayed text.
pub fn fold(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'ة' => 'ه',
            'ى' => 'ي',
            'ؤ' => 'و',
            'ئ' => 'ي',
            _ => c,
        })
        .collect()
}
