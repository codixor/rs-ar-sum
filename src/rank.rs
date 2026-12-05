//! Bounded extractive ranking. All publicly returned spans refer to the original document.
use crate::analyze::{Analysis, Analyzer};
use crate::graph::{self, Vector};
use crate::{Lang, Span, sentence_spans};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Method {
    /// Cosine similarity to the sum of unit sentence vectors.
    Centroid,
    /// Cosine graph PageRank. Damping must be in 0..=1 and iterations in 1..=100.
    TextRank { damping: f32, iterations: usize },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Budget {
    /// Hard upper bound on selected sentences.
    Sentences(usize),
    /// Fraction in 0..=1, rounded up. Zero selects nothing.
    Ratio(f32),
    /// Hard cap on Unicode scalar values in the returned spans. Separators are extra.
    Chars(usize),
}

/// Checked methods distinguish invalid settings and workload limits from no matching passage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RankError {
    InvalidParameter(&'static str),
    LimitExceeded(&'static str),
}
impl std::fmt::Display for RankError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidParameter(name) => write!(f, "invalid ranking parameter {name}"),
            Self::LimitExceeded(name) => write!(f, "ranking limit exceeded for {name}"),
        }
    }
}
impl std::error::Error for RankError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ranked {
    /// Zero-based position in the split document.
    pub index: usize,
    /// Byte range in the unchanged input.
    pub span: Span,
    /// Relevance before the MMR penalty. This is not a confidence probability.
    pub score: f32,
}
impl Ranked {
    /// Panics on invalid boundaries. Use [Self::get] for untrusted ranges.
    pub fn text<'a>(&self, src: &'a str) -> &'a str {
        self.span.text(src)
    }
    /// Check bounds and UTF-8 boundaries. The caller must verify the source revision.
    pub fn get<'a>(&self, src: &'a str) -> Option<&'a str> {
        self.span.get(src)
    }
}

/// Components in document order, before length, deduplication and diversity selection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SentenceScore {
    /// Length and heading adjustment for generic ranking. One during focused retrieval.
    pub structure: f32,
    pub span: Span,
    pub base: f32,
    pub query_similarity: Option<f32>,
    pub lead: f32,
    /// False when a focused request lacks qualifying evidence in this sentence.
    pub matches_focus: bool,
    pub relevance: f32,
}

#[derive(Debug, Clone)]
pub struct Summarizer {
    pub method: Method,
    /// Zero ignores the query. One ranks matching passages solely by query similarity.
    pub query_weight: f32,
    /// Relevance share in MMR. One disables the redundancy penalty.
    pub mmr_lambda: f32,
    /// Position preference before scaling by the generic relevance share.
    pub lead_bonus: f32,
    /// Generic summaries prefer sentences with this many primary terms.
    pub min_terms: usize,
    /// Force one script's language and detect the other from the document.
    pub lang: Option<Lang>,
}
impl Default for Summarizer {
    fn default() -> Self {
        Self {
            method: Method::Centroid,
            query_weight: 0.6,
            mmr_lambda: 0.7,
            lead_bonus: 0.05,
            min_terms: 3,
            lang: None,
        }
    }
}

