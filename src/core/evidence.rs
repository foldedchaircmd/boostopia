//! Versioned, local-first session evidence and reproducible run fingerprints.
//!
//! The fingerprint groups sessions with the same game, hardware and recorded Boostopia configuration.
//! It is an identifier, NOT a cryptographic signature or proof of integrity.

use super::diag::{self, Finding, Sample};

pub const FORMAT_ID: &str = "org.boostopia.session-evidence";
pub const FORMAT_VERSION: u32 = 2;
pub const FINGERPRINT_ALGORITHM: &str = "fnv1a-128-v1";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionProfile {
    /// Saved Boostopia preferences at capture start; these do not assert that the
    /// corresponding Windows operation succeeded or remained active.
    pub auto_boost_enabled: bool,
    pub high_performance_plan_enabled: bool,
    pub above_normal_priority_enabled: bool,
    pub lower_background_priority_enabled: bool,
    pub pause_windows_search_enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionContext {
    pub session_id: String,
    pub started_unix: i64,
    pub game_name: String,
    /// Kept in memory for matching, but the full path is never exported.
    pub game_executable: String,
    pub game_source: String,
    pub game_file_size_bytes: Option<u64>,
    pub game_file_modified_unix: Option<i64>,
    pub run_fingerprint: String,
    pub os: String,
    pub cpu: String,
    pub logical_cores: Option<u32>,
    pub ram_total_bytes: Option<u64>,
    pub gpus: Vec<String>,
    pub display: Option<String>,
    pub power_plan: Option<String>,
    pub game_volume: Option<char>,
    pub configured_profile: SessionProfile,
}

impl SessionContext {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        started_unix: i64,
        game_name: &str,
        game_executable: &str,
        game_source: &str,
        game_file_size_bytes: Option<u64>,
        game_file_modified_unix: Option<i64>,
        os: &str,
        cpu: &str,
        logical_cores: Option<u32>,
        ram_total_bytes: Option<u64>,
        gpus: &[String],
        display: Option<&str>,
        power_plan: Option<&str>,
        game_volume: Option<char>,
        profile: SessionProfile,
    ) -> SessionContext {
        let fingerprint = run_fingerprint(
            game_name, game_executable, game_source, game_file_size_bytes, game_file_modified_unix, os, cpu, logical_cores,
            ram_total_bytes, gpus, display, power_plan, game_volume, &profile,
        );
        let short_id = fingerprint.split_once(':').map(|(_, id)| id.chars().take(8).collect::<String>()).unwrap_or_else(|| "unknown".into());
        let session_id = format!("{}-{}", started_unix, short_id);
        SessionContext {
            session_id,
            started_unix,
            game_name: game_name.to_string(),
            game_executable: game_executable.to_string(),
            game_source: game_source.to_string(),
            game_file_size_bytes,
            game_file_modified_unix,
            run_fingerprint: fingerprint,
            os: os.to_string(),
            cpu: cpu.to_string(),
            logical_cores,
            ram_total_bytes,
            gpus: gpus.to_vec(),
            display: display.map(str::to_string),
            power_plan: power_plan.map(str::to_string),
            game_volume,
            configured_profile: profile,
        }
    }
}

/// Stable, length-delimited FNV-1a 128-bit grouping key. Sorted GPU names make the
/// result independent of DXGI enumeration order. Session times and usernames are excluded;
/// executable size and modification time are included as non-cryptographic build hints.
#[allow(clippy::too_many_arguments)]
pub fn run_fingerprint(
    game_name: &str,
    game_executable: &str,
    game_source: &str,
    game_file_size_bytes: Option<u64>,
    game_file_modified_unix: Option<i64>,
    os: &str,
    cpu: &str,
    logical_cores: Option<u32>,
    ram_total_bytes: Option<u64>,
    gpus: &[String],
    display: Option<&str>,
    power_plan: Option<&str>,
    game_volume: Option<char>,
    profile: &SessionProfile,
) -> String {
    let mut gpu_keys: Vec<String> = gpus.iter().map(|g| normalize(g)).collect();
    gpu_keys.sort();
    let fields = vec![
        normalize(game_name),
        normalize(basename(game_executable)),
        normalize(game_source),
        game_file_size_bytes.map(|v| v.to_string()).unwrap_or_default(),
        game_file_modified_unix.map(|v| v.to_string()).unwrap_or_default(),
        normalize(os),
        normalize(cpu),
        logical_cores.map(|v| v.to_string()).unwrap_or_default(),
        ram_total_bytes.map(|v| v.to_string()).unwrap_or_default(),
        gpu_keys.join("\n"),
        display.map(normalize).unwrap_or_default(),
        power_plan.map(normalize).unwrap_or_default(),
        game_volume.map(|v| v.to_ascii_uppercase().to_string()).unwrap_or_default(),
        bool_field(profile.auto_boost_enabled),
        bool_field(profile.high_performance_plan_enabled),
        bool_field(profile.above_normal_priority_enabled),
        bool_field(profile.lower_background_priority_enabled),
        bool_field(profile.pause_windows_search_enabled),
    ];
    let mut canonical = Vec::new();
    for field in fields {
        canonical.extend_from_slice(&(field.len() as u64).to_le_bytes());
        canonical.extend_from_slice(field.as_bytes());
    }
    let mut hash: u128 = 0x6c62272e07bb014262b821756295c58d;
    const PRIME: u128 = 0x0000000001000000000000000000013b;
    for byte in canonical {
        hash ^= byte as u128;
        hash = hash.wrapping_mul(PRIME);
    }
    format!("{}:{:032x}", FINGERPRINT_ALGORITHM, hash)
}

