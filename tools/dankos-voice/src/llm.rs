use serde::Deserialize;
use serde_json::json;

pub trait ChatModel: Send + Sync {
    fn complete(&self, transcript: &str, running_apps: &[String]) -> Result<String, String>;
}

pub struct OllamaChat {
    pub cfg: crate::config::Config,
}

#[derive(Deserialize)]
struct ChatResponse {
    message: ChatMessage,
}

#[derive(Deserialize)]
struct ChatMessage {
    content: String,
}

impl ChatModel for OllamaChat {
    fn complete(&self, transcript: &str, running_apps: &[String]) -> Result<String, String> {
        crate::models::ensure_ollama_model(&self.cfg)?;
        crate::models::start_ollama(&self.cfg)?;
        let endpoint = format!("{}/api/chat", self.cfg.ollama_url.trim_end_matches('/'));
        let apps = if running_apps.is_empty() {
            "none listed".to_string()
        } else {
            running_apps.join(", ")
        };
        let body = json!({
            "model": self.cfg.ollama_model,
            "stream": false,
            "keep_alive": 0,
            "messages": [
                {"role": "system", "content": SYSTEM_PROMPT},
                {"role": "user", "content": format!("Running apps: {apps}\nUser said: {transcript}")}
            ]
        });
        let response = ureq::post(&endpoint)
            .timeout(std::time::Duration::from_secs(120))
            .send_json(body)
            .map_err(|e| format!("Ollama request failed: {e}"))?;
        let parsed: ChatResponse = response
            .into_json()
            .map_err(|e| format!("Ollama response: {e}"))?;
        Ok(parsed.message.content)
    }
}

const SYSTEM_PROMPT: &str = "You are DankBot, the DankOS desktop copilot. Reply with JSON only, no markdown. Schema: {\"reply\":\"short spoken answer\",\"speak\":true,\"actions\":[{\"type\":\"launch_app\",\"target\":\"spawn-desktop\",\"tier\":\"safe\"}]}. Allowed action types: launch_app, open_url, focus_window, tile_window. Use an empty actions array when the user only wants an answer. Keep reply to one or two sentences.";
