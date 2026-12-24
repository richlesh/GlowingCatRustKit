//! The AI endpoint settings, and the list of models at an endpoint.
//!
//! A Settings dialog asks for an endpoint (for example `http://localhost:11434`
//! for Ollama, or `https://api.openai.com/v1`), an API key (blank for a local
//! server) and a model. Once the endpoint and key are entered, [`list_models`]
//! asks the server which models it has, so the Model field can become a popup
//! menu. The Slint rows are `AiEndpointRows` in `@glowingcat/ai.slint`.
//!
//! Which servers work, and how they are asked:
//!
//! * OpenAI-compatible servers (OpenAI, Ollama's `/v1`, LM Studio, vLLM,
//!   LiteLLM, Groq, Mistral, Gemini's OpenAI endpoint, …): `GET <endpoint>/models`
//!   with `Authorization: Bearer <key>`. An endpoint with no path, such as
//!   `https://api.openai.com`, is asked at `/v1/models`.
//! * Ollama's own list, `GET /api/tags`, as a fallback.
//! * Anthropic (`api.anthropic.com`): `GET /v1/models` with `x-api-key`.
//!
//! The key is sent only to the endpoint the user typed. Redirects are not
//! followed (so a key can't be passed on to another server), and a key is not
//! sent over plain `http` unless the server is on this machine.
//!
//! The call blocks, so run it off the UI thread: [`ModelLookup`] does that and
//! drops the answer of a lookup that a newer one has replaced.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The three AI settings an app stores. Put it in the app's settings type
/// (`#[serde(default)] pub ai: AiSettings`). The API key is stored in the
/// settings file, which is written readable by the owner only.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiSettings {
    /// The server's address, e.g. `http://localhost:11434`.
    #[serde(default)]
    pub endpoint: String,
    /// The API key; blank for a server that needs none.
    #[serde(default)]
    pub api_key: String,
    /// The chosen model.
    #[serde(default)]
    pub model: String,
}

impl AiSettings {
    /// Trim stray spaces (a pasted key often has a trailing newline).
    pub fn sanitize(&mut self) {
        self.endpoint = self.endpoint.trim().to_string();
        self.api_key = self.api_key.trim().to_string();
        self.model = self.model.trim().to_string();
    }

    /// Whether an endpoint and a model are set.
    pub fn is_configured(&self) -> bool {
        !self.endpoint.trim().is_empty() && !self.model.trim().is_empty()
    }
}

// The key stays out of logs and panic messages.
impl fmt::Debug for AiSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AiSettings")
            .field("endpoint", &self.endpoint)
            .field(
                "api_key",
                &if self.api_key.is_empty() {
                    ""
                } else {
                    "<hidden>"
                },
            )
            .field("model", &self.model)
            .finish()
    }
}

/// OpenAI's address.
pub const OPENAI_ENDPOINT: &str = "https://api.openai.com/v1";
/// Anthropic's address.
pub const ANTHROPIC_ENDPOINT: &str = "https://api.anthropic.com/v1";

/// What the Endpoint field should hold after the user picks a service from an
/// app's own Service list: Anthropic fills in [`ANTHROPIC_ENDPOINT`].
///
/// Only an empty field, or one that holds one of the services' own addresses,
/// is replaced, so an address the user typed (a proxy, a local server) is
/// never overwritten. Picking a service other than Anthropic empties a field
/// that holds Anthropic's address, which for an app means "the service's
/// default"; an app that needs a value there can use [`OPENAI_ENDPOINT`].
pub fn endpoint_for_service(current: &str, anthropic: bool) -> String {
    let typed = current.trim();
    let bare = typed.trim_end_matches('/').to_ascii_lowercase();
    let is_known = bare.is_empty()
        || [
            "https://api.openai.com/v1",
            "https://api.openai.com",
            "https://api.anthropic.com/v1",
            "https://api.anthropic.com",
        ]
        .contains(&bare.as_str());
    match (is_known, anthropic) {
        (false, _) => typed.to_string(),
        (true, true) => ANTHROPIC_ENDPOINT.to_string(),
        (true, false) => String::new(),
    }
}

