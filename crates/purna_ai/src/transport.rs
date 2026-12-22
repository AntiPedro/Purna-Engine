use super::*;
use reqwest::blocking::Client;
use std::{
    io::{BufRead, BufReader, Read},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::Duration,
};
pub enum Event {
    Text(String),
    Models(Vec<String>),
    Done(Vec<Value>),
    Error(String),
}
pub struct Job {
    pub events: mpsc::Receiver<Event>,
    stop: Arc<AtomicBool>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
impl Job {
    pub fn start(config: Config, history: Option<Vec<(bool, String)>>) -> Self {
        let (tx, events) = mpsc::sync_channel(128);
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        thread::spawn(move || {
            let result = run(config, history, &tx, &flag);
            let _ = tx.send(result.unwrap_or_else(Event::Error));
        });
        Self { events, stop }
    }
}
fn run(
    c: Config,
    history: Option<Vec<(bool, String)>>,
    tx: &mpsc::SyncSender<Event>,
    stop: &AtomicBool,
) -> Result<Event, String> {
    let base = reqwest::Url::parse(&c.base).map_err(|_| "Invalid URL")?;
    if !(base.scheme() == "https"
        || base.scheme() == "http"
            && matches!(base.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))
        || !base.username().is_empty()
        || base.password().is_some()
        || base.query().is_some()
        || base.fragment().is_some()
    {
        return Err("Use HTTPS or local HTTP without credentials".into());
    }
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(90))
        .build()
        .map_err(|_| "HTTP unavailable")?;
    let path = if history.is_none() {
        "models".into()
    } else {
        match c.protocol {
            OpenAI => "chat/completions".into(),
            Anthropic => "messages".into(),
            Gemini => {
                if !c
                    .model
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || "-_.".contains(ch))
                {
                    return Err("Invalid model".into());
                }
                format!(
                    "models/{}:{}",
                    c.model,
                    if c.stream {
                        "streamGenerateContent?alt=sse"
                    } else {
                        "generateContent"
                    }
                )
            }
        }
    };
    let url = format!("{}/{path}", base.as_str().trim_end_matches('/'));
    for attempt in 0..3 {
        if stop.load(Ordering::Relaxed) {
            return Err("Stopped".into());
        }
        let mut req = if let Some(h) = &history {
            client.post(&url).json(&c.body(h))
        } else {
            client.get(&url)
        };
        if !c.key.is_empty() {
            req = match c.protocol {
                OpenAI if c.provider == "Azure OpenAI" => req.header("api-key", &c.key),
                OpenAI => req.bearer_auth(&c.key),
                Anthropic => req.header("x-api-key", &c.key),
                Gemini => req.header("x-goog-api-key", &c.key),
            }
        }
        if c.protocol == Anthropic {
            req = req.header("anthropic-version", "2023-06-01")
        }
        for line in c.header.lines() {
            let (k, v) = line.split_once(':').ok_or("Invalid header")?;
            if matches!(
                k.trim().to_ascii_lowercase().as_str(),
                "host" | "content-length" | "transfer-encoding"
            ) {
                return Err("Reserved header".into());
            }
            req = req.header(k.trim(), v.trim());
        }
        let response = req.send().map_err(|_| "Request failed")?;
        let status = response.status();
        if attempt < 2 && (status.as_u16() == 429 || status.is_server_error()) {
            thread::sleep(Duration::from_millis(250 << attempt));
            continue;
        }
        if !status.is_success() {
            return Err(format!("HTTP {}", status.as_u16()));
        }
        let stream = history.is_some()
            && c.stream
            && !response
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|s| s.contains("application/json"));
        let reader = BufReader::new(response.take(8 * 1024 * 1024));
        let mut reply = Reply::default();
        let mut emit = |v: Value| -> Result<(), String> {
            let s = reply.parse(c.protocol, &v)?;
            if !s.is_empty() {
                tx.send(Event::Text(s)).map_err(|_| "Stopped")?
            }
            Ok(())
        };
        if stream {
            for line in reader.lines() {
                if stop.load(Ordering::Relaxed) {
                    return Err("Stopped".into());
                }
                let line = line.map_err(|_| "Interrupted stream")?;
                if let Some(s) = line.strip_prefix("data:") {
                    if s.trim() == "[DONE]" {
                        break;
                    }
                    emit(serde_json::from_str(s).map_err(|_| "Invalid event")?)?;
                }
            }
        } else {
            let v: Value = serde_json::from_reader(reader).map_err(|_| "Invalid response")?;
            if history.is_none() {
                let models = v["data"]
                    .as_array()
                    .or_else(|| v["models"].as_array())
                    .ok_or("Missing models")?;
                return Ok(Event::Models(
                    models
                        .iter()
                        .filter_map(|m| m["id"].as_str().or_else(|| m["name"].as_str()))
                        .map(|s| s.trim_start_matches("models/").to_owned())
                        .collect(),
                ));
            }
            emit(v)?;
        }
        let actions = reply.finish()?;
        if !c.tools && !actions.is_empty() {
            return Err("Tools disabled".into());
        }
        return Ok(Event::Done(actions));
    }
    Err("Retry limit".into())
}
