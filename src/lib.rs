//! Extractive summarisation by sentence ranking, Arabic first, then English.
//!
//! The summary is always made of whole sentences copied from the input, so nothing is rewritten.
//! Text is split into sentences, each sentence becomes a TF-IDF vector over normalised, stopword-free,
//! stemmed terms, sentences are scored (centroid TF-IDF or TextRank, optionally blended with similarity
//! to a query), and the summary is picked with Maximal Marginal Relevance so near-duplicates are skipped.
//! Selected sentences come back in document order with their byte ranges in the original text.
//!
//! ```
//! use rs_ar_sum::{Budget, Summarizer};
//!
//! let text = "الصلاة ركن من أركان الإسلام. تجب الصلاة على كل مسلم بالغ عاقل. \
//!             والصيام ركن آخر يكون في شهر رمضان.";
//! let s = Summarizer::default();
//! let picked = s.summarize(text, Some("ما حكم الصيام؟"), Budget::Sentences(1));
//! assert_eq!(picked[0].text(text), "والصيام ركن آخر يكون في شهر رمضان.");
//! ```

mod lang;
mod normalize;
mod rank;
mod split;
mod stop;

pub use lang::{Lang, detect};
pub use normalize::{fold, normalize};
pub use rank::{Budget, Method, Ranked, Summarizer, terms};
pub use split::{Span, sentences};