/// Why the models could not be listed. `Display` is a sentence for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelListError {
    /// No endpoint was entered.
    Empty,
    /// The endpoint is not a usable web address.
    InvalidEndpoint(String),
    /// The key has characters that can't be sent in a header.
    InvalidKey,
    /// A key would be sent over plain `http` to another machine.
    InsecureKey,
    /// The server could not be reached.
    Connect { host: String, detail: String },
    /// HTTP 401 or 403.
    Unauthorized { status: u16, had_key: bool },
    /// The server answered with a redirect, which is not followed.
    Redirect(String),
    /// HTTP 5xx, or 429.
    Server(u16),
    /// No known model-list address answered with a model list.
    NotFound,
    /// The answer could not be read.
    BadResponse(String),
}

impl fmt::Display for ModelListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "Enter the endpoint."),
            Self::InvalidEndpoint(why) => write!(f, "Invalid endpoint: {why}"),
            Self::InvalidKey => write!(f, "The API key contains characters that can't be sent."),
            Self::InsecureKey => write!(
                f,
                "Not sending the API key over unencrypted http to another machine. Use https."
            ),
            Self::Connect { host, detail } => write!(f, "Can't reach {host}: {detail}"),
            Self::Unauthorized { status, had_key } => {
                if *had_key {
                    write!(f, "The server rejected the API key (HTTP {status}).")
                } else {
                    write!(f, "The server needs an API key (HTTP {status}).")
                }
            }
            Self::Redirect(to) => {
                write!(
                    f,
                    "The server redirected to {to}. Enter that address instead."
                )
            }
            Self::Server(status) => write!(f, "The server returned an error (HTTP {status})."),
            Self::NotFound => write!(f, "No model list found at this endpoint."),
            Self::BadResponse(why) => write!(f, "The server's answer could not be read: {why}"),
        }
    }
}

impl std::error::Error for ModelListError {}

// ---------------------------------------------------------------------------
// The endpoint address
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq, Eq)]
struct Endpoint {
    https: bool,
    /// `host` or `host:port`, as typed (IPv6 in brackets).
    authority: String,
    /// The host alone, without brackets or port.
    host: String,
    /// The path without a trailing slash; empty for none.
    path: String,
}

impl Endpoint {
    fn parse(text: &str) -> Result<Self, ModelListError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(ModelListError::Empty);
        }
        let bad = |why: &str| Err(ModelListError::InvalidEndpoint(why.to_string()));
        if text.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return bad("it contains spaces");
        }
        let (scheme, rest) = match text.split_once("://") {
            Some((s, r)) => (s.to_ascii_lowercase(), r),
            None => {
                // "localhost:11434": http for this machine, https otherwise.
                let guess = if is_loopback(&host_of(authority_of(text))) {
                    "http"
                } else {
                    "https"
                };
                (guess.to_string(), text)
            }
        };
        if scheme != "http" && scheme != "https" {
            return bad("it must start with http:// or https://");
        }
        if rest.contains(['?', '#']) {
            return bad("remove everything after ? or #");
        }
        let authority = authority_of(rest);
        if authority.is_empty() {
            return bad("the host is missing");
        }
        if authority.contains('@') {
            return bad("put the key in the API key field, not in the address");
        }
        let host = host_of(authority);
        if host.is_empty() {
            return bad("the host is missing");
        }
        if let Some(port) = port_of(authority) {
            if port.parse::<u16>().is_err() {
                return bad("the port must be a number up to 65535");
            }
        }
        let path = rest[authority.len()..].trim_end_matches('/').to_string();
        Ok(Self {
            https: scheme == "https",
            authority: authority.to_string(),
            host,
            path,
        })
    }

    fn origin(&self) -> String {
        format!(
            "{}://{}",
            if self.https { "https" } else { "http" },
            self.authority
        )
    }

    fn base(&self) -> String {
        format!("{}{}", self.origin(), self.path)
    }

    fn is_anthropic(&self) -> bool {
        self.host.eq_ignore_ascii_case("api.anthropic.com")
    }

    /// The addresses to try, best first.
    fn candidate_urls(&self) -> Vec<String> {
        let base = self.base();
        // Anthropic lists 20 models unless asked for more.
        let suffix = if self.is_anthropic() {
            "?limit=1000"
        } else {
            ""
        };
        let mut urls = Vec::new();
        if self.path.is_empty() {
            urls.push(format!("{base}/v1/models{suffix}"));
        } else {
            urls.push(format!("{base}/models{suffix}"));
            urls.push(format!("{base}/api/tags"));
        }
        let origin_tags = format!("{}/api/tags", self.origin());
        if !urls.contains(&origin_tags) {
            urls.push(origin_tags);
        }
        urls
    }
}

fn authority_of(s: &str) -> &str {
    s.split(['/', '?', '#']).next().unwrap_or("")
}

