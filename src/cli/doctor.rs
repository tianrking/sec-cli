use std::{path::PathBuf, time::Duration};

use anyhow::Result;
use serde::Serialize;

use sec_cli::sec::{SecClient, cache_stats, resolve_default_cache_dir};

use super::config::{config_path, configured_identity};
use super::system_args::DoctorArgs;

#[derive(Debug, Serialize)]
pub(super) struct DoctorReport {
    pub(super) status: String,
    pub(super) version: String,
    pub(super) checks: Vec<DoctorCheck>,
    pub(super) mcp_clients: Vec<McpClientCheck>,
}

#[derive(Debug, Serialize)]
pub(super) struct DoctorCheck {
    pub(super) name: String,
    pub(super) status: String,
    pub(super) detail: String,
}

#[derive(Debug, Serialize)]
pub(super) struct McpClientCheck {
    pub(super) client: String,
    pub(super) path: String,
    pub(super) detected: bool,
    pub(super) configured: bool,
}

pub(super) async fn run_doctor(
    args: DoctorArgs,
    cli_identity: Option<String>,
    cli_cache_dir: Option<PathBuf>,
) -> Result<DoctorReport> {
    let mut checks = Vec::new();
    let mut any_error = false;
    let mut any_warn = false;

    // 1. Identity check
    let effective_identity = cli_identity
        .or_else(|| std::env::var("EDGAR_IDENTITY").ok())
        .or_else(|| std::env::var("SEC_IDENTITY").ok())
        .or_else(|| configured_identity().ok().flatten())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    match &effective_identity {
        Some(id) if id.contains('@') => checks.push(DoctorCheck {
            name: "identity".to_string(),
            status: "ok".to_string(),
            detail: format!("configured ({id})"),
        }),
        Some(id) => {
            any_warn = true;
            checks.push(DoctorCheck {
                name: "identity".to_string(),
                status: "warn".to_string(),
                detail: format!("set ({id}) but missing contact email recommended by SEC"),
            });
        }
        None => {
            any_error = true;
            checks.push(DoctorCheck {
                name: "identity".to_string(),
                status: "error".to_string(),
                detail: "missing; run `sec config set-identity \"Name email@example.com\"`"
                    .to_string(),
            });
        }
    }

    // 2. Config file check
    let cfg = config_path();
    if cfg.exists() {
        let mode = file_mode_octal(&cfg);
        let ok = mode.as_deref().is_none_or(|m| m == "0600");
        if !ok {
            any_warn = true;
        }
        checks.push(DoctorCheck {
            name: "config_file".to_string(),
            status: if ok { "ok" } else { "warn" }.to_string(),
            detail: format!(
                "{} (mode: {})",
                cfg.display(),
                mode.unwrap_or_else(|| "n/a".to_string())
            ),
        });
    } else {
        checks.push(DoctorCheck {
            name: "config_file".to_string(),
            status: "info".to_string(),
            detail: format!("not created yet ({})", cfg.display()),
        });
    }

    // 3. Cache dir check
    let cache_dir = resolve_default_cache_dir(cli_cache_dir.clone());
    match cache_stats(&cache_dir) {
        Ok(stats) => {
            let mode_ok = stats.dir_mode_octal.as_deref().is_none_or(|m| m == "0700");
            if !mode_ok {
                any_warn = true;
            }
            checks.push(DoctorCheck {
                name: "cache_dir".to_string(),
                status: if mode_ok { "ok" } else { "warn" }.to_string(),
                detail: format!(
                    "{} ({} files, {} bytes, mode: {})",
                    stats.path,
                    stats.file_count,
                    stats.total_bytes,
                    stats
                        .dir_mode_octal
                        .unwrap_or_else(|| "not created".to_string())
                ),
            });
        }
        Err(err) => {
            any_error = true;
            checks.push(DoctorCheck {
                name: "cache_dir".to_string(),
                status: "error".to_string(),
                detail: err.to_string(),
            });
        }
    }

    // 4. Live connectivity checks (skipped when --offline)
    if args.offline {
        checks.push(DoctorCheck {
            name: "sec_connectivity".to_string(),
            status: "skipped".to_string(),
            detail: "skipped (--offline)".to_string(),
        });
    } else if let Some(id) = effective_identity {
        match SecClient::new(id, cli_cache_dir) {
            Ok(client) => {
                let res =
                    tokio::time::timeout(Duration::from_secs(12), client.cik_for_ticker("AAPL"))
                        .await;
                match res {
                    Ok(Ok(cik)) => checks.push(DoctorCheck {
                        name: "sec_edgar".to_string(),
                        status: "ok".to_string(),
                        detail: format!("reachable (resolved AAPL -> CIK {cik})"),
                    }),
                    Ok(Err(err)) => {
                        any_warn = true;
                        checks.push(DoctorCheck {
                            name: "sec_edgar".to_string(),
                            status: "warn".to_string(),
                            detail: err.to_string(),
                        });
                    }
                    Err(_) => {
                        any_warn = true;
                        checks.push(DoctorCheck {
                            name: "sec_edgar".to_string(),
                            status: "warn".to_string(),
                            detail: "timed out contacting SEC EDGAR".to_string(),
                        });
                    }
                }
            }
            Err(err) => {
                any_error = true;
                checks.push(DoctorCheck {
                    name: "sec_edgar".to_string(),
                    status: "error".to_string(),
                    detail: err.to_string(),
                });
            }
        }
    }

    // 5. MCP client config probes
    let mcp_clients = probe_mcp_clients();

    let status = if any_error {
        "error"
    } else if any_warn {
        "warn"
    } else {
        "ok"
    }
    .to_string();

    Ok(DoctorReport {
        status,
        version: env!("CARGO_PKG_VERSION").to_string(),
        checks,
        mcp_clients,
    })
}

fn probe_mcp_clients() -> Vec<McpClientCheck> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let candidates = [
        ("claude-code", "mcpServers", home.join(".claude.json")),
        (
            "cursor",
            "mcpServers",
            home.join(".cursor").join("mcp.json"),
        ),
        (
            "opencode",
            "mcp",
            home.join(".config").join("opencode").join("opencode.json"),
        ),
        (
            "antigravity",
            "mcpServers",
            home.join(".gemini")
                .join("antigravity")
                .join("mcp_config.json"),
        ),
    ];

    candidates
        .into_iter()
        .map(|(client, key, path)| {
            let detected = path.exists() || path.parent().is_some_and(std::path::Path::exists);
            let configured = path
                .exists()
                .then(|| std::fs::read_to_string(&path).ok())
                .flatten()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                .and_then(|v| v.get(key)?.get("sec-cli").cloned())
                .is_some();
            McpClientCheck {
                client: client.to_string(),
                path: path.display().to_string(),
                detected,
                configured,
            }
        })
        .collect()
}

#[cfg(unix)]
fn file_mode_octal(path: &std::path::Path) -> Option<String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .ok()
        .map(|meta| format!("{:04o}", meta.permissions().mode() & 0o777))
}

#[cfg(not(unix))]
fn file_mode_octal(_path: &std::path::Path) -> Option<String> {
    None
}
