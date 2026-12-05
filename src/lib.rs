//! Extractive summarisation by sentence ranking for Arabic, English, French, Persian and Urdu.
//!
//! The summary is always made of whole sentences copied from the input, so nothing is rewritten.
//! Text is split into sentences, each sentence becomes a TF-IDF vector over normalised, stopword-free,
//! stemmed terms, sentences are scored (centroid TF-IDF or TextRank, optionally blended with similarity
//! to a query). Selection removes exact duplicates and penalizes similar passages using MMR.
//! Selected sentences come back in document order with their byte ranges in the original text.
//!
//! Languages are detected per document: one for Arabic-script words (Arabic, Persian, Urdu) and one
//! for Latin-script words (English, French). Set [`Summarizer::lang`] to force one.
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

#![forbid(unsafe_code)]

mod analyze;
mod context;
mod evidence;
mod graph;
mod lang;
mod light;
mod normalize;
mod rank;
mod split;
mod stop;
mod stop_pack;

pub use analyze::terms;
pub use context::{ContextLink, ContextReason, ContextWindow};
pub use evidence::{ContextError, Evidence};
pub use lang::{Lang, detect, detect_arabic_script, detect_latin};
pub use normalize::{fold, normalize};
pub use rank::{Budget, Method, RankError, Ranked, SentenceScore, Summarizer};
pub use split::{Span, sentence_spans, sentences};
