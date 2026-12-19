//! Black Box: bounded ring buffer of 1-second samples, percentile maths, frame-time metrics and an
//! explainable "possible bottleneck" engine. A finding is only produced from SUSTAINED evidence
//! (several samples in the window), and every finding cites the numbers behind it.
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub t_ms: u64,
    pub cpu: Option<f32>,
    pub max_core: Option<f32>,
    pub game_cpu: Option<f32>,
    pub avail_mb: Option<u64>,
    pub commit_pct: Option<f32>,
    pub game_ws_mb: Option<u64>,
    pub game_priv_mb: Option<u64>,
    pub page_reads: Option<f32>,
    pub disk_lat_ms: Option<f32>,
    pub disk_queue: Option<f32>,
    pub gpu_util: Option<f32>,
    pub game_io_kbs: Option<f32>,
    pub top_other_cpu: Option<f32>,
    pub fg: bool,
    pub mark: bool,
    // V12.1 (CSV schema 2)
    pub dpc_pct: Option<f32>,
    pub int_pct: Option<f32>,
    pub disk_write_ms: Option<f32>,
    /// Logical volume the disk counters describe. None = unknown (never guessed).
    pub vol: Option<char>,
}
impl Sample {
    /// CSV schema 2 = schema 1 + four trailing columns. Empty field = unavailable (never 0).
    pub const SCHEMA: u32 = 2;
    pub const HEADER_V1: &'static str = "t_ms,cpu_pct,max_core_pct,game_cpu_pct,avail_mb,commit_pct,game_ws_mb,game_private_mb,page_reads_s,disk_read_ms,disk_queue,gpu_3d_pct,game_io_kbs,top_other_cpu_pct,foreground,mark";
    pub const HEADER: &'static str = "t_ms,cpu_pct,max_core_pct,game_cpu_pct,avail_mb,commit_pct,game_ws_mb,game_private_mb,page_reads_s,disk_read_ms,disk_queue,gpu_3d_pct,game_io_kbs,top_other_cpu_pct,foreground,mark,dpc_pct,interrupt_pct,disk_write_ms,volume";
    pub fn csv(&self) -> String {
        fn o<T: std::fmt::Display>(v: Option<T>) -> String { v.map(|x| x.to_string()).unwrap_or_default() }
        fn f(v: Option<f32>) -> String { v.map(|x| format!("{:.1}", x)).unwrap_or_default() }
        [self.t_ms.to_string(), f(self.cpu), f(self.max_core), f(self.game_cpu), o(self.avail_mb), f(self.commit_pct), o(self.game_ws_mb), o(self.game_priv_mb), f(self.page_reads),
         f(self.disk_lat_ms), f(self.disk_queue), f(self.gpu_util), f(self.game_io_kbs), f(self.top_other_cpu), (self.fg as u8).to_string(), (self.mark as u8).to_string(),
         f(self.dpc_pct), f(self.int_pct), f(self.disk_write_ms), o(self.vol)].join(",")
    }
    /// Reads a schema-1 (16 columns: V11/V12.0) or schema-2 (20 columns) data row. Empty = unavailable.
    /// Schema-1 wrote 0 for a failed avail/commit read (a live system never reports exactly 0 for either), so those load as unavailable.
    pub fn from_csv(line: &str) -> Option<Sample> {
        fn p<T: std::str::FromStr>(s: &str) -> Option<Option<T>> { if s.is_empty() { Some(None) } else { s.parse().ok().map(Some) } }
        let c: Vec<&str> = line.trim().split(',').collect();
        if c.len() != 16 && c.len() != 20 { return None; }
        let mut s = Sample { t_ms: c[0].parse().ok()?, cpu: p(c[1])?, max_core: p(c[2])?, game_cpu: p(c[3])?, avail_mb: p(c[4])?, commit_pct: p(c[5])?, game_ws_mb: p(c[6])?, game_priv_mb: p(c[7])?,
            page_reads: p(c[8])?, disk_lat_ms: p(c[9])?, disk_queue: p(c[10])?, gpu_util: p(c[11])?, game_io_kbs: p(c[12])?, top_other_cpu: p(c[13])?, fg: c[14] == "1", mark: c[15] == "1", ..Default::default() };
        if c.len() == 16 { if s.avail_mb == Some(0) { s.avail_mb = None; } if s.commit_pct == Some(0.0) { s.commit_pct = None; } }
        else {
            s.dpc_pct = p(c[16])?; s.int_pct = p(c[17])?; s.disk_write_ms = p(c[18])?;
            let mut ch = c[19].chars();
            s.vol = match (ch.next(), ch.next()) { (None, _) => None, (Some(l), None) if l.is_ascii_alphabetic() => Some(l.to_ascii_uppercase()), _ => return None };
        }
        Some(s)
    }
}
/// "1234 MB" or "unavailable" - cleanup reports must never print a failed read as 0 MB.
pub fn fmt_mb(v: Option<u64>) -> String { v.map(|x| format!("{} MB", x)).unwrap_or_else(|| "unavailable".into()) }

