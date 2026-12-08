//! Optional local small-language-model layer.
//!
//! FolderKnower never needs a model: static analysis owns every edge. When a local
//! OpenAI-compatible server is running (Ollama on :11434 or llama.cpp `llama-server`
//! on :8080), the app can use it to
//!   1. narrate a selected subgraph in plain language, and
//!   2. suggest a tier for files the rules were unsure about.
//!
//! Both calls are grounded: the model only sees serialized facts with stable ids,
//! output is constrained by a JSON schema whose citation field is an enum of those
//! ids, and anything citing an unknown id is dropped before it reaches the UI.
//! Nothing leaves the machine: only loopback addresses are contacted.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use ark_xai::{ExplainResponse, Fact, Reply, Sentence, grade, tokens_of, value_prob};

const CANDIDATES: &[(&str, &str)] = &[
    ("ollama", "http://127.0.0.1:11434"),
    ("llama.cpp", "http://127.0.0.1:8080"),
    ("lm-studio", "http://127.0.0.1:1234"),
];

fn agent(timeout_s: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_s)))
        .http_status_as_error(true)
        .build()
        .into()
}

fn is_loopback(url: &str) -> bool {
    let rest = url.strip_prefix("http://").unwrap_or_default();
    rest.starts_with("127.0.0.1") || rest.starts_with("localhost") || rest.starts_with("[::1]")
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SlmStatus {
    available: bool,
    server: Option<String>,
    base_url: Option<String>,
    models: Vec<String>,
    hint: String,
}

fn list_models(base: &str) -> Option<Vec<String>> {
    let mut resp = agent(2).get(format!("{base}/v1/models")).call().ok()?;
    let v: Value = resp.body_mut().read_json().ok()?;
    let mut models: Vec<String> = v["data"]
        .as_array()?
        .iter()
        .filter_map(|m| m["id"].as_str().map(str::to_owned))
        .collect();
    models.sort();
    Some(models)
}

#[tauri::command]
pub async fn slm_status(base_url: Option<String>) -> SlmStatus {
    tauri::async_runtime::spawn_blocking(move || {
        let tries: Vec<(String, String)> = match base_url {
            Some(u) if is_loopback(&u) => vec![("custom".to_owned(), u.trim_end_matches('/').to_owned())],
            _ => CANDIDATES.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        };
        for (name, base) in tries {
            if let Some(models) = list_models(&base) {
                return SlmStatus {
                    available: !models.is_empty(),
                    server: Some(name),
                    base_url: Some(base),
                    hint: if models.is_empty() {
                        "Server is running but has no models. Pull one, e.g. `ollama pull qwen2.5-coder:3b`.".to_owned()
                    } else {
                        "Local model connected. It only narrates; edges still come from static analysis.".to_owned()
                    },
                    models,
                };
            }
        }
        SlmStatus {
            available: false,
            server: None,
            base_url: None,
            models: Vec::new(),
            hint: "No local model found. Optional: install Ollama and run `ollama pull qwen2.5-coder:3b`, or start llama.cpp's `llama-server`.".to_owned(),
        }
    })
    .await
    .unwrap_or(SlmStatus {
        available: false,
        server: None,
        base_url: None,
        models: Vec::new(),
        hint: "status check failed".to_owned(),
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroundedNode {
    id: String,
    kind: String,
    label: String,
    facts: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplainRequest {
    base_url: String,
    model: String,
    question: String,
    nodes: Vec<GroundedNode>,
    edges: Vec<Value>,
}

fn chat(base: &str, model: &str, system: &str, user: &str, schema: Value) -> Result<Reply, String> {
    if !is_loopback(base) {
        return Err("only local (loopback) model servers are allowed".to_owned());
    }
    let body = json!({
        "model": model,
        "temperature": 0,
        "seed": 7,
        // A small model can loop on one sentence; this ends the reply.
        "max_tokens": 900,
        // Token probabilities are how the app shows how sure the model was.
        // Servers that do not support them ignore the fields.
        "logprobs": true,
        "top_logprobs": 1,
        // llama.cpp: a reused cached prefix can change logits, so the same facts could
        // give another answer on a second run. Determinism wins over speed here.
        "cache_prompt": false,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user}
        ],
        "response_format": {
            "type": "json_schema",
            "json_schema": {"name": "answer", "strict": true, "schema": schema}
        }
    });
    let t0 = std::time::Instant::now();
    let mut resp = agent(300)
        .post(format!("{base}/v1/chat/completions"))
        .send_json(&body)
        .map_err(|e| format!("model server: {e}"))?;
    let v: Value = resp.body_mut().read_json().map_err(|e| e.to_string())?;
    let ms = u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX);
    let content = v["choices"][0]["message"]["content"]
        .as_str()
        .ok_or("model returned no content")?
        .to_owned();
    // Some servers wrap JSON in prose or fences; take the outermost object.
    let start = content.find('{').ok_or("model returned no JSON")?;
    let end = content.rfind('}').ok_or("model returned no JSON")?;
    let json = serde_json::from_str(&content[start..=end])
        .map_err(|e| format!("bad JSON from model: {e}"))?;
    Ok(Reply {
        json,
        tokens: tokens_of(&v),
        prompt_tokens: v["usage"]["prompt_tokens"].as_u64(),
        completion_tokens: v["usage"]["completion_tokens"].as_u64(),
        content,
        ms,
    })
}

#[tauri::command]
pub async fn slm_explain(req: ExplainRequest) -> Result<ExplainResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ids: Vec<String> = req.nodes.iter().map(|n| n.id.clone()).collect();
        if ids.is_empty() {
            return Err("nothing selected".to_owned());
        }
        let facts = json!({
            "nodes": req.nodes.iter().map(|n| json!({"id": n.id, "kind": n.kind, "label": n.label, "facts": n.facts})).collect::<Vec<_>>(),
            "edges": req.edges,
        });
        let schema = json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["sentences"],
            "properties": {
                "sentences": {
                    "type": "array",
                    "minItems": 2,
                    "maxItems": 8,
                    "items": {
                        "type": "object",
                        "additionalProperties": false,
                        "required": ["text", "cites"],
                        "properties": {
                            "text": {"type": "string", "maxLength": 400},
                            "cites": {"type": "array", "minItems": 1, "items": {"type": "string", "enum": ids}}
                        }
                    }
                }
            }
        });
        let system = "You are a systems teacher explaining a codebase to a developer. \
            Use ONLY the facts provided. Every sentence must cite the ids of the nodes it talks about. \
            Say first what the selected part does, then its significance in this part of the codebase: \
            who relies on it, what it hands on, and what would stop working without it. \
            Mention operating system, network, database or cloud mechanics only when the facts show them. \
            Put code names in backticks. \
            Never invent functions, files, tables or calls that are not in the facts. Be concise.";
        // Facts first, task last: the 0.5B narrator otherwise repeats the question back.
        let user = format!("Facts (JSON):\n{}\n\nTask: {}", facts, req.question);
        let reply = chat(&req.base_url, &req.model, system, &user, schema)?;
        let raw: Vec<Sentence> =
            serde_json::from_value(reply.json["sentences"].clone()).unwrap_or_default();
        let facts: Vec<Fact> = req
            .nodes
            .iter()
            .map(|n| Fact { id: &n.id, label: &n.label, facts: &n.facts })
            .collect();
        Ok(grade(&facts, &req.edges, &reply, raw, &req.model))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChooseRequest {
    base_url: String,
    model: String,
    question: String,
    seen: Vec<String>,
    moves: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    /// `None` means the model chose to stop looking.
    pick: Option<String>,
    /// The model's certainty over the move it wrote, when the server reports it.
    confidence: Option<f64>,
}

