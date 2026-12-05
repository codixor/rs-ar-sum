//! Conservative adjacent-sentence expansion. These are lexical hints, not proof
//! that the resulting passage contains every relevant qualification.
use crate::{ContextError, Evidence, Span, normalize, sentences};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ContextReason {
    Exception,
    Condition,
    Correction,
    Attribution,
    Definition,
    Uncertainty,
    Reference,
}

/// A dependency between adjacent sentences, identified by original byte offsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextLink {
    pub left: Span,
    pub right: Span,
    pub reason: ContextReason,
}

/// One contiguous source slice. Gaps between selected passages are retained.
/// Debug output omits the excerpt. Reading the text directly still returns the original.
#[derive(Clone, PartialEq, Eq)]
pub struct ContextWindow<'a> {
    pub span: Span,
    pub text: &'a str,
    pub links: Vec<ContextLink>,
}

impl std::fmt::Debug for ContextWindow<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContextWindow")
            .field("span", &self.span)
            .field("link_count", &self.links.len())
            .finish_non_exhaustive()
    }
}

fn has(words: &[&str], cues: &[&str]) -> bool {
    words.iter().any(|w| cues.contains(w))
}
fn words(s: &str) -> Vec<&str> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect()
}
fn shared_content(a: &[&str], b: &[&str]) -> bool {
    let keys: BTreeSet<_> = a
        .iter()
        .filter(|w| w.chars().count() >= 4)
        .copied()
        .collect();
    b.iter().any(|w| keys.contains(w))
}

fn relation(left: &str, right: &str) -> Option<ContextReason> {
    use ContextReason::*;
    let l = normalize(left);
    let r = normalize(right);
    let a = words(&l);
    let b = words(&r);
    let head = &b[..b.len().min(8)];
    let first = b.first().copied().unwrap_or_default();
    if has(
        head,
        &[
            "except",
            "unless",
            "excluding",
            "الا",
            "باستثناء",
            "ويستثنى",
            "يستثنى",
            "عدا",
            "sauf",
            "مگر",
            "سوائے",
        ],
    ) {
        return Some(Exception);
    }
    if has(
        head,
        &[
            "correction",
            "corrected",
            "retracted",
            "revoked",
            "superseded",
            "withdrawn",
            "reversed",
            "تصحيح",
            "استدراك",
            "الغي",
            "الغت",
            "سحبت",
            "سحبته",
            "تراجعت",
            "صححت",
            "rectification",
            "annule",
            "اصلاح",
        ],
    ) || matches!(
        first,
        "however" | "instead" | "but" | "لكن" | "ولكن" | "cependant" | "mais" | "اما" | "ليكن"
    ) {
        return Some(Correction);
    }
    if has(
        head,
        &[
            "if",
            "provided",
            "otherwise",
            "conditional",
            "اذا",
            "بشرط",
            "شريطة",
            "والا",
            "si",
            "اگر",
        ],
    ) || b.starts_with(&["subject", "to"])
        || b.starts_with(&["conditions", "apply"])
    {
        return Some(Condition);
    }
    let uncertain = has(
        head,
        &[
            "preliminary",
            "provisional",
            "unconfirmed",
            "uncertain",
            "اولي",
            "اولية",
            "مبدئي",
            "مبدئية",
            "مؤقت",
            "provisoire",
        ],
    );
    if has(
        &a,
        &[
            "reported",
            "stated",
            "quoted",
            "described",
            "witness",
            "spokesperson",
            "according",
            "شاهد",
            "المتحدث",
            "بحسب",
            "announced",
            "قال",
            "صرح",
            "نقل",
            "ذكر",
            "افاد",
            "اعلن",
            "اعلنت",
            "declare",
            "déclaré",
            "گفت",
            "کہا",
        ],
    ) && (uncertain
        || left.trim_end().ends_with(':')
        || has(
            head,
            &[
                "reportedly",
                "report",
                "statement",
                "التقرير",
                "البيان",
                "تصريح",
                "بحسب",
                "rapport",
            ],
        )
        || right.starts_with(['«', '“', '"']))
    {
        return Some(Attribution);
    }
    if uncertain {
        return Some(Uncertainty);
    }
    if has(
        &a,
        &[
            "means",
            "denotes",
            "defined",
            "يقصد",
            "يعني",
            "تعني",
            "تعريف",
            "désigne",
            "signifie",
            "منظور",
            "مراد",
        ],
    ) && shared_content(&a, &b)
    {
        return Some(Definition);
    }
    if matches!(
        first,
        "it" | "its"
            | "this"
            | "these"
            | "those"
            | "they"
            | "their"
            | "he"
            | "she"
            | "ذلك"
            | "هذه"
            | "هذا"
            | "وهو"
            | "وهي"
            | "وهذا"
            | "وهذه"
            | "ceci"
            | "cela"
            | "اين"
            | "يہ"
            | "يه"
    ) || left.trim_end().ends_with(':')
    {
        return Some(Reference);
    }
    None
}

fn link(source: &str, left: Span, right: Span) -> Option<ContextLink> {
    // A blank line separates paragraphs. Do not infer across that boundary.
    let gap = &source[left.end..right.start];
    if gap.matches('\n').count() > 1 {
        return None;
    }
    relation(left.text(source), right.text(source)).map(|reason| ContextLink {
        left,
        right,
        reason,
    })
}

impl<'a> Evidence<'a> {
    /// Expand the outside edges of the selected interval through adjacent
    /// qualifications, corrections and references. No caller labels are used.
    /// Returns None on abstention. Refuses to truncate an expanded interval.
    /// For complete retention use [Self::source] or [Self::context] with no ranges.
    pub fn automatic_context(
        &self,
        max_chars: usize,
    ) -> Result<Option<ContextWindow<'a>>, ContextError> {
        let Some(first) = self.selected().first() else {
            return Ok(None);
        };
        let source = self.source();
        let spans = sentences(source);
        let mut lo = first.index;
        let mut hi = self.selected().last().unwrap().index;
        let mut links = Vec::new();
        while lo > 0 {
            let Some(edge) = link(source, spans[lo - 1], spans[lo]) else {
                break;
            };
            links.push(edge);
            lo -= 1;
        }
        links.reverse();
        while hi + 1 < spans.len() {
            let Some(edge) = link(source, spans[hi], spans[hi + 1]) else {
                break;
            };
            links.push(edge);
            hi += 1;
        }
        let span = Span {
            start: spans[lo].start,
            end: spans[hi].end,
        };
        let text = span.text(source);
        let required_chars = text.chars().count();
        if required_chars > max_chars {
            return Err(ContextError::InsufficientBudget { required_chars });
        }
        Ok(Some(ContextWindow { span, text, links }))
    }
}
