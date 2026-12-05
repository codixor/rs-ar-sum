use super::{Result, rouge};
use rs_ar_sum::{Budget, Method, Summarizer, sentences};
use std::{fs, io::Read, path::Path};

fn read(path: &Path) -> Result<String> {
    if !path.symlink_metadata()?.is_file() {
        return Err("expected regular file".into());
    }
    let mut s = String::new();
    fs::File::open(path)?
        .take(4_194_305)
        .read_to_string(&mut s)?;
    if s.is_empty() || s.len() > 4_194_304 {
        return Err("empty or oversized document".into());
    }
    Ok(s)
}
fn directories(root: &Path) -> Result<Vec<std::path::PathBuf>> {
    let mut dirs = Vec::new();
    for e in fs::read_dir(root)? {
        let e = e?;
        if e.file_type()?.is_dir() {
            dirs.push(e.path());
        }
        if dirs.len() > 10_000 {
            return Err("too many documents".into());
        }
    }
    dirs.sort();
    if dirs.is_empty() {
        return Err("no documents".into());
    }
    Ok(dirs)
}

pub(super) fn run(root: &Path, budget: Budget) -> Result<()> {
    let dirs = directories(root)?;
    for name in ["lead", "centroid", "textrank"] {
        let mut sum = [0.0; 3];
        let mut retained = 0.0;
        let mut references = 0;
        for dir in &dirs {
            let text = read(&dir.join("source.txt"))?;
            let spans = if name == "lead" {
                let mut remaining = match budget {
                    Budget::Chars(n) => n,
                    _ => usize::MAX,
                };
                let count = match budget {
                    Budget::Sentences(n) => n,
                    _ => usize::MAX,
                };
                sentences(&text)
                    .into_iter()
                    .filter(|span| {
                        let len = span.text(&text).chars().count();
                        if len > remaining {
                            return false;
                        }
                        remaining -= len;
                        true
                    })
                    .take(count)
                    .collect::<Vec<_>>()
            } else {
                let method = if name == "centroid" {
                    Method::Centroid
                } else {
                    Method::TextRank {
                        damping: 0.85,
                        iterations: 30,
                    }
                };
                Summarizer {
                    method,
                    ..Default::default()
                }
                .try_summarize(&text, None, budget)?
                .into_iter()
                .map(|r| r.span)
                .collect()
            };
            let candidate = spans
                .iter()
                .map(|s| s.text(&text))
                .collect::<Vec<_>>()
                .join(" ");
            retained += spans
                .iter()
                .map(|s| s.text(&text).chars().count())
                .sum::<usize>() as f64
                / text.chars().count() as f64;
            let mut scores = [0.0; 3];
            let mut count = 0;
            for entry in fs::read_dir(dir)? {
                let file = entry?.path();
                if !file
                    .file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.starts_with("ref-") && s.ends_with(".txt"))
                {
                    continue;
                }
                for (total, x) in scores.iter_mut().zip(rouge(&candidate, &read(&file)?)?) {
                    *total += x;
                }
                count += 1;
            }
            if count == 0 {
                return Err("missing reference".into());
            }
            references += count;
            if std::env::var_os("RS_AR_SUM_PER_DOC").is_some() {
                println!(
                    "doc={} method={name} RL={:.9}",
                    dir.file_name().unwrap().to_string_lossy(),
                    scores[2] / count as f64
                );
            }
            for (total, x) in sum.iter_mut().zip(scores) {
                *total += x / count as f64;
            }
        }
        let n = dirs.len() as f64;
        println!(
            "{name} docs={} refs={references} retained={:.5} R1={:.5} R2={:.5} RL={:.5}",
            dirs.len(),
            retained / n,
            sum[0] / n,
            sum[1] / n,
            sum[2] / n
        );
    }
    Ok(())
}