const ENOUGH: &str = "enough, explain now";

/// Pick the next place to look. The schema's enum holds only real moves, so the model
/// can steer the exploration but cannot make a target up.
#[tauri::command]
pub async fn slm_choose(req: ChooseRequest) -> Result<Choice, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut options = req.moves;
        options.push(ENOUGH.to_owned());
        let schema = json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["move"],
            "properties": {"move": {"type": "string", "enum": options}}
        });
        let system = "You are about to explain part of a codebase. Choose the ONE look that would \
            teach you the most about what the selected part does and why it matters. \
            Choose `enough, explain now` when you already know.";
        let user = format!(
            "Question: {}\nAlready seen: {}\nPossible looks:\n{}",
            req.question,
            req.seen.join(", "),
            options.join("\n")
        );
        let reply = chat(&req.base_url, &req.model, system, &user, schema)?;
        let picked = reply.json["move"].as_str().unwrap_or_default().to_owned();
        let confidence = value_prob(&reply, &picked);
        Ok(Choice {
            pick: (picked != ENOUGH && options.contains(&picked)).then_some(picked),
            confidence,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassifyRequest {
    base_url: String,
    model: String,
    question_id: String,
    subject: String,
    options: Vec<String>,
    files: Vec<Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassifyResponse {
    question_id: String,
    tier: String,
    reason: String,
    model: String,
}

#[tauri::command]
pub async fn slm_classify(req: ClassifyRequest) -> Result<ClassifyResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let schema = json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["tier", "reason"],
            "properties": {
                "tier": {"type": "string", "enum": req.options},
                "reason": {"type": "string", "maxLength": 240}
            }
        });
        let system = "You classify parts of a software repository into architecture tiers. \
            Frontend = UI code, Gateway = middleware/auth/proxy, Backend = request handlers and business logic, \
            Storage = database models and data access, Workers = background jobs and schedulers, \
            Shared = utilities and types used by several tiers. Answer from the given facts only.";
        let user = format!(
            "Which tier is `{}`?\nFiles (imports, functions, routes):\n{}",
            req.subject,
            serde_json::to_string(&req.files).unwrap_or_default()
        );
        let v = chat(&req.base_url, &req.model, system, &user, schema)?.json;
        let tier = v["tier"].as_str().unwrap_or_default().to_owned();
        if !req.options.contains(&tier) {
            return Err("model answered outside the allowed options".to_owned());
        }
        Ok(ClassifyResponse {
            question_id: req.question_id,
            tier,
            reason: v["reason"].as_str().unwrap_or_default().to_owned(),
            model: req.model,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
