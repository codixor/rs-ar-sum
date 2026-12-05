//! Offline challenge and paired reference evaluator. See STUDY.md for formats.
use rs_ar_sum::{Budget, Method, Summarizer, normalize, sentences};
use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs::File,
    io::{BufRead, BufReader, Read},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
#[derive(Default)]
struct Counts {
    n: usize,
    correct: usize,
    negative: usize,
    abstained_correctly: usize,
    answered: usize,
    complete: usize,
    expanded: usize,
    exact: usize,
    reviewed: usize,
}

fn challenge(
    row: &[&str],
    line: usize,
    table: &mut BTreeMap<(String, &'static str), Counts>,
) -> Result<()> {
    let [lang, hazard, query, gold, required, text] = row else {
        return Err("expected six columns".into());
    };
    let spans = sentences(text);
    let expected = if *gold == "-" {
        None
    } else {
        Some(gold.parse::<usize>()?)
    };
    let ids = if *required == "-" {
        vec![]
    } else {
        required
            .split(',')
            .map(str::parse::<usize>)
            .collect::<std::result::Result<Vec<_>, _>>()?
    };
    if expected.is_some_and(|i| !ids.contains(&i))
        || expected.is_none() != ids.is_empty()
        || ids.iter().any(|&i| i >= spans.len())
    {
        return Err("invalid reference indices".into());
    }
    let ranges: Vec<_> = ids.iter().map(|&i| spans[i]).collect();
    for name in ["lead", "centroid", "textrank"] {
        let c = table.entry((lang.to_string(), name)).or_default();
        let prediction = if name == "lead" {
            (!spans.is_empty()).then_some(0)
        } else {
            let method = if name == "centroid" {
                Method::Centroid
            } else {
                Method::TextRank {
                    damping: 0.85,
                    iterations: 30,
                }
            };
            let e = Summarizer {
                method,
                ..Default::default()
            }
            .evidence(text, Some(query), Budget::Sentences(1))?;
            if e.source().as_bytes() != text.as_bytes() {
                return Err("source changed".into());
            }
            // The production API sees only the source, query and budget.
            // Score by original offsets so a duplicate elsewhere cannot count.
            if let Some(window) = e.automatic_context(usize::MAX)? {
                if !ranges.is_empty()
                    && ranges
                        .iter()
                        .all(|s| window.span.start <= s.start && s.end <= window.span.end)
                {
                    c.expanded += 1;
                    let included = spans
                        .iter()
                        .filter(|s| window.span.start <= s.start && s.end <= window.span.end)
                        .count();
                    c.exact += usize::from(included == ranges.len());
                }
            }
            e.selected().first().map(|r| r.index)
        };
        c.n += 1;
        c.correct += usize::from(prediction == expected);
        c.answered += usize::from(prediction.is_some());
        if expected.is_none() {
            c.negative += 1;
            c.abstained_correctly += usize::from(prediction.is_none());
        } else {
            c.reviewed += 1;
            c.complete += usize::from(ids.iter().all(|&i| Some(i) == prediction));
        }
        if prediction != expected {
            println!(
                "miss line={line} lang={lang} method={name} hazard={hazard} expected={expected:?} got={prediction:?}"
            );
        }
    }
    Ok(())
}

fn f1(overlap: usize, a: usize, b: usize) -> f64 {
    if a + b == 0 {
        0.0
    } else {
        2.0 * overlap as f64 / (a + b) as f64
    }
}
fn gram(a: &[&str], b: &[&str], n: usize) -> f64 {
    let mut counts = BTreeMap::new();
    for g in a.windows(n) {
        *counts.entry(g).or_insert(0usize) += 1;
    }
    let mut hits = 0;
    for g in b.windows(n) {
        if let Some(c) = counts.get_mut(g) {
            if *c > 0 {
                *c -= 1;
                hits += 1;
            }
        }
    }
    f1(hits, a.windows(n).len(), b.windows(n).len())
}
fn rouge(candidate: &str, reference: &str) -> Result<[f64; 3]> {
    let (a, b) = (normalize(candidate), normalize(reference));
    let tokens = |c: char| !c.is_alphanumeric();
    let a: Vec<_> = a.split(tokens).filter(|s| !s.is_empty()).collect();
    let b: Vec<_> = b.split(tokens).filter(|s| !s.is_empty()).collect();
    if a.len() > 4096 || b.len() > 4096 {
        return Err("reference pair exceeds 4096 tokens per side".into());
    }
    let mut dp = vec![0usize; b.len() + 1];
    for x in &a {
        let mut diagonal = 0;
        for (j, y) in b.iter().enumerate() {
            let old = dp[j + 1];
            dp[j + 1] = if x == y { diagonal + 1 } else { old.max(dp[j]) };
            diagonal = old;
        }
    }
    Ok([
        gram(&a, &b, 1),
        gram(&a, &b, 2),
        f1(dp[b.len()], a.len(), b.len()),
    ])
}
#[path = "support/corpus.rs"]
mod corpus;

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let first = args
        .next()
        .ok_or("usage: evaluate [--pairs] FILE or evaluate --corpus DIR [--chars N]")?;
    if first == "--corpus" {
        let dir = args.next().ok_or("missing corpus directory")?;
        let budget = match args.next().as_deref() {
            None => Budget::Sentences(3),
            Some("--chars") => {
                Budget::Chars(args.next().ok_or("missing character budget")?.parse()?)
            }
            _ => return Err("expected --chars N".into()),
        };
        if args.next().is_some() {
            return Err("unexpected argument".into());
        }
        return corpus::run(std::path::Path::new(&dir), budget);
    }
    let pairs = first == "--pairs";
    let path = if pairs {
        args.next().ok_or("missing pairs file")?
    } else {
        first
    };
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    let mut file = BufReader::new(File::open(path)?);
    let mut table = BTreeMap::new();
    let mut docs: BTreeMap<(String, String), ([f64; 3], usize)> = BTreeMap::new();
    let mut line = 0;
    loop {
        let mut s = String::new();
        let n = file.by_ref().take(65537).read_line(&mut s)?;
        if n == 0 {
            break;
        }
        line += 1;
        if n > 65536 || line > 100000 {
            return Err("evaluation input exceeds limits".into());
        }
        if s.starts_with('#') || s.trim().is_empty() {
            continue;
        }
        let fields: Vec<_> = s.trim_end_matches(['\n', '\r']).split('\t').collect();
        if pairs {
            let [lang, id, pred, gold] = fields.as_slice() else {
                return Err("expected language, document ID, candidate and reference".into());
            };
            let (sums, count) = docs.entry((lang.to_string(), id.to_string())).or_default();
            for (s, v) in sums.iter_mut().zip(rouge(pred, gold)?) {
                *s += v;
            }
            *count += 1;
        } else {
            challenge(&fields, line, &mut table)?;
        }
    }
    if table.is_empty() && docs.is_empty() {
        return Err("empty evaluation".into());
    }
    for ((lang, name), c) in table {
        println!(
            "{lang} {name} correct={}/{} answered={} correct_abstentions={}/{} complete_top1={}/{}",
            c.correct, c.n, c.answered, c.abstained_correctly, c.negative, c.complete, c.reviewed
        );
        if name != "lead" {
            println!(
                "{lang} {name} automatic_complete={}/{} exact_sentence_set={}/{}",
                c.expanded, c.reviewed, c.exact, c.reviewed
            );
        }
    }
    let mut languages: BTreeMap<String, ([f64; 3], usize)> = BTreeMap::new();
    for ((lang, _), (values, refs)) in docs {
        let (sums, n) = languages.entry(lang).or_default();
        for (s, v) in sums.iter_mut().zip(values) {
            *s += v / refs as f64;
        }
        *n += 1;
    }
    for (lang, ([a, b, c], n)) in languages {
        println!(
            "{lang} docs={n} R1={:.5} R2={:.5} RL={:.5}",
            a / n as f64,
            b / n as f64,
            c / n as f64
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_overlap_and_order() {
        assert_eq!(rouge("الصَّلَاة ١٢", "الصلاة 12").unwrap(), [1.0; 3]);
        assert_eq!(rouge("a b", "b a").unwrap(), [1.0, 0.0, 0.5]);
        assert_eq!(rouge("a a", "a b").unwrap(), [0.5, 0.0, 0.5]);
        assert_eq!(rouge("", "a").unwrap(), [0.0; 3]);
    }
}