fn normalize(value: &str) -> String { value.trim().to_lowercase() }
fn bool_field(value: bool) -> String { if value { "1" } else { "0" }.to_string() }
fn basename(path: &str) -> &str { path.rsplit(['\\', '/']).next().unwrap_or(path) }

/// RFC 8259-compatible JSON string escaping, including all control characters.
pub fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c <= '\u{1f}' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_opt_string(value: Option<&str>) -> String {
    value.map(json_string).unwrap_or_else(|| "null".into())
}
fn json_u64(value: Option<u64>) -> String {
    value.map(|v| v.to_string()).unwrap_or_else(|| "null".into())
}
fn json_u32(value: Option<u32>) -> String {
    value.map(|v| v.to_string()).unwrap_or_else(|| "null".into())
}
fn json_f32(value: Option<f32>) -> String {
    value.filter(|v| v.is_finite()).map(|v| format!("{:.4}", v)).unwrap_or_else(|| "null".into())
}
fn json_f64(value: Option<f64>) -> String {
    value.filter(|v| v.is_finite()).map(|v| format!("{:.4}", v)).unwrap_or_else(|| "null".into())
}
fn json_array_strings(values: &[String]) -> String {
    format!("[{}]", values.iter().map(|v| json_string(v)).collect::<Vec<_>>().join(","))
}
fn json_sample(sample: &Sample) -> String {
    format!(
        "{{\"t_ms\":{},\"cpu_pct\":{},\"max_core_pct\":{},\"game_cpu_pct\":{},\"available_mb\":{},\"commit_pct\":{},\"game_working_set_mb\":{},\"game_private_mb\":{},\"page_reads_per_sec\":{},\"volume_read_latency_ms\":{},\"volume_queue_length\":{},\"gpu_3d_pct\":{},\"game_io_kb_per_sec\":{},\"top_other_cpu_pct\":{},\"foreground\":{},\"marked\":{},\"dpc_time_pct\":{},\"interrupt_time_pct\":{},\"volume_write_latency_ms\":{},\"volume\":{}}}",
        sample.t_ms, json_f32(sample.cpu), json_f32(sample.max_core), json_f32(sample.game_cpu),
        json_u64(sample.avail_mb), json_f32(sample.commit_pct), json_u64(sample.game_ws_mb),
        json_u64(sample.game_priv_mb), json_f32(sample.page_reads), json_f32(sample.disk_lat_ms),
        json_f32(sample.disk_queue), json_f32(sample.gpu_util), json_f32(sample.game_io_kbs),
        json_f32(sample.top_other_cpu), sample.fg, sample.mark, json_f32(sample.dpc_pct),
        json_f32(sample.int_pct), json_f32(sample.disk_write_ms),
        sample.vol.map(|v| json_string(&v.to_string())).unwrap_or_else(|| "null".into())
    )
}