fn port_of(authority: &str) -> Option<&str> {
    if let Some(rest) = authority.strip_prefix('[') {
        let (_, after) = rest.split_once(']')?;
        return after.strip_prefix(':');
    }
    authority.rsplit_once(':').map(|(_, p)| p)
}

fn host_of(authority: &str) -> String {
    if let Some(rest) = authority.strip_prefix('[') {
        return rest.split(']').next().unwrap_or("").to_string();
    }
    match authority.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) => h.to_string(),
        _ => authority.to_string(),
    }
}

fn is_loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host.to_ascii_lowercase().ends_with(".localhost")
        || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// The request headers that carry the key (none for a blank key).
fn auth_headers(endpoint: &Endpoint, key: &str) -> Vec<(&'static str, String)> {
    if key.is_empty() {
        Vec::new()
    } else if endpoint.is_anthropic() {
        vec![
            ("x-api-key", key.to_string()),
            ("anthropic-version", "2023-06-01".to_string()),
        ]
    } else {
        vec![("Authorization", format!("Bearer {key}"))]
    }
}

// ---------------------------------------------------------------------------
// Reading the answer
// ---------------------------------------------------------------------------

/// The model names in a server's answer, sorted and without duplicates, or
/// `None` when the answer isn't a model list at all (for example an HTML page).
///
/// Understands OpenAI's `{"data": [{"id": …}]}`, Ollama's
/// `{"models": [{"name": …}]}`, and a plain array of either kind of item.
/// Gemini's leading `models/` is removed.
fn parse_models(body: &[u8]) -> Option<Vec<String>> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let items = match &value {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(o) => o
            .get("data")
            .and_then(|v| v.as_array())
            .or_else(|| o.get("models").and_then(|v| v.as_array()))?,
        _ => return None,
    };
    let mut names: Vec<String> = items
        .iter()
        .filter_map(|item| {
            let name = match item {
                serde_json::Value::String(s) => s.as_str(),
                serde_json::Value::Object(o) => ["id", "name", "model"]
                    .iter()
                    .find_map(|k| o.get(*k).and_then(|v| v.as_str()))?,
                _ => return None,
            };
            let name = name.trim();
            let name = name.strip_prefix("models/").unwrap_or(name);
            (!name.is_empty()).then(|| name.to_string())
        })
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    Some(names)
}

// ---------------------------------------------------------------------------
// Asking the server
// ---------------------------------------------------------------------------

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(10);
/// A model list is a few kilobytes; stop reading far above that.
const MAX_BODY: u64 = 4 * 1024 * 1024;

enum Answer {
    Models(Vec<String>),
    /// The address isn't a model list here (404, or not a model list).
    NotThere,
}

/// Ask the server at `endpoint` which models it has. Blocks for up to about
/// ten seconds; call it on a worker thread (see [`ModelLookup`]).
pub fn list_models(endpoint: &str, api_key: &str) -> Result<Vec<String>, ModelListError> {
    let endpoint = Endpoint::parse(endpoint)?;
    let key = api_key.trim();
    if key.chars().any(|c| c.is_control()) {
        return Err(ModelListError::InvalidKey);
    }
    let local = is_loopback(&endpoint.host);
    if !key.is_empty() && !endpoint.https && !local {
        return Err(ModelListError::InsecureKey);
    }
    let agent = agent(local);
    let headers = auth_headers(&endpoint, key);
    for url in endpoint.candidate_urls() {
        match ask(&agent, &url, &headers, &endpoint, !key.is_empty())? {
            Answer::Models(models) => return Ok(models),
            Answer::NotThere => {}
        }
    }
    Err(ModelListError::NotFound)
}

fn agent(local: bool) -> ureq::Agent {
    // TLS with ring, set explicitly: ureq's own default would be aws-lc.
    // rustls marks the ring provider deprecated because it lacks the
    // post-quantum key exchange; servers fall back to the classical one, which
    // is fine for asking a model list.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(provider))
        .build();
    let builder = ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(Some(TOTAL_TIMEOUT))
        // Never follow a redirect: the key must not travel to another server.
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false);
    // A server on this machine is reached directly, whatever HTTP_PROXY says.
    let builder = if local { builder.proxy(None) } else { builder };
    builder.build().into()
}

