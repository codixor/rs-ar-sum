//! Exact cosine graph products without a dense sentence-by-sentence matrix.
use std::collections::BTreeMap;
pub(crate) type Vector = BTreeMap<usize, f64>;

pub(crate) fn unit(v: &mut Vector) {
    let norm = v.values().map(|x| x * x).sum::<f64>().sqrt();
    if norm > 0.0 {
        for x in v.values_mut() {
            *x /= norm;
        }
    }
}
pub(crate) fn dot(a: &Vector, b: &Vector) -> f64 {
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    small
        .iter()
        .filter_map(|(k, x)| large.get(k).map(|y| x * y))
        .sum()
}
pub(crate) fn centroid(rows: &[Vector]) -> Vec<f64> {
    let mut center = Vector::new();
    for row in rows {
        for (&k, &x) in row {
            *center.entry(k).or_default() += x;
        }
    }
    unit(&mut center);
    rows.iter().map(|v| dot(v, &center)).collect()
}

// For unit rows X, multiply by X X^T with its diagonal removed.
// Subtract each row's own contribution per term. Isolated rows stay exactly zero.
fn neighbors(rows: &[Vector], weights: &[f64], scratch: &mut [f64]) -> Vec<f64> {
    scratch.fill(0.0);
    for (row, w) in rows.iter().zip(weights) {
        for (&k, x) in row {
            scratch[k] += x * w;
        }
    }
    rows.iter()
        .zip(weights)
        .map(|(row, w)| {
            row.iter()
                .map(|(&k, x)| x * (scratch[k] - x * w).max(0.0))
                .sum()
        })
        .collect()
}

pub(crate) fn text_rank(
    rows: &[Vector],
    width: usize,
    damping: f64,
    iterations: usize,
) -> Vec<f64> {
    let n = rows.len();
    if n == 0 {
        return vec![];
    }
    let mut scratch = vec![0.0; width];
    let degree = neighbors(rows, &vec![1.0; n], &mut scratch);
    let mut ranks = vec![1.0 / n as f64; n];
    for _ in 0..iterations {
        let mut dangling = 0.0;
        for (p, &d) in ranks.iter_mut().zip(&degree) {
            if d == 0.0 {
                dangling += *p;
                *p = 0.0;
            } else {
                *p /= d;
            }
        }
        let prior = (1.0 - damping + damping * dangling) / n as f64;
        ranks = neighbors(rows, &ranks, &mut scratch);
        for p in &mut ranks {
            *p = prior + damping * *p;
        }
    }
    let peak = ranks.iter().copied().fold(0.0, f64::max);
    for p in &mut ranks {
        *p /= peak;
    }
    ranks
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_dense_pagerank_including_isolated_and_empty_rows() {
        let mut rows = vec![
            Vector::from([(0, 1.0), (1, 3.0)]),
            Vector::from([(0, 2.0)]),
            Vector::from([(1, 1.0)]),
            Vector::from([(2, 1.0)]),
            Vector::new(),
        ];
        for v in &mut rows {
            unit(v);
        }
        let n = rows.len();
        let mut transition = vec![vec![0.0; n]; n];
        for (i, row) in transition.iter_mut().enumerate() {
            for (j, x) in row.iter_mut().enumerate() {
                if i != j {
                    *x = dot(&rows[i], &rows[j]);
                }
            }
            let total: f64 = row.iter().sum();
            for x in row {
                *x = if total == 0.0 {
                    1.0 / n as f64
                } else {
                    *x / total
                };
            }
        }
        let mut p = vec![1.0 / n as f64; n];
        for _ in 0..30 {
            p = (0..n)
                .map(|i| {
                    0.15 / n as f64 + 0.85 * (0..n).map(|j| p[j] * transition[j][i]).sum::<f64>()
                })
                .collect();
        }
        let max = p.iter().copied().fold(0.0, f64::max);
        for (actual, expected) in text_rank(&rows, 3, 0.85, 30).iter().zip(p) {
            assert!((actual - expected / max).abs() < 1e-10);
        }
    }
}
