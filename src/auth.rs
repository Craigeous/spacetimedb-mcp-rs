use std::io::{BufRead, BufReader, Write as _};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::Rng;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const DEFAULT_CLIENT_ID: &str = "spacetimedb-mcp";
const DEFAULT_AUTH_URL: &str = "https://auth.spacetimedb.com/oidc";
const LOGIN_TIMEOUT_SECS: u64 = 120;

#[derive(Debug, Serialize, Deserialize)]
pub struct SavedToken {
    pub id_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: u64,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    id_token: Option<String>,
    access_token: Option<String>,
    refresh_token: Option<String>,
    expires_in: Option<u64>,
}

fn token_file_path() -> PathBuf {
    dirs_or_home().join("mcp_token.json")
}

fn dirs_or_home() -> PathBuf {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".spacetimedb")
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Resolve a token using the priority chain:
/// 1. SPACETIMEDB_TOKEN env var
/// 2. Saved token file (auto-refresh if expired)
/// 3. None (unauthenticated)
pub async fn resolve_token(client_id: &str, auth_url: &str) -> Option<String> {
    // 1. Env var takes priority
    if let Ok(token) = std::env::var("SPACETIMEDB_TOKEN") {
        tracing::info!("Using token from SPACETIMEDB_TOKEN env var");
        return Some(token);
    }

    // 2. Try saved token
    match load_saved_token(client_id, auth_url).await {
        Ok(Some(token)) => {
            tracing::info!("Using saved token from {:?}", token_file_path());
            Some(token)
        }
        Ok(None) => {
            tracing::info!("No saved token found");
            None
        }
        Err(e) => {
            tracing::warn!("Failed to load saved token: {e}");
            None
        }
    }
}

/// Try to load a saved token. Refresh if expired and refresh_token is available.
async fn load_saved_token(client_id: &str, auth_url: &str) -> anyhow::Result<Option<String>> {
    let path = token_file_path();
    if !path.exists() {
        return Ok(None);
    }

    let data = std::fs::read_to_string(&path)?;
    let saved: SavedToken = serde_json::from_str(&data)?;

    // Check if token is still valid (with 60s buffer)
    if saved.expires_at > now_secs() + 60 {
        return Ok(Some(saved.id_token));
    }

    // Token expired — try refresh
    if let Some(ref rt) = saved.refresh_token {
        tracing::info!("Token expired, attempting refresh");
        match refresh_token(client_id, auth_url, rt).await {
            Ok(new_token) => {
                save_token(&new_token)?;
                return Ok(Some(new_token.id_token));
            }
            Err(e) => {
                tracing::warn!("Token refresh failed: {e}");
                // Delete stale token file
                let _ = std::fs::remove_file(&path);
                return Ok(None);
            }
        }
    }

    // No refresh token available and id_token is expired
    tracing::info!("Saved token expired with no refresh token");
    let _ = std::fs::remove_file(&path);
    Ok(None)
}

/// Refresh an expired token using the refresh_token grant.
async fn refresh_token(
    client_id: &str,
    auth_url: &str,
    refresh_tok: &str,
) -> anyhow::Result<SavedToken> {
    let token_url = format!("{}/token", auth_url);
    let client = Client::new();

    let resp = client
        .post(&token_url)
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id),
            ("refresh_token", refresh_tok),
        ])
        .send()
        .await?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Token refresh failed: {body}");
    }

    let tr: TokenResponse = resp.json().await?;
    let id_token = tr
        .id_token
        .or(tr.access_token)
        .ok_or_else(|| anyhow::anyhow!("No token in refresh response"))?;

    Ok(SavedToken {
        id_token,
        refresh_token: tr.refresh_token.or_else(|| Some(refresh_tok.to_string())),
        expires_at: now_secs() + tr.expires_in.unwrap_or(3600),
    })
}

/// Run the browser-based OIDC login flow with PKCE.
pub async fn browser_login(client_id: &str, auth_url: &str) -> anyhow::Result<SavedToken> {
    // Generate PKCE verifier (43-128 chars of URL-safe random)
    let verifier = generate_pkce_verifier();
    let challenge = generate_pkce_challenge(&verifier);

    // Generate state and nonce
    let state = generate_random_string(32);
    let nonce = generate_random_string(32);

    // Bind local TCP listener on random port
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");

    // Build authorization URL
    let auth_endpoint = format!(
        "{}/auth?response_type=code&client_id={}&redirect_uri={}&scope={}&code_challenge={}&code_challenge_method=S256&state={}&nonce={}",
        auth_url,
        urlencoding(&client_id),
        urlencoding(&redirect_uri),
        urlencoding("openid offline_access email profile"),
        urlencoding(&challenge),
        urlencoding(&state),
        urlencoding(&nonce),
    );

    tracing::info!("Opening browser for OIDC login");

    // Open browser
    if let Err(e) = open::that(&auth_endpoint) {
        tracing::warn!("Failed to open browser: {e}");
        anyhow::bail!(
            "Could not open browser. Please open this URL manually:\n{auth_endpoint}"
        );
    }

    // Set non-blocking with timeout
    listener.set_nonblocking(false)?;

    // Accept callback with timeout
    let (code, received_state) =
        tokio::task::spawn_blocking(move || accept_callback(listener, LOGIN_TIMEOUT_SECS))
            .await??;

    // Verify state
    if received_state != state {
        anyhow::bail!("OIDC state mismatch — possible CSRF attack");
    }

    // Exchange authorization code for tokens
    let token_url = format!("{}/token", auth_url);
    let client = Client::new();

    let resp = client
        .post(&token_url)
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &redirect_uri),
            ("code_verifier", &verifier),
            ("client_id", client_id),
        ])
        .send()
        .await?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Token exchange failed: {body}");
    }

    let tr: TokenResponse = resp.json().await?;
    let id_token = tr
        .id_token
        .or(tr.access_token)
        .ok_or_else(|| anyhow::anyhow!("No token in response"))?;

    let saved = SavedToken {
        id_token,
        refresh_token: tr.refresh_token,
        expires_at: now_secs() + tr.expires_in.unwrap_or(3600),
    };

    save_token(&saved)?;
    Ok(saved)
}

