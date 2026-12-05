//! Retain the source alongside an extract. No lexical test can certify semantic equivalence.
use crate::{Budget, RankError, Ranked, Span, Summarizer};

/// A ranked navigation aid borrowing the complete, unmodified input.
/// Debug output includes counts only. Treat [Self::source] as potentially sensitive.
#[derive(Clone)]
pub struct Evidence<'a> {
    source: &'a str,
    selected: Vec<Ranked>,
}

impl std::fmt::Debug for Evidence<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Evidence")
            .field("source_bytes", &self.source.len())
            .field("selected_count", &self.selected.len())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextError {
    InvalidSpan,
    InsufficientBudget { required_chars: usize },
}
impl std::fmt::Display for ContextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidSpan => f.write_str("invalid required source range"),
            Self::InsufficientBudget { required_chars } => {
                write!(f, "context requires {required_chars} characters")
            }
        }
    }
}
impl std::error::Error for ContextError {}

impl Summarizer {
    /// Keep the original available even if the ranking finds no evidence.
    ///
    /// ```
    /// use rs_ar_sum::{Budget, Summarizer, sentences};
    /// let text = "Visitors may enter. Except on Fridays.";
    /// let e = Summarizer::default().evidence(text, Some("visitors"), Budget::Sentences(1))?;
    /// assert_eq!(e.source(), text);
    /// assert!(e.context(&[], 10).is_err());
    /// assert_eq!(e.context(&[sentences(text)[1]], 100)?, text);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn evidence<'a>(
        &self,
        source: &'a str,
        query: Option<&str>,
        budget: Budget,
    ) -> Result<Evidence<'a>, RankError> {
        Ok(Evidence {
            source,
            selected: self.try_summarize(source, query, budget)?,
        })
    }
}
impl<'a> Evidence<'a> {
    /// Exact original bytes including whitespace, punctuation and omitted passages.
    pub fn source(&self) -> &'a str {
        self.source
    }
    pub fn selected(&self) -> &[Ranked] {
        &self.selected
    }

    /// Return a single continuous excerpt containing every selected sentence and
    /// every caller-required range, including all intervening context. With no
    /// reviewed ranges, conservatively require the entire source. Never truncate.
    /// The caller must identify complete relevant context on this same revision.
    pub fn context(&self, required: &[Span], max_chars: usize) -> Result<&'a str, ContextError> {
        let mut start = self.source.len();
        let mut end = 0;
        for span in required
            .iter()
            .copied()
            .chain(self.selected.iter().map(|s| s.span))
        {
            if span.start >= span.end || span.get(self.source).is_none() {
                return Err(ContextError::InvalidSpan);
            }
            start = start.min(span.start);
            end = end.max(span.end);
        }
        let text = if required.is_empty() {
            self.source
        } else {
            &self.source[start..end]
        };
        let required_chars = text.chars().count();
        if required_chars > max_chars {
            return Err(ContextError::InsufficientBudget { required_chars });
        }
        Ok(text)
    }
}
