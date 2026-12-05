//! Offline generator. Only the checked binary is linked into rs-ar-sum.
mod bench;
mod files;
#[path = "../../../src/normalize.rs"]
mod normalize;
#[path = "../../../src/stop_pack.rs"]
mod stop_pack;

use normalize::{fold, normalize};
use rayon::prelude::*;
use std::{
    collections::{BTreeSet, HashSet},
    env,
    path::Path,
};
use stop_pack::{MAGIC, Words};

const LANGS: [&str; 5] = ["ar", "en", "fa", "fr", "ur"];
const MAX_TSV: usize = 1024 * 1024;
// Each SW01 block has an eight-byte header and a u16 compressed length.
const MAX_PACK: usize = MAGIC.len() + LANGS.len() * (8 + u16::MAX as usize);
type Rows<'a> = [Vec<&'a str>; 5];

fn parse(tsv: &str) -> Result<Rows<'_>, String> {
    let mut lines = tsv.lines();
    if lines.next() != Some("language\tword") {
        return Err("expected language and word columns".into());
    }
    let mut rows: Rows<'_> = Default::default();
    for (i, line) in lines.enumerate() {
        let bad = || format!("invalid stopword row {}", i + 2);
        let (code, word) = line.split_once('\t').ok_or_else(bad)?;
        let index = LANGS.iter().position(|&c| c == code).ok_or_else(bad)?;
        if word.trim() != word || word.is_empty() || word.chars().any(char::is_control) {
            return Err(bad());
        }
        rows[index].push(word);
    }
    if rows.iter().any(Vec::is_empty) {
        return Err("missing language".into());
    }
    Ok(rows)
}

fn block(code: &str, rows: &[&str]) -> Result<Vec<u8>, String> {
    let mut keys = BTreeSet::new();
    let mut size = 0;
    let mut insert = |key: String| -> Result<(), String> {
        if key.len() > u8::MAX as usize {
            return Err(format!("{code} word exceeds 255 bytes"));
        }
        let encoded = 1 + key.len();
        if keys.insert(key) {
            size += encoded;
            if size > u16::MAX as usize {
                return Err(format!("{code} exceeds SW01 block limits"));
            }
        }
        Ok(())
    };
    for row in rows {
        for word in normalize(row).split_whitespace() {
            insert(word.to_owned())?;
            // On Arabic text, folding here would discard the name علي with على.
            if code != "ar" {
                insert(fold(word))?;
            }
        }
    }
    let mut bytes = Vec::with_capacity(size);
    for key in &keys {
        bytes.push(u8::try_from(key.len()).map_err(|_| format!("{code} word exceeds 255 bytes"))?);
        bytes.extend_from_slice(key.as_bytes());
    }
    let compressed = lz4_flex::block::compress(&bytes);
    let mut out = code.as_bytes().to_vec();
    for value in [keys.len(), bytes.len(), compressed.len()] {
        let n = u16::try_from(value).map_err(|_| format!("{code} exceeds SW01 block limits"))?;
        out.extend_from_slice(&n.to_le_bytes());
    }
    out.extend(compressed);
    Ok(out)
}

fn build(rows: &Rows<'_>) -> Result<Vec<u8>, String> {
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(LANGS.len());
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| e.to_string())?;
    let blocks: Result<Vec<_>, String> = pool.install(|| {
        LANGS
            .par_iter()
            .zip(rows.par_iter())
            .map(|(code, lines)| block(code, lines))
            .collect()
    });
    let mut pack = MAGIC.to_vec();
    for bytes in blocks? {
        pack.extend(bytes);
    }
    Ok(pack)
}

// Reference implementation from 0.2.0, also used for the timing baseline.
fn legacy(code: &str, rows: &[&str]) -> HashSet<String> {
    let mut set = HashSet::new();
    for line in rows {
        for word in normalize(line).split_whitespace() {
            if code != "ar" {
                set.insert(fold(word));
            }
            set.insert(word.to_string());
        }
    }
    set
}

