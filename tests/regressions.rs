use std::{fs, process::Command, time::Duration};

use sec_cli::sec::{
    cache_stats, clear_cache, daily::parse_master_index, diff::diff_section_text, present,
    prune_cache, timeline::classify_event,
};
use serde_json::Value;

fn sec_bin() -> &'static str {
    env!("CARGO_BIN_EXE_sec")
}

#[test]
fn parses_sanitized_daily_master_index_fixture() {
    let raw = include_str!("fixtures/daily_master.idx");
    let rows = parse_master_index(raw).expect("parse fixture");
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].cik, 1045810);
    assert_eq!(rows[0].form, "10-K");
    assert_eq!(rows[1].accession.as_deref(), Some("0000320193-26-000099"));
    assert_eq!(rows[2].form, "13F-HR/A");
}

#[test]
fn sanitized_efts_fixture_has_mixed_sequence_types() {
    let raw = include_str!("fixtures/efts_response.json");
    let parsed: Value = serde_json::from_str(raw).unwrap();
    let hits = parsed["hits"]["hits"].as_array().unwrap();
    assert!(hits[0]["_source"]["sequence"].is_string());
    assert!(hits[1]["_source"]["sequence"].is_number());
}

#[test]
fn doctor_offline_and_cache_commands_work_end_to_end() {
    let cache_dir = std::env::temp_dir().join(format!("sec-cli-reg-cache-{}", std::process::id()));
    let _ = fs::remove_dir_all(&cache_dir);
    fs::create_dir_all(&cache_dir).unwrap();
    fs::write(cache_dir.join("entry.json"), b"{}").unwrap();

    let stats = cache_stats(&cache_dir).unwrap();
    assert_eq!(stats.file_count, 1);
    assert_eq!(stats.total_bytes, 2);

    // Non-expired file is kept on prune(60s), removed on clear().
    let kept = prune_cache(&cache_dir, Duration::from_secs(60)).unwrap();
    assert_eq!(kept.removed_files, 0);

    let clear_fail = Command::new(sec_bin())
        .args(["--cache-dir", cache_dir.to_str().unwrap(), "cache", "clear"])
        .output()
        .expect("cache clear without --yes");
    assert!(!clear_fail.status.success());

    let doctor = Command::new(sec_bin())
        .args([
            "--identity",
            "Test User test@example.com",
            "--cache-dir",
            cache_dir.to_str().unwrap(),
            "doctor",
            "--offline",
        ])
        .output()
        .expect("sec doctor --offline");
    assert!(
        doctor.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&doctor.stderr)
    );
    let doc_json: Value = serde_json::from_slice(&doctor.stdout).unwrap();
    assert!(doc_json["checks"].as_array().unwrap().len() >= 3);

    let cleared = clear_cache(&cache_dir).unwrap();
    assert_eq!(cleared.removed_files, 1);
    assert_eq!(cache_stats(&cache_dir).unwrap().file_count, 0);
    let _ = fs::remove_dir_all(&cache_dir);
}

#[test]
fn timeline_event_classification_and_diff_present_render_cleanly() {
    assert_eq!(classify_event("10-K"), "annual_report");
    assert_eq!(classify_event("10-Q/A"), "quarterly_report");
    assert_eq!(classify_event("8-K"), "current_event");
    assert_eq!(classify_event("4"), "insider_filing");

    let section = diff_section_text(
        "risk-factors",
        Some("Item 1A".to_string()),
        Some("Item 1A".to_string()),
        "New export control restrictions on advanced accelerators affect China revenue.",
        "General macroeconomic conditions may fluctuate over time.",
        Some("https://www.sec.gov/cur".to_string()),
        Some("https://www.sec.gov/prev".to_string()),
        10,
    );
    let report = sec_cli::sec::diff::FilingDiffReport {
        cik: 1,
        company: "SAMPLE CORP".to_string(),
        form: "10-K".to_string(),
        status: "complete".to_string(),
        warnings: Vec::new(),
        current: sec_cli::sec::diff::FilingDiffRef {
            accession: "0001-26-000001".to_string(),
            filing_date: "2026-02-25".to_string(),
            report_date: Some("2026-01-25".to_string()),
            source_url: "https://www.sec.gov/cur".to_string(),
        },
        previous: sec_cli::sec::diff::FilingDiffRef {
            accession: "0001-25-000001".to_string(),
            filing_date: "2025-02-26".to_string(),
            report_date: Some("2025-01-26".to_string()),
            source_url: "https://www.sec.gov/prev".to_string(),
        },
        section_diffs: vec![section],
        metric_deltas: Vec::new(),
        score_deltas: Vec::new(),
        source_urls: vec!["https://www.sec.gov/cur".to_string()],
    };
    let md = present::render_diff_table(&report);
    assert!(md.contains("SAMPLE CORP"));
    assert!(md.contains("Narrative Changes"));
}
