use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::{Map, Value, json};

#[derive(Debug, Clone)]
pub struct SetupOptions {
    pub print_only: bool,
    pub force: bool,
    pub clients: Vec<String>,
    pub identity: Option<String>,
    pub cache_dir: Option<PathBuf>,
    pub binary_path: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SetupClientResult {
    pub client: String,
    pub config_path: String,
    pub status: String,
    pub backup_path: Option<String>,
    pub detail: String,
}

#[derive(Debug, Serialize)]
pub struct SetupReport {
    pub mode: String,
    pub binary: String,
    pub entry: Value,
    pub results: Vec<SetupClientResult>,
}

struct ClientTarget {
    id: String,
    root_key: String,
    path: PathBuf,
    is_opencode: bool,
}

pub fn run_setup(options: SetupOptions) -> Result<SetupReport> {
    let binary = options
        .binary_path
        .clone()
        .unwrap_or_else(detect_binary_path);
    let entry = build_server_entry(
        &binary,
        options.identity.as_deref(),
        options.cache_dir.as_deref(),
        false,
    );
    let home = dirs::home_dir().context("could not determine user home directory")?;
    let targets = discover_targets(&home, &options.clients)?;

    let mut results = Vec::new();
    for target in targets {
        let target_entry = build_server_entry(
            &binary,
            options.identity.as_deref(),
            options.cache_dir.as_deref(),
            target.is_opencode,
        );
        let result = apply_target(&target, &target_entry, options.print_only, options.force)?;
        results.push(result);
    }

    Ok(SetupReport {
        mode: if options.print_only {
            "print".to_string()
        } else {
            "write".to_string()
        },
        binary,
        entry,
        results,
    })
}

fn detect_binary_path() -> String {
    std::env::current_exe()
        .ok()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "sec".to_string())
}

fn build_server_entry(
    binary: &str,
    identity: Option<&str>,
    cache_dir: Option<&Path>,
    is_opencode: bool,
) -> Value {
    let mut args = vec!["mcp".to_string()];
    if let Some(identity) = identity.map(str::trim).filter(|value| !value.is_empty()) {
        args.push("--identity".to_string());
        args.push(identity.to_string());
    }
    if let Some(cache_dir) = cache_dir {
        args.push("--cache-dir".to_string());
        args.push(cache_dir.display().to_string());
    }

    if is_opencode {
        let mut command = vec![binary.to_string()];
        command.extend(args);
        json!({
            "type": "local",
            "command": command,
            "enabled": true
        })
    } else {
        json!({
            "command": binary,
            "args": args
        })
    }
}

fn discover_targets(home: &Path, filter: &[String]) -> Result<Vec<ClientTarget>> {
    let claude_desktop = claude_desktop_path(home);
    let all = vec![
        ClientTarget {
            id: "claude-code".to_string(),
            root_key: "mcpServers".to_string(),
            path: home.join(".claude.json"),
            is_opencode: false,
        },
        ClientTarget {
            id: "claude-desktop".to_string(),
            root_key: "mcpServers".to_string(),
            path: claude_desktop,
            is_opencode: false,
        },
        ClientTarget {
            id: "cursor".to_string(),
            root_key: "mcpServers".to_string(),
            path: home.join(".cursor").join("mcp.json"),
            is_opencode: false,
        },
        ClientTarget {
            id: "opencode".to_string(),
            root_key: "mcp".to_string(),
            path: home.join(".config").join("opencode").join("opencode.json"),
            is_opencode: true,
        },
        ClientTarget {
            id: "antigravity".to_string(),
            root_key: "mcpServers".to_string(),
            path: home
                .join(".gemini")
                .join("antigravity")
                .join("mcp_config.json"),
            is_opencode: false,
        },
    ];

    if filter.is_empty() {
        let detected = all
            .into_iter()
            .filter(|target| target.path.exists() || target.path.parent().is_some_and(Path::exists))
            .collect::<Vec<_>>();
        return Ok(detected);
    }

    let mut selected = Vec::new();
    for raw in filter {
        let needle = raw.trim().to_ascii_lowercase();
        let Some(target) = all.iter().find(|t| t.id == needle) else {
            bail!(
                "unknown MCP client '{raw}'. Supported: claude-code, claude-desktop, cursor, opencode, antigravity"
            );
        };
        selected.push(ClientTarget {
            id: target.id.clone(),
            root_key: target.root_key.clone(),
            path: target.path.clone(),
            is_opencode: target.is_opencode,
        });
    }
    Ok(selected)
}

fn claude_desktop_path(home: &Path) -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        home.join("Library")
            .join("Application Support")
            .join("Claude")
            .join("claude_desktop_config.json")
    }
    #[cfg(target_os = "windows")]
    {
        dirs::config_dir()
            .unwrap_or_else(|| home.join("AppData").join("Roaming"))
            .join("Claude")
            .join("claude_desktop_config.json")
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        dirs::config_dir()
            .unwrap_or_else(|| home.join(".config"))
            .join("Claude")
            .join("claude_desktop_config.json")
    }
}

pub fn apply_to_path(
    path: &Path,
    client_id: &str,
    root_key: &str,
    entry: &Value,
    print_only: bool,
    force: bool,
) -> Result<SetupClientResult> {
    let target = ClientTarget {
        id: client_id.to_string(),
        root_key: root_key.to_string(),
        path: path.to_path_buf(),
        is_opencode: root_key == "mcp",
    };
    apply_target(&target, entry, print_only, force)
}

