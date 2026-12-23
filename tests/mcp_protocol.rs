use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
};

use serde_json::{Value, json};

fn sec_bin() -> &'static str {
    env!("CARGO_BIN_EXE_sec")
}

#[test]
fn stdio_mcp_supports_initialize_ping_tools_list_and_errors() {
    let cache_dir = std::env::temp_dir().join(format!("sec-cli-int-mcp-{}", std::process::id()));
    let mut child = Command::new(sec_bin())
        .args([
            "--identity",
            "sec-cli-test test@example.com",
            "--cache-dir",
            cache_dir.to_str().unwrap(),
            "mcp",
            "--max-reply-bytes",
            "1024",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn sec mcp");

    let mut stdin = child.stdin.take().unwrap();
    let requests = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"ping"}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"sec_forms","arguments":{}}}),
        json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"nonexistent_tool","arguments":{}}}),
        json!({"jsonrpc":"2.0","id":6,"method":"unsupported/method"}),
    ];

    for req in requests {
        writeln!(stdin, "{}", serde_json::to_string(&req).unwrap()).unwrap();
    }
    drop(stdin);

    let reader = BufReader::new(child.stdout.take().unwrap());
    let mut responses: Vec<Value> = reader
        .lines()
        .map(|line| serde_json::from_str(&line.unwrap()).unwrap())
        .collect();
    let status = child.wait().expect("wait sec mcp");
    assert!(status.success());

    // Notifications produce no response; 6 requests produce 6 responses.
    assert_eq!(responses.len(), 6);
    responses.sort_by_key(|v| v["id"].as_u64().unwrap());

    assert!(
        responses[0]["result"]["instructions"]
            .as_str()
            .unwrap()
            .contains("source_url")
    );
    assert_eq!(responses[1]["result"], json!({}));

    let tool_names: Vec<&str> = responses[2]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    for required in [
        "sec_forms",
        "sec_agent_pack",
        "sec_diff",
        "sec_compare",
        "sec_dcf",
        "sec_verify",
    ] {
        assert!(tool_names.contains(&required), "missing tool {required}");
    }

    // sec_forms output exceeds 1024 bytes, so budget truncation kicks in cleanly.
    let forms_res = &responses[3]["result"];
    assert_eq!(forms_res["isError"], json!(false));
    assert_eq!(forms_res["structuredContent"]["truncated"], json!(true));

    // Unknown tool returns MCP tool-level isError: true (not JSON-RPC -32603).
    assert_eq!(responses[4]["result"]["isError"], json!(true));
    assert!(responses[4].get("error").is_none());

    // Unknown method returns JSON-RPC -32601.
    assert_eq!(responses[5]["error"]["code"], json!(-32601));

    let _ = std::fs::remove_dir_all(cache_dir);
}
