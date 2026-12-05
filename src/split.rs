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

/// Splits `text` into sentences. Breaks on `. ! ? … ؟ ۔ ۝` and on line breaks. A period does not break
/// inside a number (`3.14`), before a non-space character (`e.g.x`, URLs), after a known English or
/// French abbreviation (`Dr.`) or after a single capital initial (`J. Smith`). Closing quotes and brackets stay
/// with their sentence. Pieces without any letter or digit are dropped.
pub fn sentences(text: &str) -> Vec<Span> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = Vec::new();
    let (mut start, mut i) = (0usize, 0usize);
    while i < chars.len() {
        let c = chars[i].1;
        let brk = match c {
            '\n' => true,
            '!' | '?' | '؟' | '۔' | '…' | '۝' => true,
            '.' => period_breaks(text, &chars, i),
            _ => false,
        };
        if !brk {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        // U+06DD encloses the following verse number. Keep its digits in this span.
        if c == '۝' {
            while j < chars.len() && matches!(chars[j].1, '0'..='9' | '٠'..='٩' | '۰'..='۹') {
                j += 1;
            }
        }
        if c != '\n' {
            while j < chars.len()
                && matches!(
                    chars[j].1,
                    '!' | '?' | '؟' | '.' | '…' | '"' | '\'' | ')' | ']' | '}' | '»' | '”' | '’'
                )
            {
                j += 1;
            }
        }
        let end = chars.get(j).map_or(text.len(), |&(b, _)| b);
        push(&mut out, text, start, end);
        start = end;
        i = j;
    }
    push(&mut out, text, start, text.len());
    out
}

fn period_breaks(text: &str, chars: &[(usize, char)], i: usize) -> bool {
    let prev = i.checked_sub(1).map(|p| chars[p].1);
    let next = chars.get(i + 1).map(|&(_, c)| c);
    if prev.is_some_and(|c| c.is_ascii_digit()) && next.is_some_and(|c| c.is_ascii_digit()) {
        return false;
    }
    if next.is_some_and(|c| {
        !c.is_whitespace() && !matches!(c, '"' | '\'' | ')' | ']' | '»' | '”' | '’' | '.')
    }) {
        return false;
    }
    // the word just before the period
    let word = text[..chars[i].0]
        .rsplit(|c: char| c.is_whitespace() || c == '(')
        .next()
        .unwrap_or_default();
    let mut wc = word.chars();
    if let (Some(first), None) = (wc.next(), wc.next()) {
        if first.is_uppercase() {
            return false; // initial: "J. Smith"
        }
    }
    !ABBREV.contains(&word.to_lowercase().as_str())
}

fn push(out: &mut Vec<Span>, text: &str, start: usize, end: usize) {
    let piece = &text[start..end];
    let lead = piece.len() - piece.trim_start().len();
    let trimmed = piece.trim();
    if trimmed.chars().any(char::is_alphanumeric) {
        out.push(Span {
            start: start + lead,
            end: start + lead + trimmed.len(),
        });
    }
}