fn apply_target(
    target: &ClientTarget,
    entry: &Value,
    print_only: bool,
    force: bool,
) -> Result<SetupClientResult> {
    let existed = target.path.exists();
    let mut root: Value = if existed {
        let bytes = fs::read(&target.path)
            .with_context(|| format!("failed to read {}", target.path.display()))?;
        if bytes.iter().all(|b| b.is_ascii_whitespace()) {
            Value::Object(Map::new())
        } else {
            serde_json::from_slice(&bytes)
                .with_context(|| format!("failed to parse JSON in {}", target.path.display()))?
        }
    } else {
        Value::Object(Map::new())
    };

    let Some(root_obj) = root.as_object_mut() else {
        return Ok(SetupClientResult {
            client: target.id.to_string(),
            config_path: target.path.display().to_string(),
            status: "skipped".to_string(),
            backup_path: None,
            detail: "existing config root is not a JSON object".to_string(),
        });
    };

    let servers = root_obj
        .entry(target.root_key.to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let Some(servers_obj) = servers.as_object_mut() else {
        return Ok(SetupClientResult {
            client: target.id.to_string(),
            config_path: target.path.display().to_string(),
            status: "skipped".to_string(),
            backup_path: None,
            detail: format!("existing '{}' key is not a JSON object", target.root_key),
        });
    };

    if let Some(existing) = servers_obj.get("sec-cli") {
        if existing == entry {
            return Ok(SetupClientResult {
                client: target.id.to_string(),
                config_path: target.path.display().to_string(),
                status: "unchanged".to_string(),
                backup_path: None,
                detail: "sec-cli entry already matches".to_string(),
            });
        }
        if !force {
            return Ok(SetupClientResult {
                client: target.id.to_string(),
                config_path: target.path.display().to_string(),
                status: "conflict".to_string(),
                backup_path: None,
                detail: "existing sec-cli entry differs; pass --force to overwrite".to_string(),
            });
        }
    }

    if print_only {
        return Ok(SetupClientResult {
            client: target.id.to_string(),
            config_path: target.path.display().to_string(),
            status: "would_write".to_string(),
            backup_path: None,
            detail: format!(
                "would configure {}.sec-cli in {}",
                target.root_key,
                target.path.display()
            ),
        });
    }

    let backup_path = if existed {
        let backup = target.path.with_extension("json.bak");
        fs::copy(&target.path, &backup)
            .with_context(|| format!("failed to create backup {}", backup.display()))?;
        Some(backup.display().to_string())
    } else {
        None
    };

    servers_obj.insert("sec-cli".to_string(), entry.clone());
    if let Some(parent) = target.path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    let rendered = serde_json::to_vec_pretty(&root)?;
    fs::write(&target.path, rendered)
        .with_context(|| format!("failed to write {}", target.path.display()))?;
    restrict_file_permissions(&target.path);

    Ok(SetupClientResult {
        client: target.id.to_string(),
        config_path: target.path.display().to_string(),
        status: if existed { "updated" } else { "created" }.to_string(),
        backup_path,
        detail: format!("wrote {}.sec-cli", target.root_key),
    })
}

#[cfg(unix)]
fn restrict_file_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict_file_permissions(_path: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_standard_and_opencode_entries() {
        let std_entry = build_server_entry("/usr/local/bin/sec", Some("Me me@x.com"), None, false);
        assert_eq!(std_entry["command"], "/usr/local/bin/sec");
        assert_eq!(
            std_entry["args"],
            json!(["mcp", "--identity", "Me me@x.com"])
        );

        let oc_entry = build_server_entry("/usr/local/bin/sec", None, None, true);
        assert_eq!(oc_entry["type"], "local");
        assert_eq!(oc_entry["command"], json!(["/usr/local/bin/sec", "mcp"]));
    }

    #[test]
    fn refuses_conflict_without_force_and_creates_backup_with_force() {
        let dir = std::env::temp_dir().join(format!("sec-cli-setup-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let config = dir.join("mcp.json");
        fs::write(
            &config,
            r#"{"mcpServers":{"sec-cli":{"command":"old","args":["mcp"]}}}"#,
        )
        .unwrap();

        let target = ClientTarget {
            id: "cursor".to_string(),
            root_key: "mcpServers".to_string(),
            path: config.clone(),
            is_opencode: false,
        };
        let entry = build_server_entry("/new/sec", None, None, false);

        let conflict = apply_target(&target, &entry, false, false).unwrap();
        assert_eq!(conflict.status, "conflict");

        let preview = apply_target(&target, &entry, true, true).unwrap();
        assert_eq!(preview.status, "would_write");

        let updated = apply_target(&target, &entry, false, true).unwrap();
        assert_eq!(updated.status, "updated");
        assert!(updated.backup_path.is_some());
        assert!(Path::new(updated.backup_path.as_ref().unwrap()).exists());

        let parsed: Value = serde_json::from_slice(&fs::read(&config).unwrap()).unwrap();
        assert_eq!(parsed["mcpServers"]["sec-cli"]["command"], "/new/sec");
        let _ = fs::remove_dir_all(&dir);
    }
}
