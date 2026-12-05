# rs-ar-sum

Extractive text summarisation in pure Rust, for **Arabic, English, French, Persian and Urdu**.
It returns **verbatim sentences with byte spans**, in document order. A quotation can lose a condition,
correction or attribution when surrounding text is removed. Keep the source available for verification.

- TF-IDF sentence vectors with sublinear tf and smoothed idf
- Centroid scoring (default) or TextRank (PageRank over the sentence-similarity graph)
- Optional **query focus**: the sentences closest to a question are preferred
- **MMR** selection removes exact repeats and penalizes similarity
- Arabic normalisation:
  - diacritics, Quranic marks, tatweel and invisible characters removed
  - alef variants unified
  - Arabic-Indic and Persian digits mapped to 0-9
- Language detected per document, one per script, so Arabic-script and Latin-script text can be mixed
- Arabic article handling, protected cues and Snowball. English and French use Snowball. Persian and Urdu use light suffix stemmers
- One embedded LZ4 stopword pack for all five languages (stopwords-iso, MIT)
- Summary length as a number of sentences, a ratio or a character limit
- No inference service or runtime network access. The library forbids first-party unsafe Rust. Development uses Rust 1.100 with declared MSRV 1.85. Verify your target before deployment.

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

## Retain context

Use `evidence.automatic_context(max_chars)` to expand a ranked selection through nearby
exceptions, conditions, corrections, attributions, definitions, uncertainty and references.
The result gives the original byte span, continuous text and reasons for expansion. No
selection returns `Ok(None)`. A window that would exceed the character limit returns
`InsufficientBudget` with the required size. The selection budget and display budget are separate.

This is a local language heuristic. It can include unrelated neighbors or miss distant
qualifications. When every qualification matters, keep the complete source.
An empty list of reviewed ranges requires the full input, including whitespace. A smaller
budget returns an error. With supplied ranges, the excerpt covers those ranges, all selected
sentences and everything between them. The caller decides which context is essential.

```rust
use rs_ar_sum::{Budget, Summarizer, sentences};
let text = "Visitors may enter. Except on Fridays.";
let evidence = Summarizer::default().evidence(text, Some("visitors"), Budget::Sentences(1)).unwrap();
let window = evidence.automatic_context(100).unwrap().unwrap();
assert_eq!(window.text, text);
assert_eq!(window.links.len(), 1);
assert_eq!(evidence.source(), text);
assert!(evidence.context(&[], 10).is_err());
let required = [sentences(text)[1]];
assert_eq!(evidence.context(&required, 100).unwrap(), text);
```

## Public helpers

| Function | What it does |
|---|---|
| `sentence_spans` | iterates over original byte ranges with bounded scratch space. Use `.take(n)` for a prefix |
| `sentences` | collects all sentence ranges into a vector |
| `normalize` | normalises the text |
| `fold` | applies the letter folds |
| `terms` | returns the content terms the ranker sees |
| `detect` | detects the dominant script |
| `Span::get`, `Ranked::get` | check UTF-8 boundaries and bounds. Use the same source revision |
| `Summarizer::explain` | inspect base score, structure multiplier, query similarity, position bonus, match status and relevance for every source span |
| `try_score`, `try_summarize`, `validate` | return typed configuration or workload errors |

## How it works

1. **Split.** Sentences end at `. ! ? … ؟ ۔ ۝` (`۔` is the Urdu full stop) and hard line breaks. Likely wrapped prose stays together with its original whitespace. A period does not end a sentence:
   - inside a number (`3.5`);
   - before a non-space character;
   - after an English or French abbreviation (`Dr.`, `Mme.`);
   - after a single capital initial (`J. Smith`).
   Digits immediately following ۝ stay with their verse.
2. **Analyse.** Preserve surface forms alongside stems. Keep lexical و in وزارة. Match Arabic stopwords before lossy folding so علي survives. Link selected Arabic and English cues to the following content term. Check selected French, Persian and Urdu qualifiers at sentence level.
3. **Score.** Use a centroid or matrix-free TextRank. Generic summaries favor informative opening prose and downweight isolated headings. With a query, blend lexical similarity and base relevance. Reduce the lead bonus as query weight rises. At weight one the lead bonus vanishes. Scores are relative ranking signals. Never display them as factual confidence.
4. **Select.** Deduplicate exact trimmed spans, then apply cached MMR. Generic summaries prefer three or more content terms. Focused matches can be shorter.

## Behavior changes and limits

- Recompute saved sentence indices when upgrading. Joining likely line wraps can change segmentation. Generic rankings also give more weight to early prose. Use `evidence.automatic_context` explicitly when displaying supporting context. Ordinary summaries keep their selection budget.
- A supplied query with positive weight requires shared topical evidence, its numeric literals and explicit cue anchors. An empty or unmatched query can return no sentences. Pass `None` for a generic summary. Negation scope, dialects, units, pronouns and cross-sentence exceptions remain imperfect.
- Zero budgets return nothing. Ratios must be in 0..=1. Character budgets count Unicode scalar values in the selected spans, excluding separators. Oversize candidates are skipped even for the first choice.
- Use checked methods for untrusted text. The original convenience methods return empty results on errors. Query weight, MMR lambda and damping must be in 0..=1. Lead bonus must be finite and nonnegative. TextRank accepts 1–100 iterations.
- Ranking limits are 4 MiB of document text, 8 KiB of active query, 4,096 bytes per normalized document word, 300,000 input words, 50,000 sentences, 200,000 primary terms and 10 million candidate visits during selection. Set tighter application limits on constrained devices. Standalone tokenization helpers do not enforce ranking limits.
- Ranking stops on the first excess sentence before counting normalized words. If several limits are exceeded, the sentence error can therefore appear first. The iterator borrows the input. Ranking still needs space for accepted spans and analysis. Bound request sizes and concurrency when processing untrusted documents.
- Debug formatting for `Evidence` and `ContextWindow` omits document and excerpt text. Counts and offsets remain visible. Treat the original source, explicit excerpts and extracted terms as sensitive when logging.