pub struct Ring { pub cap: usize, pub buf: VecDeque<Sample> }
impl Ring {
    pub fn new(cap: usize) -> Ring { Ring { cap, buf: VecDeque::with_capacity(cap) } }
    pub fn push(&mut self, s: Sample) { if self.buf.len() == self.cap { self.buf.pop_front(); } self.buf.push_back(s); }
    pub fn last_n(&self, n: usize) -> Vec<Sample> { self.buf.iter().skip(self.buf.len().saturating_sub(n)).copied().collect() }
    pub fn clear(&mut self) { self.buf.clear(); }
    pub fn len(&self) -> usize { self.buf.len() }
    pub fn is_empty(&self) -> bool { self.buf.is_empty() }
}

/// Linear-interpolated percentile of unsorted data (p in 0..=100).
pub fn percentile(v: &[f64], p: f64) -> Option<f64> {
    if v.is_empty() { return None; }
    let mut s: Vec<f64> = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let r = (p / 100.0).clamp(0.0, 1.0) * (s.len() - 1) as f64;
    let (lo, hi) = (r.floor() as usize, r.ceil() as usize);
    Some(s[lo] + (s[hi] - s[lo]) * (r - lo as f64))
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct FrameStats { pub frames: usize, pub avg_fps: f64, pub p50: f64, pub p95: f64, pub p99: f64, pub low1: f64 }
/// 1% low = 1000 / (mean of the slowest 1% of frame times). Documented in the UI.
pub fn frame_stats(ft: &[f64]) -> Option<FrameStats> {
    if ft.len() < 100 { return None; }
    let mut s = ft.to_vec();
    s.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    let n1 = (s.len() / 100).max(1);
    let worst = s[..n1].iter().sum::<f64>() / n1 as f64;
    let total: f64 = ft.iter().sum();
    Some(FrameStats { frames: ft.len(), avg_fps: 1000.0 * ft.len() as f64 / total, p50: percentile(ft, 50.0)?, p95: percentile(ft, 95.0)?, p99: percentile(ft, 99.0)?, low1: 1000.0 / worst })
}
/// A/B verdict text. Differences under `noise_pct` are reported as inconclusive.
pub fn compare_frames(a: &FrameStats, b: &FrameStats, noise_pct: f64) -> String {
    let d = |x: f64, y: f64| (y - x) / x * 100.0;
    let (dp95, dlow) = (d(a.p95, b.p95), d(a.low1, b.low1));
    if dp95.abs() < noise_pct && dlow.abs() < noise_pct {
        return format!("Inconclusive: P95 {:+.1}%, 1% low {:+.1}% (under {:.0}% run-to-run noise). Repeat each setup 3+ times.", dp95, dlow, noise_pct);
    }
    let better = dp95 < 0.0 && dlow > 0.0;
    let worse = dp95 > 0.0 && dlow < 0.0;
    let word = if better { "B looks smoother" } else if worse { "B looks worse" } else { "Mixed result" };
    format!("{}: P95 frame time {:+.1}%, 1% low {:+.1}%. Confirm with repeated runs before keeping a change.", word, dp95, dlow)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding { pub title: &'static str, pub evidence: String, pub hint: &'static str }

#[derive(Clone, Copy, Debug)]
pub struct Thresholds { pub low_avail_mb: u64, pub high_commit: f32, pub page_reads: f32, pub disk_ms: f32, pub core_pct: f32, pub gpu_pct: f32, pub other_cpu: f32, pub min_frac: f32 }
impl Default for Thresholds {
    fn default() -> Self { Thresholds { low_avail_mb: 800, high_commit: 85.0, page_reads: 150.0, disk_ms: 25.0, core_pct: 95.0, gpu_pct: 95.0, other_cpu: 25.0, min_frac: 0.4 } }
}

fn frac(w: &[Sample], f: impl Fn(&Sample) -> Option<bool>) -> (f32, usize, usize) {
    let mut hit = 0; let mut n = 0;
    for s in w { if let Some(b) = f(s) { n += 1; if b { hit += 1; } } }
    (if n == 0 { 0.0 } else { hit as f32 / n as f32 }, hit, n)
}
/// Formats an average that may not exist: "n/a" when no sample had the metric, never a fake 0.
fn nf(v: Option<f32>, prec: usize, unit: &str) -> String { match v { Some(x) => format!("{:.*}{}", prec, x, unit), None => "n/a".into() } }
fn avg(w: &[Sample], f: impl Fn(&Sample) -> Option<f32>) -> Option<f32> {
    let v: Vec<f32> = w.iter().filter_map(f).collect();
    if v.is_empty() { None } else { Some(v.iter().sum::<f32>() / v.len() as f32) }
}

/// Diagnose a window of samples (normally the ~20 s before a lag mark plus a few after).
pub fn diagnose(w: &[Sample], th: &Thresholds) -> Vec<Finding> {
    let mut out = vec![];
    if w.len() < 5 { return vec![Finding { title: "Not enough data", evidence: format!("only {} samples captured", w.len()), hint: "Keep the game running ~30 s before marking." }]; }
    let mem = frac(w, |s| { let (a, c, p) = (s.avail_mb?, s.commit_pct?, s.page_reads?); Some(a < th.low_avail_mb && c >= th.high_commit && p >= th.page_reads) });
    if mem.0 >= th.min_frac {
        out.push(Finding { title: "Possible memory pressure", evidence: format!("{}/{} samples: available < {} MB, commit >= {:.0}% and page reads >= {:.0}/s (avg avail {}, avg commit {})", mem.1, mem.2, th.low_avail_mb, th.high_commit, th.page_reads, nf(avg(w, |s| s.avail_mb.map(|a| a as f32)), 0, " MB"), nf(avg(w, |s| s.commit_pct), 0, "%")), hint: "Close a big background app or lower texture/mod load. Auto-Clean will not fix a commit shortage." });
    }
    let pr = frac(w, |s| s.page_reads.map(|r| r >= th.page_reads));
    if pr.2 > 0 && pr.0 >= th.min_frac && mem.0 < th.min_frac {
        out.push(Finding { title: "Possible hard-fault (paging) activity", evidence: format!("{}/{} samples with page reads >= {:.0}/s (avg {})", pr.1, pr.2, th.page_reads, nf(avg(w, |s| s.page_reads), 0, "/s")), hint: "Hard faults also read game files/DLLs, not only the pagefile. Check the disk card next." });
    }
    // Disk findings need a VERIFIED volume (Sample.vol is only set when the PDH instance was confirmed). Latency from an unknown volume is
    // never attributed to the game drive: it gets its own, explicitly unverified finding.
    let dk = frac(w, |s| s.disk_lat_ms.and_then(|l| s.vol.map(|_| l >= th.disk_ms)));
    if dk.2 > 0 && dk.0 >= th.min_frac {
        let io = nf(avg(w, |s| s.game_io_kbs), 0, " KB/s");
        let drive = w.iter().rev().find_map(|s| s.vol).map(|v| format!("{}:", v)).unwrap_or_default();
        out.push(Finding { title: "Possible storage stall", evidence: format!("{}/{} samples with read latency >= {:.0} ms on the verified game drive {} (avg {}, queue {}), game I/O avg {}", dk.1, dk.2, th.disk_ms, drive, nf(avg(w, |s| s.disk_lat_ms), 1, " ms"), nf(avg(w, |s| s.disk_queue), 1, ""), io), hint: "If the game is on an HDD, try moving it to the SSD with Steam > Properties > Installed Files > Move." });
    } else {
        let un = frac(w, |s| if s.vol.is_none() { s.disk_lat_ms.map(|l| l >= th.disk_ms) } else { None });
        if un.2 > 0 && un.0 >= th.min_frac {
            out.push(Finding { title: "Disk latency seen, game drive unverified", evidence: format!("{}/{} samples with read latency >= {:.0} ms, but the sampled volume was never verified as the game drive (avg {})", un.1, un.2, th.disk_ms, nf(avg(w, |s| s.disk_lat_ms), 1, " ms")), hint: "Not attributed to the game. Re-record with the game running so the drive can be verified." });
        }
    }
    let core = frac(w, |s| s.max_core.map(|c| c >= th.core_pct && s.gpu_util.map(|g| g < 70.0).unwrap_or(true)));
    if core.2 > 0 && core.0 >= th.min_frac {
        out.push(Finding { title: "Possible CPU limit (one busy core)", evidence: format!("{}/{} samples with a core >= {:.0}% while GPU was not saturated (avg total CPU {}, game CPU {})", core.1, core.2, th.core_pct, nf(avg(w, |s| s.cpu), 0, "%"), nf(avg(w, |s| s.game_cpu), 0, "%")), hint: "Typical for simulation-heavy games (Project Zomboid). Fewer zombies/mods or lower population settings help more than Windows tweaks." });
    }
    let gp = frac(w, |s| s.gpu_util.map(|g| g >= th.gpu_pct));
    if gp.2 > 0 && gp.0 >= th.min_frac {
        out.push(Finding { title: "Possible GPU limit", evidence: format!("{}/{} samples with game 3D engine >= {:.0}% (avg {})", gp.1, gp.2, th.gpu_pct, nf(avg(w, |s| s.gpu_util), 0, "%")), hint: "Lower resolution/effects; on an iGPU, texture compression and a frame cap help." });
    }
    let bg = frac(w, |s| s.top_other_cpu.map(|c| c >= th.other_cpu));
    if bg.2 > 0 && bg.0 >= th.min_frac {
        out.push(Finding { title: "Possible background contention", evidence: format!("{}/{} samples where another app used >= {:.0}% CPU", bg.1, bg.2, th.other_cpu), hint: "Review that app (it is never closed automatically)." });
    }
    // Nothing usable at all in the window (no pressure counter AND no CPU/RAM/commit): that is NOT "no pressure".
    if out.is_empty() && [mem.2, pr.2, dk.2, core.2, gp.2, bg.2].iter().all(|&n| n == 0) && avg(w, |s| s.cpu).is_none() && avg(w, |s| s.avail_mb.map(|a| a as f32)).is_none() && avg(w, |s| s.commit_pct).is_none() {
        let un = frac(w, |s| if s.vol.is_none() { s.disk_lat_ms.map(|_| true) } else { None }).2;
        let extra = if un > 0 { " Disk latency exists but its drive was never verified, so it is not used." } else { "" };
        out.push(Finding { title: "Insufficient sensor data", evidence: format!("{} samples, but no usable memory, paging, disk, CPU-core, GPU or background-CPU counters in the window.{}", w.len(), extra), hint: "No bottleneck can be ruled in or out from this window. Check the reasons shown on the Live Session graphs (counter still starting, access denied, game drive not verified)." });
    }
    if out.is_empty() {
        out.push(Finding { title: "No sustained pressure in these counters", evidence: format!("{} samples: avg CPU {}, avail {}, commit {}", w.len(), nf(avg(w, |s| s.cpu), 0, "%"), nf(avg(w, |s| s.avail_mb.map(|a| a as f32)), 0, " MB"), nf(avg(w, |s| s.commit_pct), 0, "%")), hint: "Causes outside these counters: shader compilation, game logic or Java GC pauses, network, driver. A PresentMon capture shows frame pacing." });
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary { pub samples: usize, pub minutes: f64, pub cpu_avg: Option<f64>, pub game_cpu_p95: Option<f64>, pub avail_p5: Option<f64>, pub commit_peak: Option<f64>, pub priv_peak_mb: Option<u64>, pub ws_peak_mb: Option<u64>, pub page_reads_p95: Option<f64>, pub disk_ms_p95: Option<f64>, pub gpu_avg: Option<f64> }
pub fn summarize(v: &[Sample]) -> Summary {
    let col = |f: &dyn Fn(&Sample) -> Option<f64>| -> Vec<f64> { v.iter().filter_map(f).collect() };
    let opt = |x: Vec<f64>, p: f64| if x.is_empty() { None } else { percentile(&x, p) };
    let gpu = col(&|s| s.gpu_util.map(|x| x as f64));
    Summary {
        samples: v.len(),
        minutes: if v.len() > 1 { (v[v.len() - 1].t_ms.saturating_sub(v[0].t_ms)) as f64 / 60000.0 } else { 0.0 },
        cpu_avg: { let c = col(&|s| s.cpu.map(|x| x as f64)); if c.is_empty() { None } else { Some(c.iter().sum::<f64>() / c.len() as f64) } },
        game_cpu_p95: opt(col(&|s| s.game_cpu.map(|x| x as f64)), 95.0),
        avail_p5: opt(col(&|s| s.avail_mb.map(|x| x as f64)), 5.0),
        commit_peak: col(&|s| s.commit_pct.map(|x| x as f64)).into_iter().fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.max(b)))),
        priv_peak_mb: v.iter().filter_map(|s| s.game_priv_mb).max(),
        ws_peak_mb: v.iter().filter_map(|s| s.game_ws_mb).max(),
        page_reads_p95: opt(col(&|s| s.page_reads.map(|x| x as f64)), 95.0),
        disk_ms_p95: opt(col(&|s| s.disk_lat_ms.map(|x| x as f64)), 95.0),
        gpu_avg: if gpu.is_empty() { None } else { Some(gpu.iter().sum::<f64>() / gpu.len() as f64) },
    }
}

#[cfg(test)]
mod t {
    use super::*;
    fn base(i: u64) -> Sample { Sample { t_ms: i * 1000, vol: Some('C'), cpu: Some(30.0), max_core: Some(50.0), avail_mb: Some(6000), commit_pct: Some(50.0), page_reads: Some(5.0), disk_lat_ms: Some(2.0), gpu_util: Some(40.0), ..Default::default() } }
    #[test]
    fn ring_is_bounded() {
        let mut r = Ring::new(60);
        for i in 0..1000 { r.push(base(i)); }
        assert_eq!(r.len(), 60);
        assert_eq!(r.last_n(10).len(), 10);
        assert_eq!(r.last_n(10)[9].t_ms, 999_000);
        assert_eq!(r.last_n(500).len(), 60);
    }
    #[test]
    fn percentiles() {
        let v: Vec<f64> = (1..=100).map(|x| x as f64).collect();
        assert_eq!(percentile(&v, 50.0), Some(50.5));
        assert_eq!(percentile(&v, 0.0), Some(1.0));
        assert_eq!(percentile(&v, 100.0), Some(100.0));
        assert!((percentile(&v, 99.0).unwrap() - 99.01).abs() < 1e-9);
        assert_eq!(percentile(&[], 50.0), None);
    }
    #[test]
    fn frames() {
        let mut ft = vec![10.0; 990];
        ft.extend(vec![50.0; 10]);
        let s = frame_stats(&ft).unwrap();
        assert_eq!(s.frames, 1000);
        assert!((s.low1 - 20.0).abs() < 1e-9); // worst 1% = 50 ms -> 20 fps
        assert!((s.p50 - 10.0).abs() < 1e-9);
        assert!((s.avg_fps - 1000.0 * 1000.0 / 10400.0).abs() < 1e-6);
        assert!(frame_stats(&[16.0; 50]).is_none());
        let b = FrameStats { p95: s.p95 * 1.01, low1: s.low1 * 0.99, ..s };
        assert!(compare_frames(&s, &b, 3.0).starts_with("Inconclusive"));
        let c = FrameStats { p95: s.p95 * 0.7, low1: s.low1 * 1.4, ..s };
        assert!(compare_frames(&s, &c, 3.0).starts_with("B looks smoother"));
    }
    #[test]
    fn quiet_window_gives_no_false_bottleneck() {
        let w: Vec<Sample> = (0..20).map(base).collect();
        let f = diagnose(&w, &Thresholds::default());
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].title, "No sustained pressure in these counters");
    }
    #[test]
    fn single_spike_is_not_a_finding() {
        let mut w: Vec<Sample> = (0..20).map(base).collect();
        w[10].disk_lat_ms = Some(400.0);
        w[11].max_core = Some(100.0);
        w[12].avail_mb = Some(100); w[12].commit_pct = Some(99.0); w[12].page_reads = Some(900.0);
        let f = diagnose(&w, &Thresholds::default());
        assert_eq!(f[0].title, "No sustained pressure in these counters");
    }
    #[test]
    fn sustained_memory_pressure() {
        let w: Vec<Sample> = (0..20).map(|i| { let mut s = base(i); if i > 6 { s.avail_mb = Some(400); s.commit_pct = Some(93.0); s.page_reads = Some(600.0); } s }).collect();
        let f = diagnose(&w, &Thresholds::default());
        assert!(f.iter().any(|x| x.title == "Possible memory pressure"));
        assert!(!f.iter().any(|x| x.title == "Possible hard-fault (paging) activity")); // folded into memory pressure
        assert!(f[0].evidence.contains("samples"));
    }
    #[test]
    fn sustained_disk_and_cpu() {
        let w: Vec<Sample> = (0..20).map(|i| { let mut s = base(i); s.disk_lat_ms = Some(60.0); s.max_core = Some(99.0); s.gpu_util = Some(30.0); s }).collect();
        let f: Vec<&str> = diagnose(&w, &Thresholds::default()).iter().map(|x| x.title).collect();
        assert!(f.contains(&"Possible storage stall"));
        assert!(f.contains(&"Possible CPU limit (one busy core)"));
        assert!(!f.contains(&"Possible GPU limit"));
    }
    #[test]
    fn missing_counters_are_not_zero() {
        let w: Vec<Sample> = (0..20).map(|i| Sample { t_ms: i * 1000, cpu: Some(20.0), avail_mb: Some(5000), commit_pct: Some(40.0), ..Default::default() }).collect();
        let f = diagnose(&w, &Thresholds::default());
        assert_eq!(f[0].title, "No sustained pressure in these counters");
        let s = summarize(&w);
        assert_eq!(s.page_reads_p95, None);
        assert_eq!(s.gpu_avg, None);
        assert!((s.minutes - 19.0 / 60.0).abs() < 1e-9);
    }
    #[test]
    fn csv_line_has_all_columns() {
        let c = base(1).csv();
        assert_eq!(c.split(',').count(), Sample::HEADER.split(',').count());
    }
    #[test] fn csv_v2_roundtrip_keeps_real_zero_and_missing() {
        let s = Sample { t_ms: 5000, cpu: Some(0.0), avail_mb: Some(0), commit_pct: None, dpc_pct: Some(1.5), vol: Some('D'), fg: true, ..Default::default() };
        assert_eq!(Sample::HEADER.split(',').count(), 20); assert_eq!(s.csv().split(',').count(), 20);
        let r = Sample::from_csv(&s.csv()).unwrap();
        assert_eq!((r.cpu, r.avail_mb, r.commit_pct, r.vol, r.dpc_pct), (Some(0.0), Some(0), None, Some('D'), Some(1.5))); assert!(r.fg && !r.mark);
        assert!(Sample::from_csv(&s.csv().replace(",D", ",DD")).is_none());
    }
    #[test] fn csv_v1_legacy_rows_still_load() {
        assert_eq!(Sample::HEADER_V1.split(',').count(), 16); assert!(Sample::HEADER.starts_with(Sample::HEADER_V1));
        let r = Sample::from_csv("12000,35.2,70.0,40.1,3000,61.5,2500,2400,5.0,2.0,0.1,55.0,100.0,3.0,1,0").unwrap();
        assert_eq!((r.avail_mb, r.vol, r.dpc_pct, r.cpu), (Some(3000), None, None, Some(35.2))); assert!(r.fg && !r.mark);
        let z = Sample::from_csv("1000,0.0,,,0,0.0,,,,,,,,,0,0").unwrap(); // old zero-fill for a failed read
        assert_eq!((z.avail_mb, z.commit_pct, z.cpu), (None, None, Some(0.0)));
        assert!(Sample::from_csv("1,2,3").is_none() && Sample::from_csv("").is_none());
    }
    #[test] fn summary_without_data_is_none_not_zero() {
        let s = summarize(&vec![Sample { t_ms: 1, ..Default::default() }; 3]);
        assert_eq!((s.cpu_avg, s.avail_p5, s.commit_peak), (None, None, None));
    }
    #[test] fn unavailable_memory_never_creates_a_pressure_finding() {
        let w: Vec<Sample> = (0..20).map(|i| Sample { t_ms: i * 1000, page_reads: Some(900.0), ..Default::default() }).collect();
        assert!(!diagnose(&w, &Thresholds::default()).iter().any(|f| f.title == "Possible memory pressure"));
    }
    #[test] fn evidence_never_prints_missing_averages_as_zero() {
        // Only page_reads exists: the quiet-window summary has no CPU/RAM/commit data at all.
        let w: Vec<Sample> = (0..20).map(|i| Sample { t_ms: i * 1000, page_reads: Some(5.0), ..Default::default() }).collect();
        let f = diagnose(&w, &Thresholds::default());
        assert_eq!(f[0].title, "No sustained pressure in these counters");
        assert_eq!(f[0].evidence, "20 samples: avg CPU n/a, avail n/a, commit n/a");
        // Disk stall with no game I/O or queue counters: those fields must say n/a, the real latency stays numeric.
        let w: Vec<Sample> = (0..20).map(|i| Sample { t_ms: i * 1000, disk_lat_ms: Some(60.0), vol: Some('D'), ..Default::default() }).collect();
        let e = diagnose(&w, &Thresholds::default()).into_iter().find(|f| f.title == "Possible storage stall").unwrap().evidence;
        assert!(e.contains("avg 60.0 ms, queue n/a") && e.ends_with("game I/O avg n/a"), "{e}");
        // CPU limit with no total/game CPU counters.
        let w: Vec<Sample> = (0..20).map(|i| Sample { t_ms: i * 1000, max_core: Some(99.0), ..Default::default() }).collect();
        let e = diagnose(&w, &Thresholds::default()).into_iter().find(|f| f.title == "Possible CPU limit (one busy core)").unwrap().evidence;
        assert!(e.contains("avg total CPU n/a, game CPU n/a"), "{e}");
    }
    #[test] fn legitimate_zero_averages_still_print_as_zero() {
        let w: Vec<Sample> = (0..20).map(|i| Sample { t_ms: i * 1000, cpu: Some(0.0), avail_mb: Some(5000), commit_pct: Some(0.0), ..Default::default() }).collect();
        assert_eq!(diagnose(&w, &Thresholds::default())[0].evidence, "20 samples: avg CPU 0%, avail 5000 MB, commit 0%");
    }
    #[test] fn insufficient_data_is_distinct_from_no_pressure_and_from_verified_findings() {
        let none: Vec<Sample> = (0..20).map(|i| Sample { t_ms: i * 1000, ..Default::default() }).collect();
        assert_eq!(diagnose(&none, &Thresholds::default())[0].title, "Insufficient sensor data");
        let unv: Vec<Sample> = (0..20).map(|i| Sample { t_ms: i * 1000, disk_lat_ms: Some(2.0), ..Default::default() }).collect(); // quiet but unverified drive
        let f = diagnose(&unv, &Thresholds::default()); assert_eq!(f[0].title, "Insufficient sensor data"); assert!(f[0].evidence.contains("never verified"));
        let quiet: Vec<Sample> = (0..20).map(base).collect(); assert_eq!(diagnose(&quiet, &Thresholds::default())[0].title, "No sustained pressure in these counters");
        let stall: Vec<Sample> = (0..20).map(|i| Sample { disk_lat_ms: Some(80.0), ..base(i) }).collect();
        assert!(diagnose(&stall, &Thresholds::default()).iter().any(|f| f.title == "Possible storage stall")); // verified (vol Some) + measured
    }
    #[test] fn unverified_volume_never_yields_a_verified_disk_finding() {
        let w: Vec<Sample> = (0..20).map(|i| Sample { t_ms: i * 1000, disk_lat_ms: Some(80.0), ..Default::default() }).collect(); // vol None
        let f = diagnose(&w, &Thresholds::default());
        assert!(!f.iter().any(|x| x.title == "Possible storage stall"));
        let u = f.iter().find(|x| x.title == "Disk latency seen, game drive unverified").expect("explicit unverified finding");
        assert!(u.evidence.contains("never verified") && u.hint.starts_with("Not attributed"));
        let v: Vec<Sample> = w.iter().map(|s| Sample { vol: Some('D'), ..*s }).collect();
        let fv = diagnose(&v, &Thresholds::default());
        assert!(fv.iter().any(|x| x.title == "Possible storage stall" && x.evidence.contains("verified game drive D:")));
        assert!(!fv.iter().any(|x| x.title.contains("unverified")));
    }
    #[test] fn fmt_mb_reports_unavailable_not_zero() { assert_eq!(fmt_mb(None), "unavailable"); assert_eq!(fmt_mb(Some(0)), "0 MB"); }
}