fn verify(pack: &[u8], rows: &Rows<'_>) -> Result<(), String> {
    let mut rest = pack.strip_prefix(MAGIC).ok_or("bad pack magic")?;
    for (code, source) in LANGS.into_iter().zip(rows) {
        let words = Words::open(pack, code).ok_or_else(|| format!("cannot decode {code}"))?;
        let expected = legacy(code, source);
        let (header, body) = rest.split_at_checked(8).ok_or("short header")?;
        let count = u16::from_le_bytes([header[2], header[3]]) as usize;
        let size = u16::from_le_bytes([header[6], header[7]]) as usize;
        rest = body.get(size..).ok_or("short block")?;
        if &header[..2] != code.as_bytes()
            || count != expected.len()
            || expected.iter().any(|w| !words.contains(w))
        {
            return Err(format!("{code} differs from reference lookup"));
        }
        println!(
            "{code}: {} rows, {count} keys, {size} compressed bytes",
            source.len()
        );
    }
    if !rest.is_empty() {
        return Err("trailing pack bytes".into());
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/stopwords");
    let source = files::snapshot(&dir.join("stopwords.tsv"), MAX_TSV)?;
    let rows = parse(std::str::from_utf8(source.as_slice())?)?;
    let path = dir.join("stopwords.bin");
    let pack = build(&rows)?;
    verify(&pack, &rows)?;
    println!("SW01 total: {} bytes", pack.len());
    match env::args().nth(1).as_deref() {
        Some("build") => files::replace(&path, &pack)?,
        Some(mode @ ("check" | "bench")) => {
            let saved = files::snapshot(&path, MAX_PACK)?;
            if saved.as_slice() != pack {
                return Err("stale stopwords.bin, run the builder with build".into());
            }
            if mode == "bench" {
                bench::run(&rows, &pack);
            }
        }
        _ => return Err("expected build, check or bench".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &str = "language\tword\nar\tعلى\nen\tThe\nfr\tles\nfa\tمی‌شود\nur\tہے\n";
    #[test]
    fn order_and_duplicates_do_not_change_pack() {
        let mut rows = parse(SAMPLE).unwrap();
        rows[1].push("Also");
        let a = build(&rows).unwrap();
        rows[1].reverse();
        rows[1].push("THE");
        assert_eq!(build(&rows).unwrap(), a);
        verify(&a, &rows).unwrap();
        assert!(!Words::open(&a, "ar").unwrap().contains("علي"));
        let fa = Words::open(&a, "fa").unwrap();
        assert!(fa.contains("مي") && fa.contains("شود"));
    }
    #[test]
    fn rejects_invalid_sources_and_damaged_frames() {
        for bad in [
            "",
            "language\tword\nxx\tx",
            "language\tword\nen\tword",
            &format!("{SAMPLE}ar\tbad\trow"),
            &format!("{SAMPLE}fr\t "),
        ] {
            assert!(parse(bad).is_err());
        }
        assert!(block("en", &[&"x".repeat(256)]).is_err());
        let many = (0..12_000).map(|i| format!("word{i}")).collect::<Vec<_>>();
        let rows: Vec<_> = many.iter().map(String::as_str).collect();
        assert!(
            block("en", &rows)
                .unwrap_err()
                .contains("SW01 block limits")
        );
        let rows = parse(SAMPLE).unwrap();
        let pack = build(&rows).unwrap();
        for end in 0..pack.len() {
            assert!(Words::open(&pack[..end], "ur").is_none());
        }
        let mut bad = pack.clone();
        bad[0] = 0;
        assert!(Words::open(&bad, "ar").is_none());
        let mut bad = pack;
        bad[6..8].copy_from_slice(&0u16.to_le_bytes());
        assert!(Words::open(&bad, "ar").is_none());
    }
}
