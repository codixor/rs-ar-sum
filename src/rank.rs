//! Sentence vectors, scoring and selection.

use crate::lang::{Lang, is_arabic};
use crate::normalize::{fold, normalize};
use crate::split::{Span, sentences};
use crate::stop::stopwords;
use rust_stemmers::Stemmer;
use std::collections::HashMap;

/// How sentences are scored before selection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Method {
    /// Cosine similarity of each sentence's TF-IDF vector to the document centroid.
    Centroid,
    /// TextRank: PageRank over the sentence cosine-similarity graph.
    TextRank { damping: f32, iterations: usize },
}

/// Summary length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Budget {
    /// At most this many sentences.
    Sentences(usize),
    /// This fraction of the sentences (rounded up, at least one).
    Ratio(f32),
    /// Up to this many characters of sentence text (always at least one sentence).
    Chars(usize),
}

/// A selected sentence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ranked {
    /// Index of the sentence in the document.
    pub index: usize,
    /// Byte range in the original text.
    pub span: Span,
    /// Final score used for selection (before redundancy penalty).
    pub score: f32,
}

impl Ranked {
    pub fn text<'a>(&self, src: &'a str) -> &'a str {
        self.span.text(src)
    }
}

/// Configuration. `Summarizer::default()` is centroid scoring, query weight 0.6, MMR lambda 0.7,
/// a mild lead bonus and sentences under 3 terms skipped.
#[derive(Debug, Clone)]
pub struct Summarizer {
    pub method: Method,
    /// Weight of query similarity when a query is given (0 = ignore query, 1 = query only).
    pub query_weight: f32,
    /// MMR trade-off: 1 = pure relevance, lower values push away sentences similar to ones already picked.
    pub mmr_lambda: f32,
    /// Extra score for early sentences: `lead_bonus / (1 + index)`.
    pub lead_bonus: f32,
    /// Sentences with fewer content terms are never picked (unless nothing else is left).
    pub min_terms: usize,
}

impl Default for Summarizer {
    fn default() -> Self {
        Summarizer {
            method: Method::Centroid,
            query_weight: 0.6,
            mmr_lambda: 0.7,
            lead_bonus: 0.05,
            min_terms: 3,
        }
    }
}

type Vector = HashMap<u32, f32>;

struct Analyzer {
    ar: Stemmer,
    en: Stemmer,
}

impl Analyzer {
    fn new() -> Self {
        Analyzer {
            ar: Stemmer::create(Lang::Arabic.algorithm()),
            en: Stemmer::create(Lang::English.algorithm()),
        }
    }

    /// Content terms of `text`: normalised, stopwords removed, stemmed by script, folded.
    fn terms(&self, text: &str) -> Vec<String> {
        let norm = normalize(text);
        let stop = stopwords();
        norm.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .filter(|w| !stop.contains(*w) && !stop.contains(&fold(w)))
            .filter(|w| w.chars().count() > 1 || w.chars().all(|c| c.is_ascii_digit()))
            .map(|w| {
                let stem = if w.chars().any(is_arabic) {
                    self.ar.stem(strip_prefixes(w))
                } else {
                    self.en.stem(w)
                };
                let stem = fold(&stem);
                if stem.is_empty() { fold(w) } else { stem }
            })
            .collect()
    }
}

/// Light10-style prefix removal (Larkey, Ballesteros & Connell 2002): a leading و when more than 3
/// letters remain, then one of وال بال كال فال لل ال when at least 2 letters remain. The Snowball
/// Arabic stemmer does not remove the conjunction و, so «والصيام» and «الصيام» would otherwise differ.
fn strip_prefixes(w: &str) -> &str {
    let len = |s: &str| s.chars().count();
    let mut w = w;
    if let Some(rest) = w.strip_prefix('و') {
        if len(rest) >= 3 {
            w = rest;
        }
    }
    for p in ["وال", "بال", "كال", "فال", "لل", "ال"] {
        if let Some(rest) = w.strip_prefix(p) {
            if len(rest) >= 2 {
                return rest;
            }
        }
    }
    w
}

/// The content terms the ranker sees for `text` (normalised, stopwords removed, stemmed, folded).
/// Useful for keyword checks and debugging.
pub fn terms(text: &str) -> Vec<String> {
    Analyzer::new().terms(text)
}

fn cosine(a: &Vector, b: &Vector) -> f32 {
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let dot: f32 = small
        .iter()
        .filter_map(|(k, v)| large.get(k).map(|w| v * w))
        .sum();
    let na: f32 = a.values().map(|v| v * v).sum::<f32>().sqrt();
    let nb: f32 = b.values().map(|v| v * v).sum::<f32>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na * nb)
    }
}

impl Summarizer {
    /// Scores every sentence of `text`. Returns (spans, scores) in document order.
    pub fn score(&self, text: &str, query: Option<&str>) -> (Vec<Span>, Vec<f32>) {
        let (spans, vecs, qv, sizes) = self.vectors(text, query);
        let scores = self.relevance(&vecs, qv.as_ref(), &sizes);
        (spans, scores)
    }

