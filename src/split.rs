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
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = Vec::new();
    let (mut start, mut i) = (0usize, 0usize);
    while i < chars.len() {
        let c = chars[i].1;
        let brk = match c {
            '\n' => !soft_wrap(text, chars[i].0),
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
    // Without a separator, repeated periods followed by closing quotes used
    // to rescan and lowercase the entire growing prefix. A longer word cannot
    // match an initial or abbreviation. Each scalar contributes at least one
    // byte after lowercasing, so this bound also preserves Unicode initials.
    let max_chars = ABBREV.iter().map(|s| s.len()).max().unwrap_or(1);
    let mut start = i;
    while start > 0 {
        let c = chars[start - 1].1;
        if c.is_whitespace() || c == '(' {
            break;
        }
        if i - start >= max_chars {
            return true;
        }
        start -= 1;
    }
    let word = &text[chars[start].0..chars[i].0];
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
