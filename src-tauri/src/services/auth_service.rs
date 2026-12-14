//! Google sign-in for desktop apps: system browser, loopback redirect and PKCE.
//! The refresh token lives only in the OS credential store; nothing here logs.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::Url;

const SCOPE: &str = "https://www.googleapis.com/auth/calendar.events.readonly";
const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(180);
const SERVICE: &str = "com.diwasupadhyay.quickmeetingnotes";

/// Bumped to abandon a sign-in that is waiting on the browser.
static ATTEMPT: AtomicU64 = AtomicU64::new(0);

pub fn cancel_sign_in() {
    ATTEMPT.fetch_add(1, Ordering::SeqCst);
}

/// Supplied at build time; see the README. Never read from the repository.
fn client() -> Option<(&'static str, Option<&'static str>)> {
    let set = |v: Option<&'static str>| v.filter(|v| !v.is_empty());
    let id = set(option_env!("GOOGLE_CLIENT_ID"))?;
    Some((id, set(option_env!("GOOGLE_CLIENT_SECRET"))))
}

pub fn is_configured() -> bool {
    client().is_some()
}

pub enum AuthError {
    /// The user has to sign in again: access was revoked or the grant expired.
    Revoked,
    Other(String),
}

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into()
}

fn keychain() -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, "google-refresh-token")
        .map_err(|e| format!("Couldn't open the credential store: {e}"))
}

pub fn stored_token() -> Result<Option<String>, String> {
    match keychain()?.get_password() {
        Ok(token) => Ok(Some(token)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(format!("Couldn't read the saved sign-in: {e}")),
    }
}

pub fn store_token(token: &str) -> Result<(), String> {
    keychain()?
        .set_password(token)
        .map_err(|e| format!("Couldn't save the sign-in securely: {e}"))
}

/// Revokes access at Google (best effort, we may be offline) and forgets the token.
pub fn sign_out() -> Result<(), String> {
    if let Ok(Some(token)) = stored_token() {
        let _ = agent()
            .post(REVOKE_URL)
            .send_form([("token", token.as_str())]);
    }
    match keychain()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("Couldn't remove the saved sign-in: {e}")),
    }
}

fn request_token(mut form: Vec<(&str, &str)>) -> Result<Value, AuthError> {
    let (id, secret) =
        client().ok_or_else(|| AuthError::Other("Calendar isn't configured.".into()))?;
    form.push(("client_id", id));
    if let Some(secret) = secret {
        form.push(("client_secret", secret));
    }
    let offline = |e| AuthError::Other(format!("Couldn't reach Google: {e}"));
    let mut response = agent().post(TOKEN_URL).send_form(form).map_err(offline)?;
    let status = response.status();
    let body: Value = response.body_mut().read_json().map_err(offline)?;
    if status.is_success() {
        return Ok(body);
    }
    match body["error"].as_str() {
        Some("invalid_grant") => Err(AuthError::Revoked),
        _ => Err(AuthError::Other(format!(
            "Google refused the sign-in: {}",
            body["error_description"]
                .as_str()
                .or(body["error"].as_str())
                .unwrap_or("unknown error")
        ))),
    }
}

pub fn access_token(refresh_token: &str) -> Result<String, AuthError> {
    let body = request_token(vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
    ])?;
    body["access_token"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| AuthError::Other("Google returned no access token.".into()))
}

fn random_token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| format!("No secure random numbers: {e}"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// Runs the whole browser flow and returns a refresh token.
pub fn sign_in() -> Result<String, String> {
    let (client_id, _) = client().ok_or("Calendar isn't configured in this build.")?;
    // A newer attempt replaces any older one still waiting.
    let attempt = ATTEMPT.fetch_add(1, Ordering::SeqCst) + 1;
    let failed = |e: std::io::Error| format!("Couldn't start sign-in: {e}");
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(failed)?;
    listener.set_nonblocking(true).map_err(failed)?;
    let redirect = format!(
        "http://127.0.0.1:{}",
        listener.local_addr().map_err(failed)?.port()
    );

    let state = random_token()?;
    let verifier = random_token()?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let url = Url::parse_with_params(
        AUTH_URL,
        [
            ("client_id", client_id),
            ("redirect_uri", &redirect),
            ("response_type", "code"),
            ("scope", SCOPE),
            ("state", &state),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("access_type", "offline"),
            ("prompt", "consent select_account"),
        ],
    )
    .map_err(|e| e.to_string())?;
    tauri_plugin_opener::open_url(url.as_str(), None::<&str>)
        .map_err(|e| format!("Couldn't open the browser: {e}"))?;

    let code = wait_for_code(&listener, &state, attempt)?;
    let body = request_token(vec![
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("code_verifier", &verifier),
        ("redirect_uri", &redirect),
    ])
    .map_err(|e| match e {
        AuthError::Revoked => "Google rejected the sign-in. Please try again.".to_string(),
        AuthError::Other(message) => message,
    })?;

    // Google lets people untick individual permissions on the consent screen.
    if !body["scope"]
        .as_str()
        .is_some_and(|s| s.split(' ').any(|s| s == SCOPE))
    {
        return Err("Calendar permission wasn't granted. Connect again and allow it.".into());
    }
    body["refresh_token"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| "Google returned no refresh token.".into())
}

fn wait_for_code(listener: &TcpListener, state: &str, attempt: u64) -> Result<String, String> {
    let deadline = Instant::now() + SIGN_IN_TIMEOUT;
    while Instant::now() < deadline {
        if ATTEMPT.load(Ordering::SeqCst) != attempt {
            return Err("Sign-in cancelled.".into());
        }
        let Ok((stream, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        if let Some(result) = answer(stream, state) {
            return result;
        }
    }
    Err("Sign-in timed out. Please try again.".into())
}

/// Replies to one browser request. `None` means it wasn't the redirect (a favicon, say).
fn answer(mut stream: TcpStream, state: &str) -> Option<Result<String, String>> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut line = String::new();
    BufReader::new((&stream).take(8192))
        .read_line(&mut line)
        .ok()?;
    let result = parse_redirect(&line, state);
    let (status, message) = match &result {
        Some(Ok(_)) => (
            "200 OK",
            "Signed in. You can close this tab and return to your notes.",
        ),
        Some(Err(_)) => (
            "200 OK",
            "Sign-in was not completed. You can close this tab.",
        ),
        None => ("404 Not Found", ""),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{message}",
        message.len()
    );
    result
}

/// Accepts only a redirect carrying our `state`, so other local software can't inject a code.
fn parse_redirect(request_line: &str, state: &str) -> Option<Result<String, String>> {
    let path = request_line.strip_prefix("GET ")?.split(' ').next()?;
    let url = Url::parse("http://127.0.0.1").ok()?.join(path).ok()?;
    let get = |key: &str| {
        url.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    };
    if get("state")? != state {
        return None;
    }
    match (get("code"), get("error")) {
        (Some(code), _) => Some(Ok(code)),
        (None, Some(error)) => Some(Err(format!("Google sign-in was cancelled ({error})."))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirect_needs_the_right_state() {
        let ok = parse_redirect("GET /?state=s&code=4%2Fabc HTTP/1.1", "s");
        assert_eq!(ok, Some(Ok("4/abc".into())));
        assert_eq!(parse_redirect("GET /?state=x&code=a HTTP/1.1", "s"), None);
        assert_eq!(parse_redirect("GET /favicon.ico HTTP/1.1", "s"), None);
        let denied = parse_redirect("GET /?state=s&error=access_denied HTTP/1.1", "s");
        assert!(matches!(denied, Some(Err(_))));
    }
}
