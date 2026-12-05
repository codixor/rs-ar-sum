# Study notes

This crate was written from scratch. Arabic and English came first (v0.1), then French, Persian and Urdu (v0.2). Before writing it we studied the sources below; for each, this note says what we took, what we did differently, and why.

## 1. arabic-normalize (Abdeldjalil Chougui, MIT)

Article: <https://dev.to/abdeldjalilchougui/arabic-normalize-configurable-arabic-text-normalization-for-search-in-rust-and-python-68m>

It provides configurable Arabic normalisation for search:

- removes tashkeel and tatweel;
- unifies alef forms;
- optional folds: ta marbuta, alef maqsura, hamza seats;
- digit conversion.

What we took:
- **The idea of separate light and aggressive steps.** We normalise lightly before stemming and fold only after it, because folding ة→ه first changes what the Snowball stemmer sees.
- **Quranic annotation marks (U+06D6–U+06ED) and bidi/invisible characters are removed too.** Copied Islamic text often contains them.

Why we did not depend on it: we need fewer than 40 lines of it, and the fold order is specific to our pipeline.

## 2. rust-stemmers 1.2 (MIT, Snowball port)

Docs: <https://docs.rs/rust-stemmers/1.2.0/rust_stemmers/>

It has 18 algorithms, including Arabic, English, French, German, Spanish, Russian and Turkish. It is pure Rust, small, and has no dependencies we did not already accept.

Finding: the Snowball Arabic stemmer does **not** strip the conjunction و, so «والصيام» and «الصيام» map to different stems. We add Light10-style prefix stripping first:
- و is stripped when ≥3 letters remain;
- then one article form is stripped when ≥2 letters remain.

With that, both words map to `صيام`. A test covers this.

This crate is also how more languages get added: each new language needs a `Lang` variant, a stopword file and a Snowball algorithm.

## 3. tfidf-summarizer.rs (Shubham Panchal, Apache-2.0)

Repo: <https://github.com/shubham0204/tfidf-summarizer.rs>

It is a TF-IDF extractive summariser in Rust: it splits with punkt, scores each sentence by summed TF-IDF, and returns the top sentences.

| Area | tfidf-summarizer.rs | rs-ar-sum |
|---|---|---|
| Languages | English only (punkt model, 127 stopwords) | Arabic + English, script-aware, no model files |
| IDF | per sentence | smoothed `ln((1+n)/(1+df))+1`, so terms present in every sentence still count |
| TF | raw | sublinear `1+ln(tf)`, so repeated words cannot dominate |
| Score | sum of term weights, which favours long sentences | cosine to the centroid or TextRank, which is length-normalised |
| Output | sentence strings, ordered by score | `Ranked{index, span, score}` in document order, with byte spans into the source |
| Redundancy | none | MMR |
| Query focus | none | blended cosine to the query |

No code was copied. The comparison only shaped our design.

## 4. Research references

- **Light10.** Larkey, Ballesteros & Connell, *Improving stemming for Arabic information retrieval*, SIGIR 2002. Light prefix/suffix stripping beats root extraction for retrieval.
- **TextRank.** Mihalcea & Tarau, *TextRank: Bringing Order into Texts*, EMNLP 2004.
- **Centroid summarisation.** Radev et al., *Centroid-based summarization of multiple documents*, 2004.
- **MMR.** Carbonell & Goldstein, *The use of MMR, diversity-based reranking for reordering documents and producing summaries*, SIGIR 1998.

## 5. Evaluation data (not bundled)

- **EASC.** Essex Arabic Summaries Corpus: 153 articles with human extractive summaries. This is the right fit for evaluating an extractive Arabic system.
- **XL-Sum** (Arabic and English). It is CC-BY-NC-SA and abstractive, so we use it for evaluation only and never redistribute it.
- `BounharAbdelaziz/Arabic-Synthetic-Summarization-Dataset-Filtered` is synthetic and abstractive. We reviewed it and did not use it.
- RaghadAlshaikh/Automatic-Arabic-Text-Summarizer has **no licence**, so it was not ported. This crate is an independent implementation.

## 6. More languages (v0.2)

- **French.** Snowball French from rust-stemmers, stopwords-iso fr, and French abbreviations (Mme., cf., env.) in the splitter.
  «prières» and «prière» both stem to `prier`.
- **Persian.** There is no Snowball stemmer, so we use a light one in the spirit of Light10:
  - the verb prefixes می/نمی are removed;
  - one suffix is removed from ترین, های, ها, تر, and ان/ات (the last two only when 4 letters remain, so «انسان» stays whole).

  Persian joins word parts with a zero-width non-joiner (کتاب‌ها), which we treat as a word break. ی/ک are already unified with Arabic.
- **Urdu.** Light stemmer for the oblique and plural forms وں, یوں, یں and ات. `۔` ends a sentence. Urdu-only letters (ٹ ڈ ڑ ں ھ ہ ے) identify the language.
- **One language per script.** Each document gets one Arabic-script language and one Latin-script language, detected automatically or forced with `Summarizer::lang`.
  Words are routed by script, so a Persian text quoting Arabic is handled with Persian rules (a known limitation).
- **Arabic change.** و is now stripped only when at least 4 letters remain (Light10 uses 3). Words such as «واجب», whose root begins with و, now stay whole. Found through a Persian test, where «واجب» lost its و.
- Possible later improvements: a stronger Persian stemmer (for example, a port of the PerStem rules, if the licence allows) and an Urdu lemma list.

## 7. Next steps

1. Add an `eval` example that computes ROUGE-1/2/L on EASC (Arabic) and on French/Urdu/Persian test sets that we are allowed to use.
2. Add Spanish, German and Turkish (Snowball + stopwords-iso, no new code).
3. Measure each step's contribution: the prefix stripping, MMR and the lead bonus.
