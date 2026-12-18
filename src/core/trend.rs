//! Long-session drift: is the game's private memory climbing over the whole session?
use super::diag::Sample;
use std::collections::BTreeMap;

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.0
}

/// Theil-Sen slope (MB/hour) of per-minute medians. None below 20 minutes of data.
/// Returns (slope, minutes with data).
pub fn private_mem_slope(s: &[Sample]) -> Option<(f64, usize)> {
    let mut b: BTreeMap<u64, Vec<f64>> = BTreeMap::new();
    for x in s {
        if let Some(m) = x.game_priv_mb {
            b.entry(x.t_ms / 60_000).or_default().push(m as f64);
        }
    }
    // 20 minutes with data, and the session must have reached minute 20.
    if b.len() < 20 || b.keys().next_back()? - b.keys().next()? < 20 {
        return None;
    }
    let step = b.len().div_ceil(240); // bound the O(n^2) pair count
    let p: Vec<(f64, f64)> = b
        .iter_mut()
        .step_by(step)
        .map(|(t, v)| (*t as f64, median(v)))
        .collect();
    let mut slopes = Vec::new();
    for (i, a) in p.iter().enumerate() {
        for c in &p[i + 1..] {
            slopes.push((c.1 - a.1) / (c.0 - a.0));
        }
    }
    Some((median(&mut slopes) * 60.0, b.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(mins: u64, f: impl Fn(u64) -> u64) -> Vec<Sample> {
        (0..mins)
            .map(|m| Sample {
                t_ms: m * 60_000,
                game_priv_mb: Some(f(m)),
                ..Default::default()
            })
            .collect()
    }
    #[test]
    fn steady_growth() {
        assert_eq!(
            private_mem_slope(&run(60, |m| 2000 + 5 * m)),
            Some((300.0, 60))
        );
    }
    #[test]
    fn spikes_do_not_fake_growth() {
        let s = run(60, |m| if m % 10 == 9 { 6000 } else { 3000 });
        assert_eq!(private_mem_slope(&s).unwrap().0, 0.0);
    }
    #[test]
    fn short_session_is_silent() {
        assert_eq!(private_mem_slope(&run(19, |m| m)), None);
    }
    #[test]
    fn long_session_is_bounded() {
        assert_eq!(private_mem_slope(&run(1000, |m| m)).unwrap().0, 60.0);
    }
    #[test]
    fn needs_minute_twenty() {
        assert_eq!(private_mem_slope(&run(20, |m| m)), None);
        assert!(private_mem_slope(&run(21, |m| m)).is_some());
    }
    #[test]
    fn gaps_use_real_time() {
        let mut s = run(90, |m| 2000 + 5 * m);
        s.retain(|x| !(20 * 60_000..50 * 60_000).contains(&x.t_ms));
        assert_eq!(private_mem_slope(&s), Some((300.0, 60)));
    }
    // Known limit: one permanent jump (a big load) also reads as growth.
    #[test]
    fn one_step_reads_as_growth() {
        assert!(
            private_mem_slope(&run(60, |m| if m < 30 { 3000 } else { 4000 }))
                .unwrap()
                .0
                > 1000.0
        );
    }
}
