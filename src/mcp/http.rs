use std::{net::SocketAddr, sync::Arc};

use anyhow::{Result, bail};
use axum::{
    Json, Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Value, json};

use crate::sec::SecClient;

use super::handle_line;

#[derive(Clone)]
struct HttpMcpState {
    client: Arc<SecClient>,
    max_reply_bytes: usize,
    cors_origin: Option<String>,
    allowed_hosts: Vec<String>,
}

pub async fn serve_http(
    client: SecClient,
    listen: String,
    cors_origin: Option<String>,
    max_reply_bytes: usize,
) -> Result<()> {
    let addr: SocketAddr = listen.parse()?;
    let cors_origin = cors_origin
        .map(|origin| origin.trim().to_string())
        .filter(|origin| !origin.is_empty());
    if let Some(origin) = &cors_origin
        && origin == "*"
    {
        bail!("--cors-origin must be an exact origin (for example http://localhost:3000), not '*'");
    }

    let allowed_hosts = build_allowed_hosts(addr);
    let state = HttpMcpState {
        client: Arc::new(client),
        max_reply_bytes,
        cors_origin,
        allowed_hosts,
    };

    let app = router().with_state(state);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    eprintln!("sec-cli HTTP Streamable MCP server listening on http://{addr}/mcp");
    axum::serve(listener, app).await?;
    Ok(())
}

fn router() -> Router<HttpMcpState> {
    Router::new()
        .route("/health", get(health))
        .route("/mcp", post(mcp_post).options(mcp_options))
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok", "service": "sec-cli", "transport": "mcp-http" }))
}

async fn mcp_options(State(state): State<HttpMcpState>, headers: HeaderMap) -> Response {
    if !is_allowed_host(&headers, &state.allowed_hosts) {
        return (StatusCode::FORBIDDEN, "forbidden host").into_response();
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    apply_cors(&mut response, &headers, state.cors_origin.as_deref());
    response
}

async fn mcp_post(State(state): State<HttpMcpState>, headers: HeaderMap, body: Bytes) -> Response {
    if !is_allowed_host(&headers, &state.allowed_hosts) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": { "code": -32000, "message": "forbidden Host header" }
            })),
        )
            .into_response();
    }

    let Ok(line) = std::str::from_utf8(&body) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": { "code": -32700, "message": "request body must be valid UTF-8" }
            })),
        )
            .into_response();
    };

    let client = Arc::clone(&state.client);
    let line_owned = line.to_string();
    let max_reply_bytes = state.max_reply_bytes;
    let outcome =
        tokio::spawn(async move { handle_line(&client, &line_owned, max_reply_bytes).await }).await;

    let mut response = match outcome {
        Ok(Some(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(None) => StatusCode::ACCEPTED.into_response(),
        Err(join_error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": { "code": -32603, "message": format!("MCP handler panicked: {join_error}") }
            })),
        )
            .into_response(),
    };
    apply_cors(&mut response, &headers, state.cors_origin.as_deref());
    response
}

fn build_allowed_hosts(addr: SocketAddr) -> Vec<String> {
    let port = addr.port();
    let mut hosts = vec![addr.to_string(), addr.ip().to_string()];
    if addr.ip().is_loopback() {
        hosts.push(format!("localhost:{port}"));
        hosts.push("localhost".to_string());
        hosts.push(format!("127.0.0.1:{port}"));
        hosts.push("127.0.0.1".to_string());
        hosts.push(format!("[::1]:{port}"));
        hosts.push("::1".to_string());
    }
    hosts
}

fn is_allowed_host(headers: &HeaderMap, allowed: &[String]) -> bool {
    let Some(host) = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
    else {
        return true;
    };
    let host = host.trim();
    allowed.iter().any(|entry| entry.eq_ignore_ascii_case(host))
}

fn apply_cors(response: &mut Response, req_headers: &HeaderMap, allowed_origin: Option<&str>) {
    let Some(allowed_origin) = allowed_origin else {
        return;
    };
    let Some(req_origin) = req_headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
    else {
        return;
    };
    if req_origin != allowed_origin {
        return;
    }
    if let Ok(value) = HeaderValue::from_str(allowed_origin) {
        response
            .headers_mut()
            .insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, value);
    }
    response.headers_mut().insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static(Method::POST.as_str()),
    );
    response.headers_mut().insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("content-type, accept, mcp-protocol-version"),
    );
}