/// Accept a single HTTP callback on the TCP listener.
/// Returns (code, state) parsed from query params.
fn accept_callback(listener: TcpListener, timeout_secs: u64) -> anyhow::Result<(String, String)> {
    use std::time::Duration;
    listener
        .set_nonblocking(false)
        .ok();
    // Set a read timeout so we don't block forever
    let timeout = Duration::from_secs(timeout_secs);

    // Use a polling approach with accept timeout
    let start = std::time::Instant::now();
    let stream = loop {
        listener.set_nonblocking(true).ok();
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if start.elapsed() > timeout {
                    anyhow::bail!("Login timed out after {timeout_secs}s — no callback received");
                }
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(e) => return Err(e.into()),
        }
    };

    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .ok();

    let mut reader = BufReader::new(&stream);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;

    // Parse: GET /callback?code=xxx&state=yyy HTTP/1.1
    let path = request_line
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("Invalid HTTP request"))?;

    let query = path
        .split('?')
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("No query parameters in callback"))?;

    let mut code = None;
    let mut state = None;
    let mut error = None;

    for pair in query.split('&') {
        let mut kv = pair.splitn(2, '=');
        let key = kv.next().unwrap_or_default();
        let val = kv.next().unwrap_or_default();
        match key {
            "code" => code = Some(val.to_string()),
            "state" => state = Some(val.to_string()),
            "error" => error = Some(val.to_string()),
            _ => {}
        }
    }

    // Send response to browser
    let (status_line, body) = if error.is_some() || code.is_none() {
        let err_msg = error.unwrap_or_else(|| "unknown error".to_string());
        (
            "HTTP/1.1 400 Bad Request",
            format!(
                "<html><body><h1>Login Failed</h1><p>{err_msg}</p><p>You can close this tab.</p></body></html>"
            ),
        )
    } else {
        (
            "HTTP/1.1 200 OK",
            "<html><body><h1>Login Successful!</h1><p>You can close this tab and return to your terminal.</p></body></html>".to_string(),
        )
    };

    let response = format!(
        "{status_line}\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut stream_write = stream;
    let _ = stream_write.write_all(response.as_bytes());
    let _ = stream_write.flush();

    let code = code.ok_or_else(|| anyhow::anyhow!("No authorization code in callback"))?;
    let state = state.ok_or_else(|| anyhow::anyhow!("No state in callback"))?;

    Ok((code, state))
}

/// Save token to ~/.spacetimedb/mcp_token.json
pub fn save_token(token: &SavedToken) -> anyhow::Result<()> {
    let dir = dirs_or_home();
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("mcp_token.json");
    let json = serde_json::to_string_pretty(token)?;
    std::fs::write(&path, json)?;
    tracing::info!("Saved token to {:?}", path);
    Ok(())
}

/// Resolve the client_id from env or default.
pub fn resolve_client_id() -> String {
    std::env::var("SPACETIMEDB_CLIENT_ID").unwrap_or_else(|_| DEFAULT_CLIENT_ID.to_string())
}

/// Resolve the auth URL from env or default.
pub fn resolve_auth_url() -> String {
    let url = std::env::var("SPACETIMEDB_AUTH_URL")
        .unwrap_or_else(|_| DEFAULT_AUTH_URL.to_string());
    url.trim_end_matches('/').to_string()
}

// --- PKCE helpers ---

fn generate_pkce_verifier() -> String {
    let mut rng = rand::rng();
    let bytes: Vec<u8> = (0..32).map(|_| rng.random::<u8>()).collect();
    URL_SAFE_NO_PAD.encode(&bytes)
}

fn generate_pkce_challenge(verifier: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(verifier.as_bytes());
    let hash = hasher.finalize();
    URL_SAFE_NO_PAD.encode(hash)
}

fn generate_random_string(len: usize) -> String {
    let mut rng = rand::rng();
    let bytes: Vec<u8> = (0..len).map(|_| rng.random::<u8>()).collect();
    URL_SAFE_NO_PAD.encode(&bytes)
}

/// Minimal percent-encoding for URL query params.
fn urlencoding(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                result.push(b as char);
            }
            _ => {
                result.push('%');
                result.push_str(&format!("{:02X}", b));
            }
        }
    }
    result
}
