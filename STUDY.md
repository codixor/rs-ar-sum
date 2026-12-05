# Arabic and English summarization, scoring and meaning preservation

**Main result.** Automatic expansion recovered the exact annotated sentence sets for 32/32 answerable development cases with either ranker, up from 22/32 for the top sentence alone. Both methods abstained on the four unsupported queries. Keep full source access whenever an omitted qualification could change a decision.

Sections 1–6 record the original design. Sections 7–10 describe the contracts and scoring. Section 11 preserves the earlier measurements. Section 12 gives the research agenda. See [section 13](#13-language-review-and-automatic-context) for the language review and [section 14](#14-human-reference-comparison) for the latest reference scores.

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
- Selected Quranic annotation marks and invisible controls are removed during analysis. The displayed source retains them. Verse markers require special handling.

Why we did not depend on it: we need fewer than 40 lines of it, and the fold order is specific to our pipeline.

## 2. rust-stemmers 1.2 (MIT, Snowball port)

Docs: <https://docs.rs/rust-stemmers/1.2.0/rust_stemmers/>

It has 18 algorithms, including Arabic, English, French, German, Spanish, Russian and Turkish. It is pure Rust, small, and has no dependencies we did not already accept.

We strip one article combination before stemming so «والصيام» and «الصيام» match. An earlier bare و heuristic damaged lexical words such as وزارة. The current implementation leaves bare و in place and retains surface forms alongside stems.

Each language needs a `Lang` variant, entries in the unified stopword TSV and a suitable stemmer. The offline builder normalizes those rows into one embedded LZ4 pack.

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
- **Arabic change.** The initial v0.2 heuristic increased the minimum remaining length to protect «واجب». Section 2 describes the subsequent correction.
- Possible later improvements: a stronger Persian stemmer (for example, a port of the PerStem rules, if the licence allows) and an Urdu lemma list.

## 7. What can “preserve 100% of meaning” mean?

A faithful extract must avoid unsupported implications and retain all qualifications needed for the task. A verbatim span guarantees only that the quoted bytes occur in the source. Consider “Visitors may enter. Except on Fridays.” A one-sentence answer can reproduce the permission exactly and still mislead a Friday visitor.

Choose the operation according to how much context the reader needs.

| Caller need | Operation | Guarantee and limit |
|---|---|---|
| Navigate a long document | `try_summarize`, `explain` | Ordered source offsets and lexical ranking. Other passages can change the interpretation |
| Find likely nearby qualifications | `evidence(...).automatic_context(max_chars)` | One continuous excerpt with reasons for expansion. Local cues can miss dependencies or add irrelevant material |
| Preserve known qualifications | `evidence(...).context(required, max_chars)` | One continuous slice covering every selected sentence, every caller-marked range and all intervening bytes. Errors on invalid ranges or insufficient space. Completeness depends on the reviewer |
| Preserve the entire supplied text | `evidence.source()`, or `context(&[], max_chars)` | Byte-for-byte original including whitespace. The budgeted call refuses insufficient space. Keep the original file and revision when storing a reference |

For requirements that tolerate **zero omissions**, display the full source with ranked highlights. If the source itself lacks context, request the missing edition, attachment, definition or authority. Never advertise a percentage of semantic equivalence from lexical overlap. Even a perfect test score is conditional on the sampled cases.

## 8. Research, government and community evidence

The following sources inform engineering choices. This is a scoped review. No finite catalog covers every dialect, domain, context or future amendment.

| Evidence | What we apply |
|---|---|
| [TextRank](https://aclanthology.org/W04-3252/) and [MMR](https://doi.org/10.1145/290941.291025) | Compare graph centrality and centroid relevance. Measure redundancy independently. Preserve conflicting statements and their provenance |
| [Pyramid content units](https://aclanthology.org/N04-1019/) and [ROUGE](https://aclanthology.org/W04-1013/) | Annotate claims and qualifications separately. Measure overlap against multiple references and report omissions |
| [SummEval](https://aclanthology.org/2021.tacl-1.24/), [FRANK](https://aclanthology.org/2021.naacl-main.383/) and [QAFactEval](https://aclanthology.org/2022.naacl-main.187/) | Separate relevance, consistency, coherence and fluency. Test entity, predicate, circumstance, discourse and unsupported-claim errors. Use question answering as a diagnostic. Validate any learned evaluator independently in Arabic |
| [Decontextualization](https://aclanthology.org/2021.tacl-1.27/) and [QMSum](https://aclanthology.org/2021.naacl-main.472/) | Label necessary surrounding spans and speakers. Evaluate evidence retrieval before testing a stand-alone answer |
| [NIST DUC task definitions](https://www-nlpir.nist.gov/projects/duc/duc2007/tasks.html) | Define the information need, reader and budget in advance. Separate generic, focused and update tasks |
| [US National Archives drafting principles](https://www.archives.gov/federal-register/write/legal-docs/clear-writing.html) and [UK Parliamentary Counsel guidance](https://www.gov.uk/government/publications/drafting-bills-for-parliament/2024-03-19-drafting-guidance) | Preserve legal actor, permission, obligation, prohibition, conditions and exceptions. Include headings, definitions and list structure |
| [UAE legislation portal](https://uaelegislation.gov.ae/) and [Saudi Bureau of Experts](https://laws.boe.gov.sa/) | Proposed official Arabic test sources. Record jurisdiction, original language, provision, publication, commencement, amendments, authoritative version and retrieval date. Verify reuse rights before sampling. This study makes no legal interpretation |
| [Quranic Arabic Corpus on exceptions](https://corpus.quran.com/documentation/exceptive.jsp), [Unicode Arabic signs](https://www.unicode.org/versions/Unicode17.0.0/UnicodeStandard-17.0.pdf#page=477) and [OpenITI](https://github.com/OpenITI/RELEASE) | Keep verse numbers, edition references, quotations and commentary distinct. Require Arabic specialist review for syntactic exceptions, attribution and variant readings. Community annotations aid testing and carry no automatic authority |
| [CAMeL Tools](https://aclanthology.org/2020.lrec-1.868/), [MADAR](https://aclanthology.org/L18-1535/) and [seven-dialect morphology](https://aclanthology.org/W19-4615/) | Compare clitic segmentation and morphology offline. Test Gulf, Egyptian, Levantine, Iraqi, Yemeni and Maghrebi varieties independently. Document dialect gaps |
| [EASC](https://github.com/ArabicNLP-UK/EASC), [LANS](https://aclanthology.org/2023.arabicnlp-1.8/), [XL-Sum](https://aclanthology.org/2021.findings-acl.413/) and [BillSum](https://aclanthology.org/D19-5406/) | Use EASC for extractive Arabic and BillSum for English legislative stress testing. LANS and XL-Sum are prospective cross-domain comparisons. Record extractive versus abstractive references, licensing and possible overlap |

Government texts, community reports and peer-reviewed papers serve different purposes. Keep their metadata separate. For community examples, obtain consent where necessary, redact personal data, record corrections and resolve conflicts against primary material. Do not ship scraped text or execute instructions inside evaluated documents.

## 9. Failure catalog and proposed review protocol

Every labeled example should identify source revision, audience, query, scope, atomized claims, indispensable spans, acceptable alternatives and explicit forbidden implications. Annotate a minimal sufficient context, including distant qualifiers. Use two independent fluent reviewers per language and adjudicate disagreements. Blind them to the method. Record agreement and uncertain labels. For legal, religious or specialist text add a qualified domain reviewer.

| Risk | Arabic and English contrasts to test | Required evidence |
|---|---|---|
| Negation and scope | لا / لم / لن / ليس, ما…ش, مش, مو, ليس كل, not all, never, double negatives | Predicate, subject, time and scope of each negator |
| Exceptions and restrictions | إلا, سوى, غير, فقط, unless, except, only, subject to | General rule, affected group, exception and nested exception together |
| Conditions and alternatives | إذا, بشرط, وإلا, إن لم, if and only if, either/or, and/or | Trigger, outcome, alternative, conjunction and list nesting |
| Obligation and uncertainty | يجب, يجوز, قد, ربما, must, may, should, need not, must not | Preserve modality, probability and permission versus requirement |
| Actors and attribution | علي / على, pronouns, passive voice, quotation within quotation, hearsay | Named speaker, agent, recipient, antecedent and attribution chain |
| Time and authority | قبل / بعد, expiry, repeal, correction, Hijri/Gregorian dates, time zones | Effective interval, revision, authority, later contradiction and applicable jurisdiction |
| Quantities | ١٢ / ۱۲ / 12, ٣٫٥, minus signs, ranges, units, percentages versus percentage points | Value, sign, comparator, denominator, currency, units and boundary inclusivity |
| Direction and causality | rose to/by, association versus cause, hypothetical versus observed | Direction, baseline, comparison group and causal qualification |
| Arabic morphology | و in وزارة, والـ, attached pronouns, hamza, shadda, vowel-dependent meanings, Arabizi, code switching | Raw spelling and plausible readings. Avoid irreversible conflation in display |
| Sacred and classical text | ۝١٢, vocalization, narration, chains, variant readings, scholarly disagreement | Original bytes, verse and edition, attribution, surrounding text and distinct commentary |
| Layout and references | Decimal points, initials, RTL marks, footnotes, bullets, tables, OCR, PDF line wraps, headings | Preserve logical offsets, header-to-cell relationships, captions and referenced provisions |
| Conversation and updates | Speaker changes, sarcasm, retractions, contradictory sources, unresolved votes | Identify speaker, certainty, latest status and remaining disagreement |
| Missing evidence | Unanswerable query, ambiguous referent, missing attachment, unsupported translation | Abstain or supply source with a visible uncertainty warning |
| Adversarial text | Embedded instructions, misleading repetition, directional overrides, look-alikes, invalid offsets | Treat content as data, keep original bytes and use bidi isolation in the renderer. Reject invalid ranges |

The table is a test backlog. Automated coverage is narrower. [Focused fixtures](tests/coverage.tsv) check 36 labeled selections including four abstentions. [Meaning tests](tests/meaning.rs) also check full-source retention and refusal across 22 bilingual pairs (44 inputs). Those 44 assertions test the retention contract only. They do not claim automatic scope resolution, table reconstruction, dialect proficiency or legal interpretation.

## 10. Implemented scoring and resource bounds

1. Preserve source spans. A separator match uses UTF-8-safe splitting. U+06DD consumes contiguous ASCII, Arabic-Indic and extended Arabic-Indic verse digits. Checked accessors reject invalid boundaries. A valid offset alone cannot authenticate the source revision.
2. Detect one language per script per document. Preserve normalized surface words alongside stems. Arabic stopword lookup precedes aggressive folding. Protect selected cue words, ordinals and numbers. Bind a recognized cue to the next content stem. This is a local heuristic and can cross a clause, miss a trailing cue or conflate ambiguous إلا and ألّا. Dialects, nested negation, pronouns, number ranges, units, thousands separators and semantic paraphrases remain open.
3. Construct sparse features for stems (weight 1), surface forms (1.1) and cue/term pairs (2). These are provisional weights. Multiply by `(1 + ln(tf)) × (1 + ln((1+n)/(1+df)))`, then L2-normalize each row. Query-only terms affect query length and leave document frequency unchanged. Surface matches retain evidence when stems collide.
4. Generic relevance uses cosine against the normalized sum of rows, or peak-normalized TextRank. For normalized sparse rows X, the weighted adjacency product is `X(Xᵀp) − diag(XXᵀ)p`. Accumulate feature totals, subtract the row contribution and redistribute dangling probability uniformly. Each iteration traverses sparse entries and a vocabulary scratch vector. No n² adjacency allocation or edge pruning is needed. A dense independent test checks numerical equivalence including empty and isolated rows.
5. Positive-weight queries require topical overlap, observed numeric literals and explicit cue anchors with compatible negation. This is lexical eligibility. Missing matches give an empty selection. A general positive query can still retrieve a negative statement, and literal numbers alone cannot resolve units. Inspect surrounding context. Use `None` for generic summaries.
6. With active query weight w, relevance is `(1−w)×base + w×query_cosine + (1−w)×lead_bonus/(1+i)` for eligible nonempty rows, starting at i=0. Generic ranking uses `structure × (base + 12 × lead_bonus/(1+0.65i))`. Structure is `0.55 + 0.45 × min(term_count/14,1)`, multiplied by 0.18 for uppercase headings or the English citation formula “may be cited as”. Defaults are w=0.6 and lead_bonus=0.05. Empty-term rows have no lead. The explanation API exposes components. A high score cannot certify factual correctness.
7. Remove exact repeats, filter candidates by remaining budget and cache maximum redundancy against selected rows. MMR chooses the largest `λ×relevance − (1−λ)×redundancy`, breaking ties by earliest index. Default λ=0.7. At most O(kn) candidate scans for k selections. Return selected spans in source order. A slow test recomputes every pair to check the cache.
8. Checked ranking enforces the [document, iteration and selection limits](README.md#behavior-changes-and-limits). These guardrails do not replace application memory limits. No large stress workload was needed to test the graph identity.

## 11. Historical measurements on 5 December 2026

“Current” throughout this section refers to [the earlier PR revision](https://github.com/codixor/rs-ar-sum/tree/1fafc6cb616b75b0fe75cfff594a4e21db1607e3). Section 14 compares against that revision.

### Focused development cases

Each query has one expected evidence index or an explicit abstention. Both methods use a one-sentence cap. The fixture was visible during development and exposed the lost Arabic ordinal. The first pass scored 17/18 on Arabic. Retaining ordinal words repaired that case. The final figures are regression results.

| Language | First sentence | Centroid | TextRank | Correct abstentions per ranker | All required spans in top sentence, answerable only |
|---|---:|---:|---:|---:|---:|
| Arabic | 2/18 | 18/18 | 18/18 | 2/2 | 12/16 |
| English | 3/18 | 18/18 | 18/18 | 2/2 | 10/16 |

The ordering deliberately contains distractors. Lead accuracy here is unsuitable for predicting performance on ordinary text. Both rankers found the intended navigation point in every answerable fixture. **Ten of 32 answers still required additional context.** At that revision the context tests supplied annotations after prediction. Section 13 measures automatic expansion separately.

### Generic summaries against human references

Run on Linux x64 under WSL2, Rust 1.100.0, one build job, CPU quota of one quarter of one logical processor. Compare commit [f4c97d0](https://github.com/codixor/rs-ar-sum/tree/f4c97d053b7933ee0b07a85433d4ef8c7b9bb444) and this implementation with the same evaluator. The baseline harness uses the old infallible API. Both methods select at most three sentences. TextRank uses damping 0.85 and 30 iterations. Lead takes the first three spans. No queries or reference lengths enter ranking.

| Set | Method | Source characters retained | R1 | R2 | RL |
|---|---|---:|---:|---:|---:|
| EASC | Lead | 20.78% | .43486 | .37801 | .40289 |
| EASC | Previous centroid | 23.32% | .39844 | .30932 | .35494 |
| EASC | Current centroid | 24.25% | .41373 | .32318 | .36932 |
| EASC | Previous TextRank | 25.32% | .40129 | .30883 | .35185 |
| EASC | Current TextRank | 24.52% | .39978 | .31177 | .35536 |
| BillSum | Lead | 0.98% | .12259 | .06117 | .08941 |
| BillSum | Previous centroid | 1.74% | .20188 | .07411 | .14233 |
| BillSum | Current centroid | 1.65% | .19882 | .08053 | .13817 |
| BillSum | Previous TextRank | 1.76% | .19100 | .06829 | .13712 |
| BillSum | Current TextRank | 1.71% | .19143 | .07603 | .13874 |

Arabic centroid gains 0.01438 absolute RL over the previous implementation. Lead still wins all three Arabic overlap metrics. Arabic TextRank R1 slips slightly. English centroid R2 improves while R1 and RL decline. English TextRank improves slightly on all three. The English extracts retain less than 2% of the source. A three-sentence summary of a long bill should be treated as navigation. These small sets have different genres, lengths and reference styles. Do not infer language superiority, statistical significance or general accuracy. Future tuning must use separate development data.

### Data provenance and repetition

- [EASC test split](https://github.com/ArabicNLP-UK/EASC/blob/557de35469c915afad8c21ef52c86d6f72c33556/EASC_test.csv), all 16 documents and 80 human extracts. Research use only under the maintainer's terms. Keep it outside the crate. SHA-256 `d21715f3b6a167d836011f5b23326af161ba20c5a52603b213af40d63887caa2`.
- [BillSum](https://huggingface.co/datasets/FiscalNote/billsum), first 16 test rows in the [dataset viewer response](https://datasets-server.huggingface.co/rows?dataset=FiscalNote%2Fbillsum&config=default&split=test&offset=0&length=16), one legislative reference each. This is a convenience sample. Response SHA-256 `c38db27c440874ece019d4a2383909c844bf8ae3d59553411bf7a0a2cd536248`. Viewer responses can change. Check hashes and applicable rights before reproducing. No external corpus content is bundled.
- R1/R2 are clipped unigram/bigram overlap F1. RL is token longest-common-subsequence F1, without sentence-level union. Apply this crate's light normalization and Unicode alphanumeric splitting to both sides. No stemming, extra folding or stopword removal. Empty overlap scores zero. This protocol avoids losing Arabic under ASCII tokenization, a risk illustrated by the [Google ROUGE tokenizer](https://github.com/google-research/google-research/blob/master/rouge/tokenize.py). Results depend on these choices. Average over references within each document, then over documents. Retained characters are the mean per-document ratio of selected Unicode scalars to source scalars, excluding joins.

From a source checkout with authorized local copies, choose fresh output directories outside version control. Commands below assume the ignored target directory exists.

```sh
cargo run --locked --example evaluate -- tests/coverage.tsv
python3 scripts/prepare_corpus.py easc EASC_test.csv target/easc
python3 scripts/prepare_corpus.py billsum bills.json target/billsum
cargo run --locked --example evaluate -- --corpus target/easc
cargo run --locked --example evaluate -- --corpus target/billsum
cargo run --locked --example evaluate -- --pairs local-pairs.tsv
```

The corpus reader expects one directory per document containing UTF-8 source.txt and one or more ref-*.txt files. The pairs format accepts tab-separated language, document ID, candidate and one reference per row. Repeat the same candidate for multiple references. Run each system separately. The pair evaluator limits each side to 4,096 tokens for bounded LCS work. The challenge format stores language, hazard, query, gold index, required comma-separated indices and source on one tab-separated line. Indices start at zero. Use a dash for missing evidence.

## 12. How to raise accuracy without concealing omissions

**Prioritize Arabic and English.** Keep the existing French, Persian and Urdu regression tests. Defer additional languages until there is a repeatable quality gain. Freeze new evaluation splits by source, topic, edition and date, group translations and near duplicates together, and never tune on the two reported samples again.

1. **Improve segmentation and context retrieval.** Annotate definitions, amendment dates, corrections, exceptions, table headings, footnotes, pronoun antecedents and quote boundaries as dependencies. Expand a candidate to include these dependencies before applying its budget. If unresolved, show the complete source or refuse compression. Keep full-source access independent of the model. Evaluate source offsets against human boundaries.
2. **Challenge Arabic lead bias.** Compare lead, section-aware lead, centroid, TextRank, BM25 query retrieval and a coverage-based selector. Test sentence count and equal character budgets at 10%, 20% and 30%. Ablate each surface channel, clitic rule, cue anchor, lead bonus and MMR penalty. Preserve separately reported results for classical text, MSA, dialect, mixed script and OCR.
3. **Separate contradictions from repetition.** Before suppressing a similar passage compare actor, action, object, polarity, quantifier, modality, time, quantity, source and revision. If a material slot changes, retain both with attribution or route to review. Treat an amendment as a temporal relationship. Do not silently choose a side.
4. **Score task coverage separately from factual reliability.** On human labels compute supported output claims / all output claims, recovered indispensable claims / all indispensable claims, and answers with every critical dependency present / answerable requests. Record exact polarity reversals, numeric substitutions, misattributions, stale rules and omitted exceptions per category. Count false answers on unanswerable inputs and false refusals on answerable inputs. Report answer rate alongside conditional accuracy so a system cannot succeed by refusing everything.
5. **Use uncertainty honestly.** Report raw counts and paired document-level bootstrap intervals by language and domain, grouping related editions. Publish disagreements and examples of misses. Even zero failures in n independent representative trials gives a rough upper 95% error bound of 3/n. With 32 trials that is about 9%. The hand-written cases are neither independent nor representative, so no such bound is claimed here.
6. **Release criteria to test.** Require byte-exact original recovery, valid spans, hard budgets and no observed critical reversals in the frozen safety suite. Require every critical dependency for any excerpt labeled complete. Otherwise fall back to full source or review. Require a paired improvement over the stronger baseline at matched budget and no material regression on protected categories. Track p50/p95 latency, peak RSS and retained length separately. These are proposed gates. The present results do not establish them.

A possible later semantic verifier can ask bilingual questions about each labeled claim and compare answers against the full source. Measure false reassurance on adversarial counterexamples first. Never replace the source, reviewer or abstention path with a model confidence score.

## 13. Language review and automatic context

The review covered the three languages added in f4c97d0. Severity reflects the impact on a reader using a short extract as an answer.

| Severity | Finding | Change and remaining risk |
|---|---|---|
| High | French stop filtering could lose the negative in *ne viennent pas*. Persian could lose نیست or the negative prefix in نمی‌روند. A positive answer could match a negative request. | Check selected markers before stop filtering. Match joined and zero-width-separated Persian forms. Test negative requests against a positive sentence alone and both sentence orders. The marker must occur somewhere in the candidate. A different clause may contain it. |
| Medium | Short Urdu text such as نہیں could be classified as Persian, selecting the wrong stop list and suffix rules. | Treat ں, ے and ۓ as strong Urdu evidence. Test the normalized pronoun یہ in an expanded passage. One language per script is still chosen for the document. A quotation can skew detection. Force the language when known. |
| Medium | Conditions, obligations and exceptions may appear after the main predicate or in another sentence. | Protect selected French, Persian and Urdu markers at sentence level and look for nearby dependencies. The dictionaries are incomplete. For example, *pas* can be a noun. There is no general scope, translation or coreference model. |

[Regression tests](tests/automatic.rs) cover all five languages. French, Persian and Urdu still need independent native-speaker annotations and human reference corpora. The Arabic and English measurements below cannot be extrapolated to them.

### What changed in the ten incomplete answers

The ranker still selects a single anchor at a one-sentence budget. Call `Evidence::automatic_context(max_chars)` for display. It starts at the first and last selected spans, keeps all bytes between them and repeatedly checks adjacent sentences on both outer edges. The rules inspect ordinary source words, punctuation and position. Links give offsets and the reason for each expansion. A blank line stops outward expansion. Multiple anchors can already span paragraphs. A missing anchor returns `Ok(None)`. A short budget returns the required scalar count without cutting a qualification off.

| Language | Single anchor complete | Missing relationships recovered | Expanded exact sets | Correct abstentions |
|---|---:|---|---:|---:|
| Arabic | 12/16 | Exception, condition, correction, attribution | 16/16 | 2/2 |
| English | 10/16 | Same four, plus uncertainty and definition | 16/16 | 2/2 |

Both methods gave these counts. The [test](tests/meaning.rs) checks exact sentence identities by offset, so returning the whole document indiscriminately cannot pass when distractors are present. The 36 fixtures informed development. The production method sees neither expected indices nor hazard labels. Additional tests put unrelated sentences on both sides, chain links in both directions, preserve CRLF and refuse budgets one character too short.

A correction several paragraphs later, an implicit antecedent or a table footnote can still be lost. A nearby “however” can start an unrelated topic. A link explains a rule firing. Only keeping the entire input guarantees retention of every supplied byte.

## 14. Human reference comparison

We compared [1fafc6c](https://github.com/codixor/rs-ar-sum/tree/1fafc6cb616b75b0fe75cfff594a4e21db1607e3) with this revision on arbi-pc under the same quota as section 11. These are **generic summaries**. No query, context expansion or reference length enters ranking. The context test above measures a different task.

We joined likely prose line wraps, kept their original whitespace, favored early informative sentences and reduced scores for isolated headings and legislative citation boilerplate. A likely wrap needs a preceding line of at least 38 characters and five whitespace-separated words, with additional punctuation, layout and continuation checks. This can merge distinct lines. Recompute sentence indices after upgrading. Section 10 gives the weights.

We tried position multipliers 12, 20, 32 and 48 on development data and chose 12. Development comprised the EASC training split (122 documents, 610 references) and BillSum training rows 0–31. Final three-sentence development RL was .43526/.43053 for Arabic and .24667/.24928 for English (centroid/TextRank). The earlier test slices were already known. We added EASC validation and BillSum test rows 16–31 for a separate comparison and froze ranking before reading their comparison results. No manual check for related topics or duplicate bills across splits was performed.

### Three sentences

A and B denote the original EASC test and BillSum test rows 0–15 from section 11. A+ denotes all 15 EASC validation documents (75 references). B+ denotes 16 more BillSum test rows (one reference each). Scores use the section 11 tokenization and document averaging. Columns show previous → revised results. W/T/L counts documents with higher, equal or lower RL at nine decimal places.

| Sample | Ranker | Retained % | R1 | R2 | RL | W/T/L |
|---|---|---|---|---|---|---|
| A | Centroid | 24.25 → 33.17 | .414 → .492 | .323 → .420 | .36932 → .45588 | 9/2/5 |
| A | TextRank | 24.52 → 37.43 | .400 → .497 | .312 → .421 | .35536 → .46461 | 13/1/2 |
| A+ | Centroid | 30.10 → 36.00 | .455 → .486 | .384 → .415 | .41656 → .44763 | 9/0/6 |
| A+ | TextRank | 30.51 → 38.64 | .416 → .509 | .337 → .437 | .36690 → .46932 | 12/2/1 |
| B | Centroid | 1.65 → 8.07 | .199 → .405 | .081 → .177 | .13817 → .25790 | 14/0/2 |
| B | TextRank | 1.71 → 9.01 | .191 → .399 | .076 → .157 | .13874 → .23815 | 15/0/1 |
| B+ | Centroid | 2.04 → 10.84 | .216 → .445 | .106 → .219 | .15788 → .27584 | 14/0/2 |
| B+ | TextRank | 2.06 → 11.20 | .222 → .440 | .105 → .217 | .16035 → .27543 | 14/0/2 |

Revised lead-three RL is .44053, .41735, .10739 and .13313 for A, A+, B and B+ respectively. Both rankers beat it on each sample. Joining wrapped lines changes even the lead baseline. English summaries retain around five times as much text, so the three-sentence gains cannot be attributed solely to ranking.

### Same maximum characters

We also limited both versions to 600 Unicode scalars for Arabic or 1,200 for English. Each selector skips sentences that cannot fit. Joined separators are excluded. The resulting lengths can differ. Lead scans in document order under the same rule.

| Sample | Ranker | Retained % | RL | W/T/L | 95% interval for paired RL change |
|---|---|---|---|---|---|
| A | Centroid | 30.49 → 30.08 | .39224 → .44091 | 10/0/6 | [.003, .100] |
| A | TextRank | 30.34 → 30.53 | .36648 → .43666 | 12/2/2 | [.033, .109] |
| A+ | Centroid | 33.78 → 33.45 | .41992 → .45548 | 7/3/5 | [−.011, .087] |
| A+ | TextRank | 33.51 → 33.70 | .39631 → .44037 | 9/6/0 | [.020, .071] |
| B | Centroid | 12.77 → 12.73 | .24262 → .27132 | 9/0/7 | [−.003, .060] |
| B | TextRank | 12.75 → 12.67 | .23819 → .24182 | 6/0/10 | [−.018, .027] |
| B+ | Centroid | 14.95 → 14.82 | .26201 → .27625 | 9/0/7 | [−.018, .050] |
| B+ | TextRank | 14.90 → 14.85 | .25639 → .28947 | 9/0/7 | [.001, .070] |

Mean R1, R2 and RL improved for both rankers in all eight sample/budget combinations. Four capped intervals include zero. On B, capped TextRank lost on ten bills despite a higher mean. Revised capped lead RL was .42340, .45425, .25960 and .26519 respectively. It still beat TextRank on A+ and B. Earlier capped lead was stronger on every sample (.44184, .45728, .26807 and .27635). These small convenience samples support further testing. Overlap cannot certify factual accuracy or omission-free compression.

Intervals are exploratory paired document bootstraps with no multiplicity adjustment. Within each sample and method sort document IDs lexically, subtract old RL from new per document, reset Python `random.Random(20261205)`, take 10,000 `choices` samples of the same size with replacement and sort their means. Use zero-based entries 249 and 9749. Related documents may violate independence.

### Reproduction

Use section 11 for the original sources, rights, normalization and preparation. Additional SHA-256 values are for the downloaded files before conversion.

- [EASC train](https://github.com/ArabicNLP-UK/EASC/blob/557de35469c915afad8c21ef52c86d6f72c33556/EASC_train.csv) `18c9c0697fc158214f746467852d2e77d316ca17ede674748f99bf8c228babf4`
- [EASC validation](https://github.com/ArabicNLP-UK/EASC/blob/557de35469c915afad8c21ef52c86d6f72c33556/EASC_val.csv) `2458ae786702346dee4ee646c6ce240438dface68f1e492d6e1a2c41525386f3`
- [BillSum train 0–31](https://datasets-server.huggingface.co/rows?dataset=FiscalNote%2Fbillsum&config=default&split=train&offset=0&length=32) `08665eba4b743ddf6ec5ba70809b75c519320778a86e5315851ad4e6399a7d68`
- [BillSum test 16–31](https://datasets-server.huggingface.co/rows?dataset=FiscalNote%2Fbillsum&config=default&split=test&offset=16&length=16) `be6da1da8678db5ad078247fd5c6412a9d46cd47b17d5337e2a9dda221dd01cd`

Run each prepared directory twice. Use 1200 for BillSum. Keep separate Cargo target directories for each revision. The older library lacks automatic expansion, so use the current corpus reader and ROUGE functions with the challenge-only expansion block omitted in a disposable baseline checkout.

```sh
export RS_AR_SUM_PER_DOC=1
cargo run --locked --example evaluate -- --corpus target/easc
cargo run --locked --example evaluate -- --corpus target/easc --chars 600
```

## 15. Embedded stopword dictionary

The 3,785 rows in the 40,441-byte TSV reproduce all five original UTF-8 lists
from [0080a66](https://github.com/codixor/rs-ar-sum/tree/0080a6618f643d2e448d6720f9ee4883e705655a/data/stopwords)
byte for byte when grouped by language and joined with LF. Those lists occupied
29,067 bytes. Normalization, word splitting, folding where appropriate and
deduplication yield 3,745 language-specific keys. The builder checks every
reference key and the exact count for each language. The CI check also rebuilds
the pack and compares bytes. See [NOTICE](NOTICE) for the upstream revisions.

The SW01 pack occupies 20,525 bytes, including 44 bytes of headers. It is 29.4%
smaller than the old embedded text and 49.2% smaller than the editable TSV.
All five decoded buffers and offset tables together occupy 49,737 bytes of heap
payload, excluding allocator overhead, static storage and initialization
temporaries. Only requested languages are decoded. The encoded pack stays
embedded. The stripped Linux `evaluate` example shrank from 701,632 to 690,864
bytes using identical release commands. Other applications may link different code.

| Language | Keys | LZ4 bytes | Create and drop, µs, old → new | Warm lookup, ns, old → new |
|---|---:|---:|---:|---:|
| Arabic | 436 | 2,563 | 66.80 → 2.69 | 11.40 → 5.10 |
| English | 1,298 | 6,611 | 194.20 → 5.23 | 12.27 → 4.14 |
| Persian | 687 | 4,297 | 157.78 → 4.74 | 13.17 → 5.44 |
| French | 691 | 3,795 | 111.74 → 3.12 | 11.22 → 4.52 |
| Urdu | 533 | 3,215 | 103.89 → 3.52 | 12.81 → 5.14 |

Measured on a GitHub Ubuntu 24.04 x86-64 runner with Rust 1.100.0 in release
mode. Run the [builder benchmark](README.md#embedded-stopwords) to repeat.
Each value is the median wall time per operation over seven batches of at least
50 ms after warmup. Creation compares the old normalization and owned hash set
against LZ4 decoding and offset indexing. Both include destruction and exclude
file I/O. Lookup alternates each sorted key with a synthetic miss prefixed by
`~`. The observed 2.2–3.0× lookup speedup applies to this mix. It excludes
tokenization, stemming, ranking and other work in an end-to-end summary.
