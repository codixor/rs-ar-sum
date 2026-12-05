//! Sentence splitting that keeps byte ranges into the original text.

/// A sentence as a byte range of the original text (whitespace trimmed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    /// Slice the original source, returning None for invalid ranges or UTF-8 boundaries.
    /// Callers storing spans should also retain the document revision.
    pub fn get<'a>(&self, src: &'a str) -> Option<&'a str> {
        src.get(self.start..self.end)
    }

    /// Slice the original source. Panics on invalid boundaries. See [Span::get].
    pub fn text<'a>(&self, src: &'a str) -> &'a str {
        &src[self.start..self.end]
    }
}

const ABBREV: &[&str] = &[
    "mr", "mrs", "ms", "dr", "prof", "st", "vs", "etc", "jr", "sr", "inc", "ltd", "co", "no",
    "fig", "e.g", "i.e", "al", // English
    "mme", "mmes", "mlle", "mm", "cf", "env", "art", "chap", "vol", "éd", "ste", "av",
    "apr", // French
];

/// Split into original spans. Hard line breaks end a sentence. Likely prose
/// wraps remain inside the original span, including the newline. A period does not break
/// inside a number (`3.14`), before a non-space character (`e.g.x`, URLs), after a known English or
/// French abbreviation (`Dr.`) or after a single capital initial (`J. Smith`). Closing quotes and brackets stay
/// with their sentence. Pieces without any letter or digit are dropped.
pub fn sentences(text: &str) -> Vec<Span> {
    sentence_spans(text).collect()
}

/// Yield the same byte ranges as [sentences] with bounded scratch space.
/// Stop early to avoid collecting or splitting the rest of a document.
///
///     use rs_ar_sum::sentence_spans;
///     let text = "First! التالي؟";
///     assert_eq!(sentence_spans(text).next().unwrap().text(text), "First!");
pub fn sentence_spans(text: &str) -> impl Iterator<Item = Span> + '_ {
    let mut chars = text.char_indices().peekable();
    let mut start = 0;
    std::iter::from_fn(move || {
        while start < text.len() {
            while let Some((at, c)) = chars.next() {
                let boundary = match c {
                    '\n' => !soft_wrap(text, at),
                    '!' | '?' | '؟' | '۔' | '…' | '۝' => true,
                    '.' => period_breaks(text, at, chars.peek().map(|&(_, c)| c)),
                    _ => false,
                };
                if !boundary {
                    continue;
                }
                // U+06DD encloses the following verse number.
                if c == '۝' {
                    while chars
                        .next_if(|&(_, d)| matches!(d, '0'..='9' | '٠'..='٩' | '۰'..='۹'))
                        .is_some()
                    {}
                }
                if c != '\n' {
                    while chars.next_if(|&(_, d)| is_closer(d)).is_some() {}
                }
                break;
            }
            let end = chars.peek().map_or(text.len(), |&(at, _)| at);
            let tail = text[start..end].trim_start();
            start = end;
            let offset = end - tail.len();
            let trimmed = tail.trim_end();
            if trimmed.chars().any(char::is_alphanumeric) {
                return Some(Span {
                    start: offset,
                    end: offset + trimmed.len(),
                });
            }
        }
        None
    })
}

fn is_closer(c: char) -> bool {
    matches!(
        c,
        '!' | '?' | '؟' | '.' | '…' | '"' | '\'' | ')' | ']' | '}' | '»' | '”' | '’'
    )
}

fn soft_wrap(text: &str, at: usize) -> bool {
    let line = text[..at].rsplit('\n').next().unwrap_or_default().trim();
    let next = text[at + 1..]
        .split('\n')
        .next()
        .unwrap_or_default()
        .trim_start();
    let Some(first) = next.chars().next() else {
        return false;
    };
    // Short lines, headings and list boundaries are more likely structural.
    if line.chars().count() < 38
        || line.split_whitespace().count() < 5
        || line.ends_with(['.', ':', '!', '?', '؟', '۔', '…', ';', '؛', '|'])
        || line.contains(['\t', '|'])
        || next.starts_with("SEC.")
        || next.starts_with("SECTION ")
        || !first.is_alphabetic()
    {
        return false;
    }
    line.chars()
        .any(|c| c.is_lowercase() || crate::lang::is_arabic(c))
        && next
            .chars()
            .any(|c| c.is_lowercase() || crate::lang::is_arabic(c))
}

fn period_breaks(text: &str, at: usize, next: Option<char>) -> bool {
    // This also covers decimal points followed by a digit.
    if next.is_some_and(|c| {
        !c.is_whitespace() && !matches!(c, '"' | '\'' | ')' | ']' | '»' | '”' | '’' | '.')
    }) {
        return false;
    }
    // Without a separator, repeated periods followed by closing quotes used
    // to rescan and lowercase the entire growing prefix. A longer word cannot
    // match an initial or abbreviation. Each scalar contributes at least one
    // byte after lowercasing, so this bound also preserves Unicode initials.
    let max_chars = ABBREV.iter().map(|s| s.len()).max().unwrap_or(1);
    let mut start = at;
    for (count, (pos, c)) in text[..at].char_indices().rev().enumerate() {
        if c.is_whitespace() || c == '(' {
            break;
        }
        if count >= max_chars {
            return true;
        }
        start = pos;
    }
    let word = &text[start..at];
    let mut wc = word.chars();
    if let (Some(first), None) = (wc.next(), wc.next()) {
        if first.is_uppercase() {
            return false; // initial: "J. Smith"
        }
    }
    !ABBREV.contains(&word.to_lowercase().as_str())
}
