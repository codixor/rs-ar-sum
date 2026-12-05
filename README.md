# rs-ar-sum

Extractive text summarisation in pure Rust, for **Arabic, English, French, Persian and Urdu**.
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
- Language detected per document, one per script, so Arabic-script and Latin-script text can be mixed
- Arabic: Light10-style prefixes, then Snowball. English, French: Snowball. Persian, Urdu: light suffix stemmers
- Bundled stopword lists for all five languages (stopwords-iso, MIT)
- Summary length as a number of sentences, a ratio or a character limit
- No models, no network, no `unsafe`. Works on mobile, wasm and servers. Built with Rust 1.100 (`rust-toolchain.toml`); MSRV 1.85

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

1. **Split.** Sentences end at `. ! ? … ؟ ۔ ۝` (`۔` is the Urdu full stop) and at line breaks. A period does not end a sentence:
   - inside a number (`3.5`);
   - before a non-space character;
   - after an English or French abbreviation (`Dr.`, `Mme.`);
   - after a single capital initial (`J. Smith`).
2. **Analyse.** Normalise (a zero-width non-joiner becomes a space), drop the stopwords of the word's language, then stem.
   For Arabic, strip و (when ≥4 letters remain) and the article (وال/بال/كال/فال/لل/ال) before the Snowball stemmer.
   After stemming, fold ة→ه, ى→ي, ؤ→و, ئ→ي.
3. **Score.** Each sentence is scored by its cosine similarity to the document centroid, or by its TextRank score. With a query, the score is `(1-w)·base + w·cos(sentence, query)`, with default w = 0.6.
   Early sentences get a small lead bonus.
4. **Select.** MMR with λ = 0.7, until the budget is used. Sentences with fewer than 3 content terms are skipped.

The design and the sources behind it are explained in [STUDY.md](STUDY.md).

## Languages

| Language | Status |
|---|---|
| Arabic | supported: Light10 prefixes + Snowball |
| English | supported: Snowball |
| French | supported: Snowball, French abbreviations in the splitter |
| Persian | supported: light stemmer (می/نمی, ها/های, تر/ترین, ان/ات), ZWNJ treated as a word break |
| Urdu | supported: light stemmer (وں/یوں/یں/ات), `۔` ends a sentence |
| Spanish, German, Turkish, Russian … | planned: Snowball stemmers already exist in `rust-stemmers` |

Detection: Urdu needs at least two Urdu-only letters (ٹ ڈ ڑ ں ھ ہ ے). Persian wins when پ چ ژ گ ی ک outnumber
Arabic-only letters. English vs French is decided by stopwords and accented letters. Short texts can be
ambiguous; set `Summarizer { lang: Some(Lang::Urdu), ..Default::default() }` to force a language.

## Licence

Dual-licensed under MIT or Apache-2.0, at your option. Bundled stopword data is MIT; see [NOTICE](NOTICE).