    /// Picks summary sentences, returned in document order.
    pub fn summarize(&self, text: &str, query: Option<&str>, budget: Budget) -> Vec<Ranked> {
        let (spans, vecs, qv, sizes) = self.vectors(text, query);
        if spans.is_empty() {
            return Vec::new();
        }
        let rel = self.relevance(&vecs, qv.as_ref(), &sizes);
        let n = spans.len();
        let max_n = match budget {
            Budget::Sentences(k) => k.max(1).min(n),
            Budget::Ratio(r) => ((n as f32 * r.clamp(0.0, 1.0)).ceil() as usize).clamp(1, n),
            Budget::Chars(_) => n,
        };
        let eligible: Vec<usize> = {
            let e: Vec<usize> = (0..n).filter(|&i| sizes[i] >= self.min_terms).collect();
            if e.is_empty() { (0..n).collect() } else { e }
        };
        let mut picked: Vec<usize> = Vec::new();
        let mut chars = 0usize;
        while picked.len() < max_n {
            let best = eligible
                .iter()
                .copied()
                .filter(|i| !picked.contains(i))
                .map(|i| {
                    let red = picked
                        .iter()
                        .map(|&j| cosine(&vecs[i], &vecs[j]))
                        .fold(0.0f32, f32::max);
                    (i, self.mmr_lambda * rel[i] - (1.0 - self.mmr_lambda) * red)
                })
                .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
            let Some((i, _)) = best else { break };
            if let Budget::Chars(limit) = budget {
                let len = spans[i].text(text).chars().count();
                if !picked.is_empty() && chars + len > limit {
                    break;
                }
                chars += len;
            }
            picked.push(i);
        }
        picked.sort_unstable();
        picked
            .into_iter()
            .map(|i| Ranked {
                index: i,
                span: spans[i],
                score: rel[i],
            })
            .collect()
    }

    #[allow(clippy::type_complexity)]
    fn vectors(
        &self,
        text: &str,
        query: Option<&str>,
    ) -> (Vec<Span>, Vec<Vector>, Option<Vector>, Vec<usize>) {
        let an = Analyzer::new();
        let spans = sentences(text);
        let mut ids: HashMap<String, u32> = HashMap::new();
        let docs: Vec<Vec<u32>> = spans
            .iter()
            .map(|s| {
                an.terms(s.text(text))
                    .into_iter()
                    .map(|t| {
                        let next = ids.len() as u32;
                        *ids.entry(t).or_insert(next)
                    })
                    .collect()
            })
            .collect();
        let n = docs.len() as f32;
        let mut df: HashMap<u32, f32> = HashMap::new();
        for d in &docs {
            let mut seen: Vec<u32> = d.clone();
            seen.sort_unstable();
            seen.dedup();
            for t in seen {
                *df.entry(t).or_default() += 1.0;
            }
        }
        // smoothed idf: never zero, so words in every sentence still count a little
        let idf = |t: &u32| ((1.0 + n) / (1.0 + df.get(t).copied().unwrap_or(0.0))).ln() + 1.0;
        let tfidf = |d: &[u32]| -> Vector {
            let mut v = Vector::new();
            for t in d {
                *v.entry(*t).or_default() += 1.0;
            }
            // sublinear tf
            for (t, c) in v.iter_mut() {
                *c = (1.0 + c.ln()) * idf(t);
            }
            v
        };
        let sizes = docs.iter().map(Vec::len).collect();
        let vecs: Vec<Vector> = docs.iter().map(|d| tfidf(d)).collect();
        let qv = query.map(|q| {
            let qt: Vec<u32> = an
                .terms(q)
                .into_iter()
                .filter_map(|t| ids.get(&t).copied())
                .collect();
            tfidf(&qt)
        });
        (spans, vecs, qv, sizes)
    }

    fn relevance(&self, vecs: &[Vector], qv: Option<&Vector>, sizes: &[usize]) -> Vec<f32> {
        let n = vecs.len();
        let base: Vec<f32> = match self.method {
            Method::Centroid => {
                let mut c = Vector::new();
                for v in vecs {
                    let norm: f32 = v.values().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
                    for (k, x) in v {
                        *c.entry(*k).or_default() += x / norm;
                    }
                }
                vecs.iter().map(|v| cosine(v, &c)).collect()
            }
            Method::TextRank {
                damping,
                iterations,
            } => {
                let w: Vec<Vec<f32>> = (0..n)
                    .map(|i| {
                        (0..n)
                            .map(|j| {
                                if i == j {
                                    0.0
                                } else {
                                    cosine(&vecs[i], &vecs[j])
                                }
                            })
                            .collect()
                    })
                    .collect();
                let out: Vec<f32> = w.iter().map(|r| r.iter().sum()).collect();
                let mut pr = vec![1.0 / n as f32; n];
                for _ in 0..iterations {
                    let next: Vec<f32> = (0..n)
                        .map(|i| {
                            let s: f32 = (0..n)
                                .filter(|&j| out[j] > 0.0)
                                .map(|j| w[j][i] / out[j] * pr[j])
                                .sum();
                            (1.0 - damping) / n as f32 + damping * s
                        })
                        .collect();
                    pr = next;
                }
                let mx = pr.iter().copied().fold(0.0f32, f32::max).max(1e-9);
                pr.into_iter().map(|p| p / mx).collect()
            }
        };
        let q = qv.filter(|q| !q.is_empty());
        (0..n)
            .map(|i| {
                let mut s = match q {
                    Some(q) => {
                        (1.0 - self.query_weight) * base[i]
                            + self.query_weight * cosine(&vecs[i], q)
                    }
                    None => base[i],
                };
                if sizes[i] > 0 {
                    s += self.lead_bonus / (1.0 + i as f32);
                }
                s
            })
            .collect()
    }
}