## Embedded stopwords

Applications need no data directory, download or worker pool. The library embeds
`stopwords.bin` with `include_bytes!`. The first request for a language decodes
its LZ4 block once and builds a shared table of 16-bit offsets. Subsequent lookups
compare the complete word bytes, including on hash collisions, without allocating
inside the lookup. Language detection can request more than one block.

To edit the dictionary in a source checkout, change **data/stopwords/stopwords.tsv**.
Each UTF-8 row has a language code, one tab and the original entry. Keep the
source spelling, including Persian joiners. Update [NOTICE](NOTICE) when changing
sources. Rebuild and commit the binary alongside the TSV.

```sh
cargo run --locked --release --manifest-path tools/stopwords/Cargo.toml -- build
cargo run --locked --release --manifest-path tools/stopwords/Cargo.toml -- check
cargo run --locked --release --manifest-path tools/stopwords/Cargo.toml -- bench
```

The Rust 1.100 builder reads the TSV through an immutable `rs-mmap` file snapshot,
processes language blocks with Rayon in a fixed output order and compresses them
with `lz4_flex`. It shares the library's normalization rules. Arabic skips lossy
folding so the name علي stays distinct from على. CI compares membership against
the original set algorithm and rejects stale binary data. The published crate
ships the pack and license. The builder, TSV, Rayon and rs-mmap remain in the
source repository, keeping the library compatible with Rust 1.85.

The offline builder accepts regular TSV files up to 1 MiB and checks each
language against the SW01 size limits as keys are added. It verifies the new
pack in memory, writes and syncs a temporary file beside the destination,
then renames it over the old pack. Use a trusted checkout with one writer.
An abrupt process exit can leave an unused temporary file. The rename protects
readers from partial writes. Power-loss durability depends on the filesystem.

The pack is **20,525 bytes**, 29.4% smaller than the five original text files.
See the [measurements](STUDY.md#15-embedded-stopword-dictionary) for lookup
timings, decoded memory and the effect on a linked executable.

## Verify locally

From a Linux source checkout run `bash scripts/security.sh` for formatting, locked checks, Clippy, tests, rustdoc,
package verification, cargo-deny, RustSec audits and both AddressSanitizer fuzz targets.
Install Rust 1.100 with rustfmt and Clippy, nightly Rust, a C++ compiler, cargo-deny,
cargo-audit and cargo-fuzz. Advisory refresh requires network access. The fuzz smoke run
defaults to 30 seconds per target. Set `FUZZ_SECONDS` for a longer bounded campaign.
Run `cargo run --locked --example evaluate -- tests/coverage.tsv` for the bilingual fixtures.

See the [language review and context tests](STUDY.md#13-language-review-and-automatic-context) and [Arabic and English reference results](STUDY.md#14-human-reference-comparison). French, Persian and Urdu have regression tests only. An explicit language helps with short or mixed text.

## CI and releases

Pushes to `main` and pull requests run read-only checks. Linux runs the security
script with a pinned nightly for fuzzing and checks for unused dependencies.
The matrix also tests Rust 1.85 on Linux and Rust 1.100 on Windows and macOS.
Android, iOS and WebAssembly get library compile checks.

Before granting write access, require a pull request and all five Checks jobs
on `main`, block force pushes and deletion, and restrict creation, movement
and deletion of `v*` tags to release administrators. Keep the `cratesio`
environment limited to version tags. Review changes to workflows and release
scripts as carefully as changes to publishing credentials. Repository rules
and environment permissions are configured separately in GitHub.

The repository includes importable GitHub rulesets in `.github/rulesets/`.
An administrator can import `main.json` and `tags.json` under Settings → Rules
→ Rulesets when the corresponding policy is absent. Committing these files
alone does not enable enforcement. The main policy requires a PR with the
five GitHub Actions checks and allows a sole maintainer to merge without a
second reviewer. Update the live required check names when renaming CI jobs.
The tag policy reserves the bypass for repository administrators. Verify
both policies in GitHub and check the environment separately.

To release, merge the Cargo version change into `main`, then push the matching
tag, for example `v0.3.0` for version `0.3.0`. The release workflow requires
the tagged commit to be on `main` and repeats the full checks before using
`CARGO_REGISTRY_TOKEN` from the tag-only `cratesio` environment.
It verifies the published commit and checksums against crates.io and the Cargo
index, then attaches that same archive to the GitHub release. If a run stops
after publication, rerun it on the original tag. A conflicting upload fails.

## Languages

| Language | Status |
|---|---|
| Arabic | article prefixes, protected cues and Snowball |
| English | supported: Snowball |
| French | supported: Snowball, French abbreviations in the splitter |
| Persian | supported: light stemmer (می/نمی, ها/های, تر/ترین, ان/ات), ZWNJ treated as a word break |
| Urdu | supported: light stemmer (وں/یوں/یں/ات), `۔` ends a sentence |
| Spanish, German, Turkish, Russian … | planned: Snowball stemmers already exist in `rust-stemmers` |

Detection: ں, ے or ۓ selects Urdu, as do two weaker Urdu markers. Persian wins when پ چ ژ گ ی ک outnumber
Arabic-only letters. English vs French is decided by stopwords and accented letters. Short texts can be
ambiguous; set `Summarizer { lang: Some(Lang::Urdu), ..Default::default() }` to force a language.

## Licence

Dual-licensed under MIT or Apache-2.0, at your option. Bundled stopword data is MIT; see [NOTICE](NOTICE).