/// Produces the portable evidence document. Paths and account identifiers are not exported.
/// Empty or unavailable readings remain JSON null; they are never turned into zero.
pub fn to_json(
    context: &SessionContext,
    ended_unix: Option<i64>,
    samples: &[Sample],
    findings: &[Finding],
    related_events: &[String],
) -> String {
    let summary = diag::summarize(samples);
    let gpu_json = json_array_strings(&context.gpus);
    let findings_json = findings.iter().map(|finding| format!(
        "{{\"title\":{},\"evidence\":{},\"interpretation\":{}}}",
        json_string(&finding.title), json_string(&finding.evidence), json_string(&finding.hint)
    )).collect::<Vec<_>>().join(",");
    let samples_json = samples.iter().map(json_sample).collect::<Vec<_>>().join(",");
    format!(
        concat!(
            "{{\n",
            "  \"format\":{},\n",
            "  \"schema_version\":{},\n",
            "  \"producer\":{{\"name\":\"Boostopia\",\"version\":{}}},\n",
            "  \"session\":{{\"id\":{},\"started_unix\":{},\"ended_unix\":{},\"game\":{{\"name\":{},\"executable\":{},\"source\":{},\"file_size_bytes\":{},\"file_modified_unix\":{},\"volume\":{}}},\n",
            "    \"fingerprint\":{{\"algorithm\":{},\"value\":{}}},\n",
            "    \"hardware\":{{\"os\":{},\"cpu\":{},\"logical_cores\":{},\"ram_total_bytes\":{},\"gpus\":{},\"display\":{},\"power_plan\":{}}},\n",
            "    \"configured_profile\":{{\"auto_boost_enabled\":{},\"high_performance_plan_enabled\":{},\"above_normal_priority_enabled\":{},\"lower_background_priority_enabled\":{},\"pause_windows_search_enabled\":{}}}}},\n",
            "  \"capture\":{{\"sample_schema_version\":{},\"sample_count\":{},\"summary\":{{\"minutes\":{},\"cpu_average_pct\":{},\"game_cpu_p95_pct\":{},\"available_ram_p5_mb\":{},\"commit_peak_pct\":{},\"game_private_peak_mb\":{},\"game_working_set_peak_mb\":{},\"page_reads_p95\":{},\"volume_read_latency_p95_ms\":{},\"gpu_3d_average_pct\":{}}},\n",
            "    \"samples\":[{}]}},\n",
            "  \"findings\":[{}],\n",
            "  \"related_events\":{}\n",
            "}}\n"
        ),
        json_string(FORMAT_ID), FORMAT_VERSION, json_string(env!("CARGO_PKG_VERSION")),
        json_string(&context.session_id), context.started_unix,
        ended_unix.map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
        json_string(&context.game_name), json_string(basename(&context.game_executable)),
        json_string(&context.game_source),
        json_u64(context.game_file_size_bytes),
        context.game_file_modified_unix.map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
        context.game_volume.map(|v| json_string(&v.to_string())).unwrap_or_else(|| "null".into()),
        json_string(FINGERPRINT_ALGORITHM), json_string(&context.run_fingerprint),
        json_string(&context.os), json_string(&context.cpu),
        json_u32(context.logical_cores), json_u64(context.ram_total_bytes), gpu_json,
        json_opt_string(context.display.as_deref()), json_opt_string(context.power_plan.as_deref()),
        context.configured_profile.auto_boost_enabled, context.configured_profile.high_performance_plan_enabled,
        context.configured_profile.above_normal_priority_enabled, context.configured_profile.lower_background_priority_enabled,
        context.configured_profile.pause_windows_search_enabled,
        Sample::SCHEMA, summary.samples, json_f64(Some(summary.minutes)),
        json_f64(summary.cpu_avg),
        json_f64(summary.game_cpu_p95),
        json_u64(summary.avail_p5.map(|v| v.max(0.0) as u64)),
        json_f64(summary.commit_peak),
        json_u64(summary.priv_peak_mb), json_u64(summary.ws_peak_mb),
        json_f64(summary.page_reads_p95),
        json_f64(summary.disk_ms_p95),
        json_f64(summary.gpu_avg),
        samples_json, findings_json, json_array_strings(related_events)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(profile: SessionProfile) -> SessionContext {
        SessionContext::new(
            1_700_000_000, "Example Game", "C:\\Games\\Example\\game.exe", "steam:123", Some(123456), Some(1_700_000_000),
            "Windows 11 build 26100", "Example CPU", Some(16), Some(32 * 1024 * 1024 * 1024),
            &["GPU B".into(), "GPU A".into()], Some("1920x1080 @ 144 Hz"),
            Some("Balanced"), Some('D'), profile,
        )
    }

    #[test]
    fn run_fingerprint_is_stable_and_ignores_gpu_enumeration_order() {
        let profile = SessionProfile::default();
        let a = context(profile.clone());
        let forward = vec!["GPU B".to_string(), "GPU A".to_string()];
        let reverse = vec!["GPU A".to_string(), "GPU B".to_string()];
        let fingerprint = |gpus: &[String]| run_fingerprint(
            "Example Game", "C:\\Games\\Example\\game.exe", "steam:123", Some(123456), Some(1_700_000_000),
            "Windows 11 build 26100", "Example CPU", Some(16),
            Some(32 * 1024 * 1024 * 1024), gpus, Some("1920x1080 @ 144 Hz"),
            Some("Balanced"), Some('D'), &profile,
        );
        assert_eq!(a.run_fingerprint, fingerprint(&forward));
        assert_eq!(fingerprint(&forward), fingerprint(&reverse));
        assert!(a.run_fingerprint.starts_with("fnv1a-128-v1:"));
        assert_eq!(a.run_fingerprint.len(), "fnv1a-128-v1:".len() + 32);
    }

    #[test]
    fn run_fingerprint_does_not_encode_full_user_or_install_path() {
        let profile = SessionProfile::default();
        let make = |path: &str| run_fingerprint(
            "Example Game", path, "steam:123",
            Some(123456), Some(1_700_000_000),
            "Windows 11 build 26100", "Example CPU", Some(16),
            Some(32 * 1024 * 1024 * 1024), &["GPU A".into()], Some("1920x1080 @ 144 Hz"),
            Some("Balanced"), Some('D'), &profile,
        );
        assert_eq!(
            make("C:\\Users\\Alice\\Games\\Example\\game.exe"),
            make("D:\\SteamLibrary\\Example\\game.exe")
        );
    }

    #[test]
    fn run_fingerprint_changes_when_profile_hardware_or_game_build_metadata_changes() {
        let baseline = context(SessionProfile::default());
        let mut changed_profile = SessionProfile::default();
        changed_profile.above_normal_priority_enabled = true;
        assert_ne!(baseline.run_fingerprint, context(changed_profile).run_fingerprint);

        let profile = SessionProfile::default();
        let base = run_fingerprint(
            "Example Game", "C:\\Games\\Example\\game.exe", "steam:123",
            Some(123456), Some(1_700_000_000),
            "Windows 11 build 26100", "Example CPU", Some(16),
            Some(32 * 1024 * 1024 * 1024), &["GPU A".into()], Some("1920x1080 @ 144 Hz"),
            Some("Balanced"), Some('D'), &profile,
        );
        let size_changed = run_fingerprint(
            "Example Game", "C:\\Games\\Example\\game.exe", "steam:123",
            Some(123457), Some(1_700_000_000),
            "Windows 11 build 26100", "Example CPU", Some(16),
            Some(32 * 1024 * 1024 * 1024), &["GPU A".into()], Some("1920x1080 @ 144 Hz"),
            Some("Balanced"), Some('D'), &profile,
        );
        let modified_changed = run_fingerprint(
            "Example Game", "C:\\Games\\Example\\game.exe", "steam:123",
            Some(123456), Some(1_700_000_001),
            "Windows 11 build 26100", "Example CPU", Some(16),
            Some(32 * 1024 * 1024 * 1024), &["GPU A".into()], Some("1920x1080 @ 144 Hz"),
            Some("Balanced"), Some('D'), &profile,
        );
        assert_ne!(base, size_changed);
        assert_ne!(base, modified_changed);
    }

    #[test]
    fn json_escaping_handles_quotes_slashes_and_control_characters() {
        assert_eq!(json_string("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
        assert_eq!(json_string("\u{1f}"), "\"\\u001f\"");
    }

    #[test]
    fn non_finite_sample_and_summary_values_are_serialized_as_null() {
        let c = context(SessionProfile::default());
        let sample = Sample {
            cpu: Some(f32::NAN),
            game_cpu: Some(f32::INFINITY),
            gpu_util: Some(f32::NEG_INFINITY),
            ..Default::default()
        };
        let doc = to_json(&c, Some(1_700_000_060), &[sample], &[], &[]);
        assert!(doc.contains("\"cpu_pct\":null"));
        assert!(doc.contains("\"game_cpu_pct\":null"));
        assert!(doc.contains("\"gpu_3d_pct\":null"));
        assert!(doc.contains("\"cpu_average_pct\":null"));
        assert!(doc.contains("\"gpu_3d_average_pct\":null"));
        assert!(!doc.contains(":NaN"));
        assert!(!doc.contains(":inf"));
        assert!(super::super::parse::json_balanced(&doc));
    }

    #[test]
    fn evidence_document_is_versioned_redacted_and_keeps_missing_values_null() {
        let c = context(SessionProfile::default());
        let doc = to_json(&c, Some(1_700_000_060), &[Sample::default()], &[], &[]);
        assert!(doc.contains(FORMAT_ID));
        assert!(doc.contains("\"schema_version\":2"));
        assert!(doc.contains("\"executable\":\"game.exe\""));
        assert!(!doc.contains("C:\\\\Games"));
        assert!(doc.contains("\"cpu_pct\":null"));
        assert!(doc.contains("\"available_mb\":null"));
        assert!(doc.contains("\"sample_count\":1"));
        assert!(doc.contains("\"file_size_bytes\":123456"));
        assert!(doc.contains("\"file_modified_unix\":1700000000"));
        assert!(doc.contains("\"configured_profile\""));
        assert!(!doc.contains("\"effective_profile\""));
        assert!(super::super::parse::json_balanced(&doc));
    }
}