fn ask(
    agent: &ureq::Agent,
    url: &str,
    headers: &[(&'static str, String)],
    endpoint: &Endpoint,
    had_key: bool,
) -> Result<Answer, ModelListError> {
    let mut request = agent.get(url).header("Accept", "application/json");
    for (name, value) in headers {
        request = request.header(*name, value.as_str());
    }
    let mut response = request.call().map_err(|e| match e {
        ureq::Error::Timeout(_) => ModelListError::Connect {
            host: endpoint.authority.clone(),
            detail: "the server didn't answer in time".into(),
        },
        other => ModelListError::Connect {
            host: endpoint.authority.clone(),
            detail: connect_detail(&other),
        },
    })?;
    let status = response.status().as_u16();
    match status {
        200..=299 => {
            let body = response
                .body_mut()
                .with_config()
                .limit(MAX_BODY)
                .read_to_vec()
                .map_err(|e| ModelListError::BadResponse(e.to_string()))?;
            Ok(parse_models(&body).map_or(Answer::NotThere, Answer::Models))
        }
        401 | 403 => Err(ModelListError::Unauthorized { status, had_key }),
        300..=399 => {
            let to = response
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("another address")
                .to_string();
            Err(ModelListError::Redirect(to))
        }
        429 | 500..=599 => Err(ModelListError::Server(status)),
        _ => Ok(Answer::NotThere),
    }
}

/// A short reason for a failed connection.
fn connect_detail(error: &ureq::Error) -> String {
    match error {
        ureq::Error::HostNotFound => "the host name wasn't found".into(),
        ureq::Error::ConnectionFailed => {
            "the connection was refused. Is the server running?".into()
        }
        other => other.to_string(),
    }
}

// ---------------------------------------------------------------------------
// What the Settings dialog shows
// ---------------------------------------------------------------------------

/// What to show once a lookup is done: the popup's entries, which one is the
/// current model, and a line of status text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelChoices {
    /// The popup menu's entries. Empty means the Model field stays a text
    /// field, so a model can still be typed.
    pub models: Vec<String>,
    /// The position of the current model in `models`.
    pub selected: Option<usize>,
    /// A line under the Model field.
    pub status: String,
    /// Whether `status` is a problem (shown in the error color).
    pub is_error: bool,
}

impl ModelChoices {
    /// The popup's selected position for Slint (`-1` for none).
    pub fn index(&self) -> i32 {
        self.selected.map_or(-1, |i| i as i32)
    }

    /// Turn a lookup's result into what to show, keeping `current_model`
    /// selected when the server has it.
    pub fn from_result(result: Result<Vec<String>, ModelListError>, current_model: &str) -> Self {
        let current = current_model.trim();
        match result {
            Ok(models) if models.is_empty() => Self {
                models,
                selected: None,
                status: "The server lists no models. Type the model name.".into(),
                is_error: false,
            },
            Ok(models) => {
                let selected = models.iter().position(|m| m == current);
                let (status, is_error) = if current.is_empty() || selected.is_some() {
                    (
                        format!(
                            "{} model{} found.",
                            models.len(),
                            if models.len() == 1 { "" } else { "s" }
                        ),
                        false,
                    )
                } else {
                    (
                        format!("\"{current}\" isn't available here. Choose another model."),
                        true,
                    )
                };
                Self {
                    models,
                    selected,
                    status,
                    is_error,
                }
            }
            Err(e) => Self {
                models: Vec::new(),
                selected: None,
                status: e.to_string(),
                is_error: true,
            },
        }
    }
}

/// Runs model lookups on a worker thread, and delivers only the latest.
///
/// Start one when the user stops typing in the endpoint or key field. If the
/// user changes the field again before the answer arrives, the old answer is
/// dropped, so a slow server can't overwrite a newer result.
#[derive(Clone, Default)]
pub struct ModelLookup {
    generation: Arc<AtomicU64>,
}

impl ModelLookup {
    pub fn new() -> Self {
        Self::default()
    }

    /// Look the models up. `done` runs on the worker thread, only if no newer
    /// lookup was started (or [`cancel`](Self::cancel) called) meanwhile. To
    /// update a Slint window from it, use `slint::invoke_from_event_loop`.
    pub fn start<F>(&self, endpoint: &str, api_key: &str, done: F)
    where
        F: FnOnce(Result<Vec<String>, ModelListError>) + Send + 'static,
    {
        let id = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let latest = Arc::clone(&self.generation);
        let (endpoint, key) = (endpoint.to_string(), api_key.to_string());
        std::thread::spawn(move || {
            let result = list_models(&endpoint, &key);
            if latest.load(Ordering::SeqCst) == id {
                done(result);
            }
        });
    }

    /// Drop the answer of any lookup still running (the dialog was closed).
    pub fn cancel(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::sync::Mutex;

    // ---- a tiny HTTP server, so the real client code is exercised ----------

    #[derive(Debug, Clone)]
    struct Seen {
        path: String,
        headers: HashMap<String, String>,
    }

    struct Route {
        status: u16,
        body: &'static str,
        delay_ms: u64,
        location: Option<String>,
    }

    fn ok(body: &'static str) -> Route {
        Route {
            status: 200,
            body,
            delay_ms: 0,
            location: None,
        }
    }

    fn status(status: u16) -> Route {
        Route {
            status,
            body: "{}",
            delay_ms: 0,
            location: None,
        }
    }

    /// Serve `routes` (by request path, query removed; anything else is a 404)
    /// on a free local port. Returns the base address and the requests seen.
    fn serve(routes: Vec<(&'static str, Route)>) -> (String, Arc<Mutex<Vec<Seen>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let routes: Arc<HashMap<&str, Route>> = Arc::new(routes.into_iter().collect());
        let log = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let (routes, log) = (Arc::clone(&routes), Arc::clone(&log));
                std::thread::spawn(move || {
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 1024];
                    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                        match stream.read(&mut chunk) {
                            Ok(0) | Err(_) => return,
                            Ok(n) => buf.extend_from_slice(&chunk[..n]),
                        }
                    }
                    let head = String::from_utf8_lossy(&buf).to_string();
                    let mut lines = head.lines();
                    let target = lines.next().unwrap_or("").split(' ').nth(1).unwrap_or("");
                    let path = target.split('?').next().unwrap_or("").to_string();
                    let headers = lines
                        .filter_map(|l| l.split_once(':'))
                        .map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string()))
                        .collect();
                    log.lock().unwrap().push(Seen {
                        path: path.clone(),
                        headers,
                    });
                    let fallback = status(404);
                    let route = routes.get(path.as_str()).unwrap_or(&fallback);
                    std::thread::sleep(Duration::from_millis(route.delay_ms));
                    let location = route
                        .location
                        .as_ref()
                        .map(|l| format!("Location: {l}\r\n"))
                        .unwrap_or_default();
                    let reply = format!(
                        "HTTP/1.1 {} X\r\nContent-Type: application/json\r\n{location}Content-Length: {}\r\nConnection: close\r\n\r\n{}",
                        route.status,
                        route.body.len(),
                        route.body
                    );
                    let _ = stream.write_all(reply.as_bytes());
                });
            }
        });
        (base, seen)
    }

    const OPENAI: &str =
        r#"{"object":"list","data":[{"id":"gpt-4o"},{"id":"GPT-3.5"},{"id":"gpt-4o"}]}"#;
    const OLLAMA: &str =
        r#"{"models":[{"name":"llama3:latest","model":"llama3:latest"},{"name":"mistral:7b"}]}"#;

    // ---- the address --------------------------------------------------------

    #[test]
    fn the_endpoint_is_normalized() {
        let e = Endpoint::parse("  https://API.example.com/v1/  ").unwrap();
        assert_eq!(e.base(), "https://API.example.com/v1");
        assert_eq!(e.host, "API.example.com");
        assert_eq!(e.path, "/v1");
        let e = Endpoint::parse("http://localhost:11434/").unwrap();
        assert_eq!(e.base(), "http://localhost:11434");
        assert_eq!((e.host.as_str(), e.path.as_str()), ("localhost", ""));
        let e = Endpoint::parse("http://[::1]:8080").unwrap();
        assert_eq!(
            (e.host.as_str(), e.authority.as_str()),
            ("::1", "[::1]:8080")
        );
    }

    #[test]
    fn a_missing_scheme_is_guessed_from_the_host() {
        assert_eq!(
            Endpoint::parse("localhost:11434").unwrap().origin(),
            "http://localhost:11434"
        );
        assert_eq!(
            Endpoint::parse("127.0.0.1:1234/v1").unwrap().base(),
            "http://127.0.0.1:1234/v1"
        );
        assert_eq!(
            Endpoint::parse("api.openai.com/v1").unwrap().base(),
            "https://api.openai.com/v1"
        );
    }

    #[test]
    fn unusable_endpoints_are_refused() {
        assert_eq!(Endpoint::parse("   ").unwrap_err(), ModelListError::Empty);
        for bad in [
            "ftp://example.com",
            "file:///etc/passwd",
            "https://user:pw@example.com",
            "https://example.com/v1?key=1",
            "https://example.com/#x",
            "http://",
            "http://host:99999",
            "http://host:abc",
            "https://exa mple.com",
        ] {
            assert!(
                matches!(
                    Endpoint::parse(bad),
                    Err(ModelListError::InvalidEndpoint(_))
                ),
                "{bad}"
            );
        }
    }

    #[test]
    fn loopback_hosts_are_recognized() {
        for h in [
            "localhost",
            "LOCALHOST",
            "foo.localhost",
            "127.0.0.1",
            "127.1.2.3",
            "::1",
        ] {
            assert!(is_loopback(h), "{h}");
        }
        for h in [
            "example.com",
            "192.168.1.5",
            "10.0.0.1",
            "localhost.example.com",
        ] {
            assert!(!is_loopback(h), "{h}");
        }
    }

    #[test]
    fn the_addresses_to_try() {
        let urls = |s: &str| Endpoint::parse(s).unwrap().candidate_urls();
        assert_eq!(
            urls("http://localhost:11434"),
            [
                "http://localhost:11434/v1/models",
                "http://localhost:11434/api/tags"
            ]
        );
        assert_eq!(
            urls("https://api.openai.com/v1"),
            [
                "https://api.openai.com/v1/models",
                "https://api.openai.com/v1/api/tags",
                "https://api.openai.com/api/tags"
            ]
        );
        assert_eq!(
            urls("https://api.anthropic.com")[0],
            "https://api.anthropic.com/v1/models?limit=1000"
        );
        assert_eq!(
            urls("https://api.anthropic.com/v1/")[0],
            "https://api.anthropic.com/v1/models?limit=1000",
            "the same list whether or not /v1 is typed"
        );
    }

    #[test]
    fn the_key_goes_in_the_header_the_server_expects() {
        let ep = |s: &str| Endpoint::parse(s).unwrap();
        assert!(auth_headers(&ep("http://localhost:11434"), "").is_empty());
        assert_eq!(
            auth_headers(&ep("https://api.openai.com/v1"), "sk-1"),
            vec![("Authorization", "Bearer sk-1".to_string())]
        );
        let h = auth_headers(&ep("https://api.anthropic.com"), "ak-1");
        assert!(h.contains(&("x-api-key", "ak-1".to_string())));
        assert!(h.iter().any(|(k, _)| *k == "anthropic-version"));
    }

    #[test]
    fn picking_anthropic_fills_in_its_address_but_never_overwrites_a_typed_one() {
        // Empty, or a service's own address, is replaced.
        for current in [
            "",
            "  ",
            "https://api.openai.com/v1",
            "https://api.openai.com/",
            "HTTPS://API.OPENAI.COM/v1",
            "https://api.anthropic.com",
        ] {
            assert_eq!(
                endpoint_for_service(current, true),
                ANTHROPIC_ENDPOINT,
                "{current:?}"
            );
        }
        assert_eq!(ANTHROPIC_ENDPOINT, "https://api.anthropic.com/v1");
        // Anything the user typed stays, whichever service is picked.
        for typed in [
            "http://localhost:11434/v1",
            "https://proxy.example.com/anthropic",
        ] {
            assert_eq!(endpoint_for_service(typed, true), typed);
            assert_eq!(endpoint_for_service(typed, false), typed);
        }
        // Back to the other service: Anthropic's address goes away.
        assert_eq!(endpoint_for_service(ANTHROPIC_ENDPOINT, false), "");
        assert_eq!(endpoint_for_service("https://api.anthropic.com", false), "");
        assert_eq!(endpoint_for_service("", false), "");
    }

    // ---- reading the answer -------------------------------------------------

    #[test]
    fn model_names_are_read_from_each_kind_of_answer() {
        // OpenAI: sorted ignoring case, duplicates removed.
        assert_eq!(
            parse_models(OPENAI.as_bytes()).unwrap(),
            ["GPT-3.5", "gpt-4o"]
        );
        // Ollama.
        assert_eq!(
            parse_models(OLLAMA.as_bytes()).unwrap(),
            ["llama3:latest", "mistral:7b"]
        );
        // Gemini's prefix, and a plain array.
        assert_eq!(
            parse_models(br#"{"data":[{"id":"models/gemini-2.0-flash"}]}"#).unwrap(),
            ["gemini-2.0-flash"]
        );
        assert_eq!(parse_models(br#"["b","a"]"#).unwrap(), ["a", "b"]);
        // An empty list is still a model list; anything else isn't.
        assert_eq!(
            parse_models(br#"{"data":[]}"#).unwrap(),
            Vec::<String>::new()
        );
        for junk in ["<html>hi</html>", "{}", "null", r#"{"error":"x"}"#, "42"] {
            assert_eq!(parse_models(junk.as_bytes()), None, "{junk}");
        }
    }

    // ---- asking a server ----------------------------------------------------

    #[test]
    fn models_come_from_an_openai_compatible_server_with_the_key() {
        let (base, seen) = serve(vec![("/v1/models", ok(OPENAI))]);
        let models = list_models(&base, "  sk-test  ").unwrap();
        assert_eq!(models, ["GPT-3.5", "gpt-4o"]);
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].path, "/v1/models");
        assert_eq!(seen[0].headers["authorization"], "Bearer sk-test");
    }

    #[test]
    fn no_key_means_no_authorization_header() {
        let (base, seen) = serve(vec![("/v1/models", ok(OPENAI))]);
        list_models(&base, "").unwrap();
        assert!(!seen.lock().unwrap()[0]
            .headers
            .contains_key("authorization"));
    }

    #[test]
    fn an_endpoint_with_a_path_is_asked_at_models_under_it() {
        let (base, seen) = serve(vec![("/api/v1/models", ok(OPENAI))]);
        assert_eq!(
            list_models(&format!("{base}/api/v1/"), "").unwrap().len(),
            2
        );
        assert_eq!(seen.lock().unwrap()[0].path, "/api/v1/models");
    }

    #[test]
    fn ollama_is_found_through_its_own_list_when_v1_is_missing() {
        let (base, seen) = serve(vec![("/api/tags", ok(OLLAMA))]);
        assert_eq!(
            list_models(&base, "").unwrap(),
            ["llama3:latest", "mistral:7b"]
        );
        let paths: Vec<_> = seen
            .lock()
            .unwrap()
            .iter()
            .map(|s| s.path.clone())
            .collect();
        assert_eq!(paths, ["/v1/models", "/api/tags"]);
    }

    #[test]
    fn a_rejected_key_stops_at_once_with_a_clear_message() {
        let (base, seen) = serve(vec![("/v1/models", status(401))]);
        let err = list_models(&base, "bad").unwrap_err();
        assert_eq!(
            err,
            ModelListError::Unauthorized {
                status: 401,
                had_key: true
            }
        );
        assert!(err.to_string().contains("rejected the API key"));
        assert_eq!(seen.lock().unwrap().len(), 1, "no other address is tried");
        let err = list_models(&base, "").unwrap_err();
        assert!(err.to_string().contains("needs an API key"), "{err}");
    }

    #[test]
    fn a_redirect_is_reported_not_followed() {
        let (target, target_seen) = serve(vec![("/v1/models", ok(OPENAI))]);
        let (base, _) = serve(vec![(
            "/v1/models",
            Route {
                status: 302,
                body: "",
                delay_ms: 0,
                location: Some(format!("{target}/v1/models")),
            },
        )]);
        let err = list_models(&base, "sk-secret").unwrap_err();
        assert!(
            matches!(err, ModelListError::Redirect(ref to) if to.starts_with(&target)),
            "{err:?}"
        );
        assert!(
            target_seen.lock().unwrap().is_empty(),
            "the key never reached the target"
        );
    }

    #[test]
    fn a_server_without_a_model_list_gives_not_found() {
        let (base, _) = serve(vec![("/v1/models", ok("<html>welcome</html>"))]);
        assert_eq!(
            list_models(&base, "").unwrap_err(),
            ModelListError::NotFound
        );
        let (base, _) = serve(vec![]);
        assert_eq!(
            list_models(&base, "").unwrap_err(),
            ModelListError::NotFound
        );
    }

    #[test]
    fn a_server_error_is_reported() {
        let (base, _) = serve(vec![("/v1/models", status(503))]);
        assert_eq!(
            list_models(&base, "").unwrap_err(),
            ModelListError::Server(503)
        );
    }

    #[test]
    fn a_server_that_is_not_running_is_reported_with_its_address() {
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let err = list_models(&format!("http://127.0.0.1:{port}"), "").unwrap_err();
        match &err {
            ModelListError::Connect { host, .. } => assert_eq!(host, &format!("127.0.0.1:{port}")),
            other => panic!("{other:?}"),
        }
        assert!(
            err.to_string().starts_with("Can't reach 127.0.0.1:"),
            "{err}"
        );
    }

    #[test]
    fn a_key_is_never_sent_unencrypted_to_another_machine() {
        // Refused before any connection is made.
        for ep in ["http://example.invalid", "http://192.168.1.5:8080/v1"] {
            assert_eq!(
                list_models(ep, "sk-secret").unwrap_err(),
                ModelListError::InsecureKey,
                "{ep}"
            );
        }
        assert_eq!(list_models("", "k").unwrap_err(), ModelListError::Empty);
        assert_eq!(
            list_models("http://localhost", "a\nb").unwrap_err(),
            ModelListError::InvalidKey
        );
    }

    /// Needs the internet: `cargo test -p glowingcat-rust-kit --features ai -- --ignored`.
    /// A real TLS handshake (ring, bundled roots) with public services; both
    /// answer 401 to a request without a key.
    #[test]
    #[ignore = "needs internet access"]
    fn https_works_against_public_services() {
        for endpoint in [
            "https://api.openai.com/v1",
            "https://api.anthropic.com",
            "https://api.anthropic.com/v1",
        ] {
            let err = list_models(endpoint, "").unwrap_err();
            assert!(
                matches!(
                    err,
                    ModelListError::Unauthorized {
                        status: 401,
                        had_key: false
                    }
                ),
                "{endpoint}: {err:?}"
            );
        }
    }

    // ---- what the dialog shows ----------------------------------------------

    #[test]
    fn the_current_model_is_selected_when_the_server_has_it() {
        let models = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let c = ModelChoices::from_result(Ok(models.clone()), "b");
        assert_eq!((c.selected, c.index(), c.is_error), (Some(1), 1, false));
        assert_eq!(c.status, "3 models found.");
        let c = ModelChoices::from_result(Ok(models.clone()), "");
        assert_eq!((c.selected, c.index(), c.is_error), (None, -1, false));
        let c = ModelChoices::from_result(Ok(models), "gone");
        assert!(
            c.is_error && c.status.contains("\"gone\" isn't available"),
            "{c:?}"
        );
        let c = ModelChoices::from_result(Ok(vec!["only".into()]), "only");
        assert_eq!(c.status, "1 model found.");
    }

    #[test]
    fn with_no_list_the_model_stays_a_text_field() {
        let c = ModelChoices::from_result(Ok(vec![]), "x");
        assert!(c.models.is_empty() && !c.is_error);
        let c = ModelChoices::from_result(Err(ModelListError::NotFound), "x");
        assert!(c.models.is_empty() && c.is_error);
        assert_eq!(c.status, "No model list found at this endpoint.");
    }

    #[test]
    fn only_the_newest_lookup_is_delivered() {
        let (slow, _) = serve(vec![(
            "/v1/models",
            Route {
                status: 200,
                body: OLLAMA,
                delay_ms: 400,
                location: None,
            },
        )]);
        let (fast, _) = serve(vec![("/v1/models", ok(OPENAI))]);
        let lookup = ModelLookup::new();
        let (tx, rx) = mpsc::channel();
        for base in [slow, fast] {
            let tx = tx.clone();
            lookup.start(&base, "", move |r| {
                let _ = tx.send(r);
            });
        }
        let got = rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        assert_eq!(got, ["GPT-3.5", "gpt-4o"], "the newer lookup's answer");
        assert!(
            rx.recv_timeout(Duration::from_millis(900)).is_err(),
            "the older answer was dropped"
        );
    }

    #[test]
    fn a_cancelled_lookup_delivers_nothing() {
        let (base, _) = serve(vec![("/v1/models", ok(OPENAI))]);
        let lookup = ModelLookup::new();
        let (tx, rx) = mpsc::channel();
        lookup.start(&base, "", move |r| {
            let _ = tx.send(r);
        });
        lookup.cancel();
        assert!(rx.recv_timeout(Duration::from_millis(800)).is_err());
    }

    // ---- the stored settings --------------------------------------------------

    #[test]
    fn settings_default_round_trip_and_hide_the_key_in_debug() {
        let none: AiSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(none, AiSettings::default());
        assert!(!none.is_configured());
        let mut s = AiSettings {
            endpoint: " http://localhost:11434\n".into(),
            api_key: " sk-secret\n".into(),
            model: "llama3".into(),
        };
        s.sanitize();
        assert_eq!(s.api_key, "sk-secret");
        assert!(s.is_configured());
        let back: AiSettings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        let shown = format!("{s:?}");
        assert!(
            !shown.contains("sk-secret") && shown.contains("<hidden>"),
            "{shown}"
        );
    }
}
