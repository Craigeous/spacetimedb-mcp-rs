use rmcp::model::CallToolResult;

use crate::auth;
use crate::error::text_result;
use crate::server::SpacetimeDbMcpServer;

pub async fn login(server: &SpacetimeDbMcpServer) -> Result<CallToolResult, rmcp::ErrorData> {
    let client_id = server.client_id();
    let auth_url = server.auth_url();

    let saved = match auth::browser_login(&client_id, &auth_url).await {
        Ok(t) => t,
        Err(e) => {
            let msg = format!("Login failed: {e}");
            tracing::warn!("{msg}");
            return Ok(CallToolResult::error(vec![rmcp::model::Content::text(msg)]));
        }
    };

    // Update the server's in-memory token
    {
        let mut token_guard = server.token_write().await;
        *token_guard = Some(saved.id_token.clone());
    }

    // Try to extract user info from the ID token claims
    let user_info = extract_id_token_claims(&saved.id_token);

    let msg = match user_info {
        Some(claims) => {
            let mut parts = vec!["Login successful!".to_string()];
            if let Some(email) = claims.email {
                parts.push(format!("Email: {email}"));
            }
            if let Some(name) = claims.name {
                parts.push(format!("Name: {name}"));
            }
            if let Some(sub) = claims.sub {
                parts.push(format!("Subject: {sub}"));
            }
            parts.push(format!(
                "Token expires at: {}",
                format_timestamp(saved.expires_at)
            ));
            parts.join("\n")
        }
        None => format!(
            "Login successful!\nToken expires at: {}",
            format_timestamp(saved.expires_at)
        ),
    };

    text_result(msg)
}

#[derive(Debug, serde::Deserialize)]
struct IdTokenClaims {
    sub: Option<String>,
    email: Option<String>,
    name: Option<String>,
}

/// Decode the JWT payload (without verification — the token was just received from the IdP).
fn extract_id_token_claims(token: &str) -> Option<IdTokenClaims> {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;

    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return None;
    }

    let payload = URL_SAFE_NO_PAD.decode(parts[1]).ok()?;
    serde_json::from_slice(&payload).ok()
}

fn format_timestamp(ts: u64) -> String {
    // Simple human-readable UTC timestamp
    let secs = ts;
    let days_since_epoch = secs / 86400;
    let time_of_day = secs % 86400;
    let hours = time_of_day / 3600;
    let minutes = (time_of_day % 3600) / 60;

    // Approximate date calculation
    let mut year = 1970i64;
    let mut remaining_days = days_since_epoch as i64;

    loop {
        let days_in_year = if is_leap_year(year) { 366 } else { 365 };
        if remaining_days < days_in_year {
            break;
        }
        remaining_days -= days_in_year;
        year += 1;
    }

    let month_days = if is_leap_year(year) {
        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    } else {
        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    };

    let mut month = 1;
    for &md in &month_days {
        if remaining_days < md {
            break;
        }
        remaining_days -= md;
        month += 1;
    }

    let day = remaining_days + 1;
    format!("{year}-{month:02}-{day:02} {hours:02}:{minutes:02} UTC")
}

fn is_leap_year(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}
