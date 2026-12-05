# Study notes

This crate was written from scratch. Before writing it we studied the sources below; for each, this note says what we took, what we did differently, and why.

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

## 6. Next steps

1. Add an `eval` example that computes ROUGE-1/2/L on EASC.
2. Add French, then Urdu and Persian.
3. Measure each step's contribution: the prefix stripping, MMR and the lead bonus.
