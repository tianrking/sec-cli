use std::{fs, process::Command};

use sec_cli::sec::{
    DcfInputs, FinancialMetricRecord, NumericClaim, compute_dcf, diff::diff_section_text,
    extract_claims_from_text, verify_claims_against_records,
};
use serde_json::{Value, json};

fn sec_bin() -> &'static str {
    env!("CARGO_BIN_EXE_sec")
}

#[test]
fn cli_mcp_setup_print_previews_without_writing() {
    let output = Command::new(sec_bin())
        .args(["mcp", "setup", "--print", "--clients", "cursor"])
        .output()
        .expect("run sec mcp setup --print");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed: Value = serde_json::from_slice(&output.stdout).expect("valid JSON");
    assert_eq!(parsed["mode"], json!("print"));
    assert_eq!(parsed["results"][0]["client"], json!("cursor"));
}

#[test]
fn setup_writes_backs_up_and_protects_conflicts() {
    let dir = std::env::temp_dir().join(format!("sec-cli-int-setup-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let cfg = dir.join("mcp_config.json");
    fs::write(
        &cfg,
        r#"{"mcpServers":{"other":{"command":"echo"},"sec-cli":{"command":"custom","args":["mcp"]}}}"#,
    )
    .unwrap();

    let entry = json!({"command":"/bin/sec","args":["mcp"]});
    let conflict =
        sec_cli::mcp::setup::apply_to_path(&cfg, "antigravity", "mcpServers", &entry, false, false)
            .unwrap();
    assert_eq!(conflict.status, "conflict");

    let updated =
        sec_cli::mcp::setup::apply_to_path(&cfg, "antigravity", "mcpServers", &entry, false, true)
            .unwrap();
    assert_eq!(updated.status, "updated");
    assert!(updated.backup_path.is_some());

    let parsed: Value = serde_json::from_slice(&fs::read(&cfg).unwrap()).unwrap();
    assert_eq!(parsed["mcpServers"]["other"]["command"], json!("echo"));
    assert_eq!(
        parsed["mcpServers"]["sec-cli"]["command"],
        json!("/bin/sec")
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dcf_verify_and_diff_work_deterministically_offline() {
    let dcf = compute_dcf(DcfInputs {
        cik: Some(1045810),
        company: Some("Example Corp".to_string()),
        period_end: Some("2026-01-31".to_string()),
        base_fcf: 1_000_000_000.0,
        cash: Some(500_000_000.0),
        total_debt: Some(200_000_000.0),
        shares: Some(100_000_000.0),
        growth_rate: 0.10,
        terminal_growth: 0.025,
        discount_rate: 0.10,
        years: 5,
        inputs_meta: Vec::new(),
        warnings: Vec::new(),
    })
    .unwrap();
    assert!((dcf.pv_explicit_fcf - 5_000_000_000.0).abs() < 1.0);
    assert_eq!(dcf.sensitivity.len(), 9);
    assert!(dcf.implied_share_price.unwrap() > 100.0);

    let metrics = vec![FinancialMetricRecord {
        cik: 1045810,
        company: Some("Example Corp".to_string()),
        metric: "gross_margin".to_string(),
        category: "profitability".to_string(),
        value: Some(0.75),
        display_value: Some("75.00%".to_string()),
        unit: "ratio".to_string(),
        fiscal_year: Some(2026),
        fiscal_period: Some("FY".to_string()),
        form: Some("10-K".to_string()),
        period_end: Some("2026-01-31".to_string()),
        calculation: "gross_profit / revenue".to_string(),
        components: Vec::new(),
        source_urls: vec![
            "https://www.sec.gov/Archives/edgar/data/1045810/example.htm".to_string(),
        ],
    }];

    let extracted = extract_claims_from_text("毛利率为 75.0%, gross margin 70.0%");
    assert_eq!(extracted.len(), 2);

    let verify = verify_claims_against_records(
        1045810,
        &[
            NumericClaim {
                metric: "gross_margin".to_string(),
                value: 0.75,
                unit: Some("%".to_string()),
                raw_text: None,
            },
            NumericClaim {
                metric: "gross_margin".to_string(),
                value: 0.65,
                unit: Some("%".to_string()),
                raw_text: None,
            },
        ],
        &metrics,
        &[],
        50.0,
    );
    assert_eq!(verify.verified_count, 1);
    assert_eq!(verify.mismatch_count, 1);
    assert_eq!(verify.status, "mismatch");

    let diff = diff_section_text(
        "risk-factors",
        Some("Item 1A".to_string()),
        Some("Item 1A".to_string()),
        "New AI export licensing controls may reduce international datacenter shipments significantly.",
        "Legacy retail channel distribution fluctuations may affect quarterly hardware revenue timing.",
        Some("https://www.sec.gov/new".to_string()),
        Some("https://www.sec.gov/old".to_string()),
        10,
    );
    assert_eq!(diff.added_count, 1);
    assert_eq!(diff.removed_count, 1);
}
