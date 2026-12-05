# rs-ar-sum

Extractive text summarisation in pure Rust, built for **Arabic first, then English**, with more languages planned.
It returns **verbatim sentences with byte spans**, in document order. Nothing is rewritten, so the summary
can never invent text. This matters for religious and legal sources.

- TF-IDF sentence vectors with sublinear tf and smoothed idf
- Centroid scoring (default) or TextRank (PageRank over the sentence-similarity graph)
- Optional **query focus**: the sentences closest to a question are preferred
- **MMR** selection, which skips near-duplicate sentences
- Arabic normalisation:
  - diacritics, Quranic marks, tatweel and invisible characters removed
  - alef variants unified
  - Arabic-Indic and Persian digits mapped to 0-9
- Light10-style prefix stripping, then the Snowball stemmer per word, by script (Arabic and English text can be mixed)
- Bundled stopword lists for Arabic and English (stopwords-iso, MIT)
- Summary length as a number of sentences, a ratio or a character limit
- No models, no network, no `unsafe`. Works on mobile, wasm and servers

## Usage

```rust
use rs_ar_sum::{Budget, Summarizer};

let text = "الصلاة ركن من أركان الإسلام. والصيام ركن آخر يكون في شهر رمضان. والزكاة حق المال.";
let s = Summarizer::default();

// generic summary
for r in s.summarize(text, None, Budget::Sentences(2)) {
    println!("{} {}", r.index, r.text(text));
}

// focused on a question
let best = s.summarize(text, Some("ما حكم الصيام؟"), Budget::Sentences(1));
assert!(best[0].text(text).contains("الصيام"));
```

TextRank:

```rust
use rs_ar_sum::{Method, Summarizer};
let s = Summarizer { method: Method::TextRank { damping: 0.85, iterations: 30 }, ..Default::default() };
```

Other public helpers:

| Function | What it does |
|---|---|
| `sentences` | splits text into sentences |
| `normalize` | normalises the text |
| `fold` | applies the letter folds |
| `terms` | returns the content terms the ranker sees |
| `detect` | detects the dominant script |

## How it works

1. **Split.** Sentences end at `. ! ? … ؟ ۔ ۝` and at line breaks. A period does not end a sentence:
   - inside a number (`3.5`);
   - before a non-space character;
   - after an abbreviation (`Dr.`);
   - after a single capital initial (`J. Smith`).
2. **Analyse.** Normalise, then drop stopwords. Strip و and the article (وال/بال/كال/فال/لل/ال), then stem with Snowball.
   After stemming, fold ة→ه, ى→ي, ؤ→و, ئ→ي.
3. **Score.** Each sentence is scored by its cosine similarity to the document centroid, or by its TextRank score. With a query, the score is `(1-w)·base + w·cos(sentence, query)`, with default w = 0.6.
   Early sentences get a small lead bonus.
4. **Select.** MMR with λ = 0.7, until the budget is used. Sentences with fewer than 3 content terms are skipped.

The design and the sources behind it are explained in [STUDY.md](STUDY.md).

## Languages

| Language | Status |
|---|---|
| Arabic | supported |
| English | supported |
| French, Spanish, German, Turkish, Russian … | planned. Snowball stemmers already exist in `rust-stemmers`; stopword lists come from stopwords-iso |
| Urdu, Persian | planned. Same script as Arabic; needs per-language stopwords and a language switch |

## Licence

Dual-licensed under MIT or Apache-2.0, at your option. Bundled stopword data is MIT; see [NOTICE](NOTICE).
