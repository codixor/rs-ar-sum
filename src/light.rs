//! Light affix stripping for the Arabic script. Arabic stripping runs before the Snowball stemmer;
//! Persian and Urdu have no Snowball stemmer, so these light stemmers are the whole step.
//! Input is already normalised (ی→ي, ک→ك), so affixes are written in that form.

fn len(s: &str) -> usize {
    s.chars().count()
}

/// Light10-style prefix removal (Larkey, Ballesteros & Connell 2002): a leading و when at least 4
/// letters remain (3 in Light10; 4 keeps roots that start with و, such as «واجب», whole), then one of وال بال كال فال لل ال when at least 2 letters remain. The Snowball
/// Arabic stemmer does not remove the conjunction و, so «والصيام» and «الصيام» would otherwise differ.
pub(crate) fn arabic_prefixes(w: &str) -> &str {
    let mut w = w;
    if let Some(rest) = w.strip_prefix('و') {
        if len(rest) >= 4 {
            w = rest;
        }
    }
    for p in ["وال", "بال", "كال", "فال", "لل", "ال"] {
        if let Some(rest) = w.strip_prefix(p) {
            if len(rest) >= 2 {
                return rest;
            }
        }
    }
    w
}

/// Strips the first matching suffix when at least `min` letters remain.
fn strip_suffix<'a>(w: &'a str, rules: &[(&str, usize)]) -> &'a str {
    for &(s, min) in rules {
        if let Some(rest) = w.strip_suffix(s) {
            if len(rest) >= min {
                return rest;
            }
        }
    }
    w
}

/// Persian: verb prefixes نمی/می (when written joined), then one of the plural/comparative suffixes
/// ترین تر های ها, or ان/ات when at least 4 letters remain (so «انسان» stays whole).
pub(crate) fn persian(w: &str) -> &str {
    let mut w = w;
    for p in ["نمي", "مي"] {
        if let Some(rest) = w.strip_prefix(p) {
            if len(rest) >= 3 {
                w = rest;
                break;
            }
        }
    }
    strip_suffix(
        w,
        &[
            ("ترين", 2),
            ("هاي", 2),
            ("ها", 2),
            ("تر", 3),
            ("ان", 4),
            ("ات", 4),
        ],
    )
}

/// Urdu: oblique and plural suffixes يوں وں يں ات when at least 3 letters remain.
pub(crate) fn urdu(w: &str) -> &str {
    strip_suffix(w, &[("يوں", 3), ("وں", 3), ("يں", 3), ("ات", 3)])
}