fn fraction(name: &'static str, value: f32) -> Result<(), RankError> {
    if (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(RankError::InvalidParameter(name))
    }
}
fn limit(name: &'static str, value: usize, max: usize) -> Result<(), RankError> {
    if value > max {
        Err(RankError::LimitExceeded(name))
    } else {
        Ok(())
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Feature<'a> {
    Stem(&'a str),
    Surface(&'a str),
    Anchor(&'static str, &'a str),
}

fn features(a: &Analysis) -> impl Iterator<Item = (Feature<'_>, f64)> {
    a.terms
        .iter()
        .map(|s| (Feature::Stem(s), 1.0))
        .chain(a.surfaces.iter().map(|s| (Feature::Surface(s), 1.1)))
        .chain(
            a.anchors
                .iter()
                .map(|(kind, s)| (Feature::Anchor(kind, s), 2.0)),
        )
}

// Stable integer IDs and sorted sparse rows make tie handling reproducible.
// Include unseen query features in its norm, but never in document frequencies.
fn vectors(docs: &[Analysis], query: Option<&Analysis>) -> (Vec<Vector>, Option<Vector>, usize) {
    let mut ids = BTreeMap::new();
    let mut df = Vec::new();
    let mut weights = Vec::new();
    let mut rows = Vec::new();
    for (i, a) in docs.iter().chain(query).enumerate() {
        let mut row = Vector::new();
        for (feature, weight) in features(a) {
            let id = *ids.entry(feature).or_insert_with(|| {
                df.push(0usize);
                weights.push(weight);
                df.len() - 1
            });
            *row.entry(id).or_default() += 1.0;
        }
        if i < docs.len() {
            for &id in row.keys() {
                df[id] += 1;
            }
        }
        rows.push(row);
    }
    for row in &mut rows {
        for (&id, tf) in row.iter_mut() {
            let idf = ((1.0 + docs.len() as f64) / (1.0 + df[id] as f64)).ln() + 1.0;
            *tf = weights[id] * (1.0 + tf.ln()) * idf;
        }
        graph::unit(row);
    }
    let q = if query.is_some() { rows.pop() } else { None };
    (rows, q, df.len())
}

struct Document {
    rows: Vec<Vector>,
    sizes: Vec<usize>,
    scores: Vec<SentenceScore>,
    focused: bool,
}

// Prefer complete prose over headings, isolated labels and boilerplate.
// Saturation avoids rewarding a run-on passage just for being long.
fn prose_weight(raw: &str, terms: usize) -> f32 {
    let length = 0.55 + 0.45 * (terms as f32 / 14.0).min(1.0);
    let heading = raw.chars().any(char::is_uppercase)
        && !raw
            .chars()
            .any(|c| c.is_lowercase() || crate::lang::is_arabic(c));
    let boilerplate = raw.to_ascii_lowercase().contains("may be cited as");
    if heading || boilerplate {
        0.18 * length
    } else {
        length
    }
}

impl Summarizer {
    pub fn validate(&self) -> Result<(), RankError> {
        fraction("query_weight", self.query_weight)?;
        fraction("mmr_lambda", self.mmr_lambda)?;
        if !self.lead_bonus.is_finite() || self.lead_bonus < 0.0 {
            return Err(RankError::InvalidParameter("lead_bonus"));
        }
        if let Method::TextRank {
            damping,
            iterations,
        } = self.method
        {
            fraction("damping", damping)?;
            if !(1..=100).contains(&iterations) {
                return Err(RankError::InvalidParameter("iterations"));
            }
        }
        Ok(())
    }

    fn document(&self, text: &str, query: Option<&str>) -> Result<Document, RankError> {
        self.validate()?;
        let query = query.filter(|_| self.query_weight > 0.0);
        limit("document bytes", text.len(), 4 * 1024 * 1024)?;
        limit("query bytes", query.map_or(0, str::len), 8192)?;
        // Stop at the first excess sentence, before language detection or token analysis.
        let mut spans = Vec::new();
        for span in sentence_spans(text) {
            limit("sentences", spans.len() + 1, 50_000)?;
            spans.push(span);
        }
        // Count normalized UTF-8 bytes without making a second copy of the document.
        let mut words = 0;
        let mut bytes = 0;
        for c in crate::normalize::normalized_chars(text) {
            if c.is_alphanumeric() {
                if bytes == 0 {
                    words += 1;
                    limit("input words", words, 300_000)?;
                }
                bytes += c.len_utf8();
                limit("word bytes", bytes, 4096)?;
            } else {
                bytes = 0;
            }
        }
        let an = Analyzer::new(text, self.lang);
        let q = query.map(|s| an.analyze(s));
        let mut docs = Vec::with_capacity(spans.len());
        let mut total = 0;
        for span in &spans {
            let a = an.analyze(span.text(text));
            total += a.terms.len();
            limit("content terms", total, 200_000)?;
            docs.push(a);
        }
        let (rows, qv, width) = vectors(&docs, q.as_ref());
        let base = match self.method {
            Method::Centroid => graph::centroid(&rows),
            Method::TextRank {
                damping,
                iterations,
            } => graph::text_rank(&rows, width, damping.into(), iterations),
        };
        let mut scores = Vec::with_capacity(spans.len());
        for (i, span) in spans.into_iter().enumerate() {
            let doc = &docs[i];
            let matches_focus = q.as_ref().is_none_or(|q| doc.matches(q));
            let similarity = qv
                .as_ref()
                .map(|v| graph::dot(&rows[i], v).clamp(0.0, 1.0) as f32);
            let base = base[i] as f32;
            let weight = if q.is_some() { self.query_weight } else { 0.0 };
            let structure = if q.is_some() {
                1.0
            } else {
                prose_weight(span.text(text), doc.terms.len())
            };
            let lead = if doc.terms.is_empty() {
                0.0
            } else if q.is_none() {
                (structure * self.lead_bonus * (12.0 / (1.0 + 0.65 * i as f32))).min(f32::MAX)
            } else {
                (1.0 - weight) * self.lead_bonus / (1 + i) as f32
            };
            let relevance = if matches_focus {
                (1.0 - weight) * base * structure + weight * similarity.unwrap_or_default() + lead
            } else {
                0.0
            };
            scores.push(SentenceScore {
                structure,
                span,
                base,
                query_similarity: similarity,
                lead,
                matches_focus,
                relevance,
            });
        }
        Ok(Document {
            rows,
            sizes: docs.iter().map(|a| a.terms.len()).collect(),
            scores,
            focused: q.is_some(),
        })
    }

    /// Explain the ranker without treating lexical similarity as factual verification.
    pub fn explain(
        &self,
        text: &str,
        query: Option<&str>,
    ) -> Result<Vec<SentenceScore>, RankError> {
        Ok(self.document(text, query)?.scores)
    }
    pub fn try_score(
        &self,
        text: &str,
        query: Option<&str>,
    ) -> Result<(Vec<Span>, Vec<f32>), RankError> {
        Ok(self
            .explain(text, query)?
            .into_iter()
            .map(|s| (s.span, s.relevance))
            .unzip())
    }
    /// Returns empty vectors on invalid input or limits. Use [Self::try_score] for diagnostics.
    pub fn score(&self, text: &str, query: Option<&str>) -> (Vec<Span>, Vec<f32>) {
        self.try_score(text, query).unwrap_or_default()
    }
    /// Returns no passages on errors or unmatched focus. Use [Self::try_summarize] for diagnostics.
    pub fn summarize(&self, text: &str, query: Option<&str>, budget: Budget) -> Vec<Ranked> {
        self.try_summarize(text, query, budget).unwrap_or_default()
    }
    /// Hard budget, original order. A supplied nonzero-weight query requires topical overlap
    /// and matching explicit cue anchors. These checks cannot prove that the text answers a question.
    pub fn try_summarize(
        &self,
        text: &str,
        query: Option<&str>,
        budget: Budget,
    ) -> Result<Vec<Ranked>, RankError> {
        self.validate()?;
        if let Budget::Ratio(r) = budget {
            fraction("ratio", r)?;
        }
        if matches!(
            budget,
            Budget::Sentences(0) | Budget::Chars(0) | Budget::Ratio(0.0)
        ) {
            return Ok(vec![]);
        }
        let doc = self.document(text, query)?;
        let n = doc.rows.len();
        let (count, mut remaining) = match budget {
            Budget::Sentences(k) => (k, usize::MAX),
            Budget::Ratio(r) => (((n as f32 * r).ceil() as usize).max(1), usize::MAX),
            Budget::Chars(c) => (n, c),
        };
        let mut seen = HashSet::new();
        let mut choices = Vec::new();
        for (i, s) in doc.scores.iter().enumerate() {
            if !s.matches_focus {
                continue;
            }
            let raw = s.span.text(text);
            let len = raw.chars().count();
            if len <= remaining && seen.insert(raw) {
                choices.push((i, len, 0.0_f64));
            }
        }
        if !doc.focused
            && choices
                .iter()
                .any(|&(i, _, _)| doc.sizes[i] >= self.min_terms)
        {
            choices.retain(|&(i, _, _)| doc.sizes[i] >= self.min_terms);
        }
        let lambda = f64::from(self.mmr_lambda);
        let mut selected = Vec::new();
        let mut work = 0;
        while !choices.is_empty() && selected.len() < count {
            work += choices.len();
            limit("selection work", work, 10_000_000)?;
            let value = |(i, _, red): (usize, usize, f64)| {
                lambda * f64::from(doc.scores[i].relevance) - (1.0 - lambda) * red
            };
            let best = choices
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| {
                    value(**a)
                        .total_cmp(&value(**b))
                        .then_with(|| b.0.cmp(&a.0))
                })
                .unwrap()
                .0;
            let (index, len, _) = choices.swap_remove(best);
            let s = doc.scores[index];
            selected.push(Ranked {
                index,
                span: s.span,
                score: s.relevance,
            });
            remaining -= len;
            if selected.len() == count {
                break;
            }
            choices.retain(|&(_, len, _)| len <= remaining);
            if lambda < 1.0 {
                for (i, _, red) in &mut choices {
                    *red = red.max(graph::dot(&doc.rows[*i], &doc.rows[index]));
                }
            }
        }
        selected.sort_unstable_by_key(|r| r.index);
        Ok(selected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_mmr_agrees_with_recomputing_every_pair() {
        let text = "Copper cable carries current. Copper wire carries current. Birds migrate south. Solar panels supply current. Migrating birds fly south. Copper roofs age.";
        for lambda in [0.0, 0.3, 0.7, 1.0] {
            let s = Summarizer {
                min_terms: 0,
                mmr_lambda: lambda,
                ..Default::default()
            };
            let d = s.document(text, None).unwrap();
            let mut picked: Vec<usize> = vec![];
            while picked.len() < d.rows.len() {
                let score = |i: usize| {
                    let red = picked
                        .iter()
                        .map(|&j| graph::dot(&d.rows[i], &d.rows[j]))
                        .fold(0.0, f64::max);
                    f64::from(lambda) * f64::from(d.scores[i].relevance)
                        - (1.0 - f64::from(lambda)) * red
                };
                let next = (0..d.rows.len())
                    .filter(|i| !picked.contains(i))
                    .max_by(|&i, &j| score(i).total_cmp(&score(j)).then(j.cmp(&i)))
                    .unwrap();
                picked.push(next);
                let mut expected = picked.clone();
                expected.sort_unstable();
                let actual = s
                    .try_summarize(text, None, Budget::Sentences(picked.len()))
                    .unwrap();
                assert_eq!(actual.iter().map(|r| r.index).collect::<Vec<_>>(), expected);
            }
        }
    }
}
