//! Native assistant transport. No editor or graphics dependencies.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{io, path::Path};
mod transport;
pub use transport::{Event, Job};
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Protocol {
    OpenAI,
    Anthropic,
    Gemini,
}
use Protocol::*;
pub const PROVIDERS: &[(&str, Protocol, &str)] = &[
    ("OpenAI", OpenAI, "https://api.openai.com/v1"),
    ("Anthropic", Anthropic, "https://api.anthropic.com/v1"),
    (
        "Gemini",
        Gemini,
        "https://generativelanguage.googleapis.com/v1beta",
    ),
    ("OpenRouter", OpenAI, "https://openrouter.ai/api/v1"),
    ("Groq", OpenAI, "https://api.groq.com/openai/v1"),
    ("Mistral", OpenAI, "https://api.mistral.ai/v1"),
    ("DeepSeek", OpenAI, "https://api.deepseek.com/v1"),
    ("xAI", OpenAI, "https://api.x.ai/v1"),
    ("Together", OpenAI, "https://api.together.xyz/v1"),
    ("Fireworks", OpenAI, "https://api.fireworks.ai/inference/v1"),
    ("Perplexity", OpenAI, "https://api.perplexity.ai"),
    ("Cerebras", OpenAI, "https://api.cerebras.ai/v1"),
    ("SambaNova", OpenAI, "https://api.sambanova.ai/v1"),
    ("NVIDIA NIM", OpenAI, "https://integrate.api.nvidia.com/v1"),
    ("HuggingFace", OpenAI, "https://router.huggingface.co/v1"),
    (
        "GitHub Models",
        OpenAI,
        "https://models.github.ai/inference",
    ),
    ("Cohere", OpenAI, "https://api.cohere.com/compatibility/v1"),
    ("Moonshot", OpenAI, "https://api.moonshot.ai/v1"),
    ("Zhipu", OpenAI, "https://open.bigmodel.cn/api/paas/v4"),
    (
        "Qwen",
        OpenAI,
        "https://dashscope-intl.aliyuncs.com/compatible-mode/v1",
    ),
    ("SiliconFlow", OpenAI, "https://api.siliconflow.cn/v1"),
    ("Azure OpenAI", OpenAI, ""),
    ("Ollama", OpenAI, "http://localhost:11434/v1"),
    ("LM Studio", OpenAI, "http://localhost:1234/v1"),
    ("llama.cpp", OpenAI, "http://localhost:8080/v1"),
    ("vLLM", OpenAI, "http://localhost:8000/v1"),
    ("Custom", OpenAI, ""),
];
// Intentionally no Debug. Credentials never belong in scene data.
#[derive(Clone, Serialize, Deserialize)]
pub struct Config {
    pub provider: String,
    pub protocol: Protocol,
    pub base: String,
    pub model: String,
    pub key: String,
    pub header: String,
    pub temperature: f32,
    pub max_tokens: u32,
    pub stream: bool,
    pub tools: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self::preset(0)
    }
}
impl Config {
    pub fn preset(i: usize) -> Self {
        let (provider, protocol, base) = PROVIDERS[i];
        Self {
            provider: provider.into(),
            protocol,
            base: base.into(),
            model: String::new(),
            key: String::new(),
            header: String::new(),
            temperature: 0.4,
            max_tokens: 2048,
            stream: true,
            tools: false,
        }
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        std::fs::create_dir_all(dir)?;
        let mut f = tempfile::NamedTempFile::new_in(dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            f.as_file()
                .set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        serde_json::to_writer(&mut f, self)?;
        f.as_file().sync_all()?;
        f.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
    pub fn load(path: &Path) -> Option<Self> {
        let meta = path.symlink_metadata().ok()?;
        if !meta.is_file() {
            return None;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if meta.permissions().mode() & 0o077 != 0 {
                return None;
            }
        }
        serde_json::from_slice(&std::fs::read(path).ok()?).ok()
    }
    fn body(&self, history: &[(bool, String)]) -> Value {
        let schema = json!({"type":"object","properties":{"actions":{"type":"string","description":"JSON encoded array of scene operations in execution order"}},"required":["actions"]});
        let messages: Vec<_> = history
            .iter()
            .map(|(user, text)| {
                if self.protocol == Gemini {
                    json!({"role":if *user{"user"}else{"model"},"parts":[{"text":text}]})
                } else {
                    json!({"role":if *user{"user"}else{"assistant"},"content":text})
                }
            })
            .collect();
        let mut body = if self.protocol == Gemini {
            json!({"contents":messages,"generationConfig":{"temperature":self.temperature,"maxOutputTokens":self.max_tokens}})
        } else {
            json!({"model":self.model,"temperature":self.temperature,"max_tokens":self.max_tokens,"messages":messages,"stream":self.stream})
        };
        if self.tools {
            let function = json!({"name":"scene","description":"Inspect or edit the Purna scene","parameters":schema});
            body["tools"] = match self.protocol {
                OpenAI => json!([{"type":"function","function":function}]),
                Gemini => json!([{"functionDeclarations":[function]}]),
                Anthropic => {
                    json!([{"name":"scene","description":"Inspect or edit the Purna scene","input_schema":schema}])
                }
            };
        }
        body
    }
}
#[derive(Default)]
struct Reply {
    args: std::collections::BTreeMap<u64, String>,
    done: bool,
}
impl Reply {
    fn parse(&mut self, p: Protocol, v: &Value) -> Result<String, String> {
        if v.get("error").is_some() {
            return Err("Provider error".into());
        }
        let mut text = String::new();
        let mut add = |x: &Value| {
            if let Some(s) = x.as_str() {
                text.push_str(s)
            }
        };
        match p {
            OpenAI => {
                let c = &v["choices"][0];
                let part = c.get("delta").unwrap_or(&c["message"]);
                add(&part["content"]);
                for (i, t) in part["tool_calls"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .enumerate()
                {
                    let f = &t["function"];
                    if f["name"].as_str().is_some_and(|n| n != "scene") {
                        return Err("Unknown function".into());
                    }
                    self.args
                        .entry(t["index"].as_u64().unwrap_or(i as u64))
                        .or_default()
                        .push_str(f["arguments"].as_str().unwrap_or_default());
                }
                self.done |= matches!(c["finish_reason"].as_str(), Some("stop" | "tool_calls"));
            }
            Anthropic => {
                let index = v["index"].as_u64().unwrap_or(0);
                add(&v["delta"]["text"]);
                if let Some(s) = v["delta"]["partial_json"].as_str() {
                    self.args.entry(index).or_default().push_str(s)
                }
                for (i, b) in v["content"].as_array().into_iter().flatten().enumerate() {
                    add(&b["text"]);
                    if b["name"] == "scene" {
                        self.args.insert(i as u64, b["input"].to_string());
                    }
                }
                self.done |= v["type"] == "message_stop" || v["type"] == "message";
            }
            Gemini => {
                let c = &v["candidates"][0];
                for b in c["content"]["parts"].as_array().into_iter().flatten() {
                    add(&b["text"]);
                    let f = &b["functionCall"];
                    if f["name"] == "scene" {
                        self.args
                            .insert(self.args.len() as u64, f["args"].to_string());
                    }
                }
                self.done |= c["finishReason"] == "STOP";
            }
        }
        Ok(text)
    }
    fn finish(self) -> Result<Vec<Value>, String> {
        if !self.done {
            return Err("Incomplete response".into());
        }
        let mut actions = Vec::new();
        for arg in self.args.values() {
            let v: Value = serde_json::from_str(arg).map_err(|_| "Invalid tool arguments")?;
            let list: Vec<Value> =
                serde_json::from_str(v["actions"].as_str().ok_or("Missing actions")?)
                    .map_err(|_| "Invalid actions")?;
            actions.extend(list);
            if actions.len() > 32 {
                return Err("Action limit".into());
            }
        }
        Ok(actions)
    }
}
#[cfg(test)]
mod tests;
