//! The explainability half of the local AI layer.
//!
//! The model is never trusted on its own. Everything it writes passes three gates:
//! 1. grammar: llama.cpp samples under a JSON schema whose citation field is an enum of
//!    fact ids, so the model cannot cite something it was not shown;
//! 2. confidence: token log-probabilities from the server, folded per sentence and per
//!    citation, so the reader sees where the model was guessing;
//! 3. checking: code names in each sentence are looked up in the facts, and any "A calls
//!    B" claim between cited parts must be an edge of the static graph.
//!
//! All of it is pure and runs after the model call, so it is tested without a model.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One token the model wrote, with its log-probability.
#[derive(Clone, Debug)]
pub struct Tok {
    pub text: String,
    pub logprob: f64,
}

/// What came back from one model call, beyond the parsed JSON.
pub struct Reply {
    pub json: Value,
    /// The raw content string the tokens spell out.
    pub content: String,
    /// Empty when the server does not report log-probabilities.
    pub tokens: Vec<Tok>,
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub ms: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Sentence {
    pub text: String,
    pub cites: Vec<String>,
}

/// OpenAI-style `choices[0].logprobs.content`, as llama.cpp and Ollama return it.
pub fn tokens_of(v: &Value) -> Vec<Tok> {
    v["choices"][0]["logprobs"]["content"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|t| {
                    Some(Tok {
                        text: t["token"].as_str()?.to_owned(),
                        logprob: t["logprob"].as_f64()?,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

// ---- how sure the model was -------------------------------------------------------

/// Geometric-mean probability of the tokens that overlap `span` (byte offsets into the
/// content the tokens spell out). `None` when no token overlaps.
pub fn span_prob(tokens: &[Tok], span: (usize, usize)) -> Option<f64> {
    let (mut at, mut sum, mut n) = (0usize, 0.0, 0u32);
    for t in tokens {
        let end = at + t.text.len();
        if end > span.0 && at < span.1 {
            sum += t.logprob;
            n += 1;
        }
        at = end;
    }
    (n > 0).then(|| (sum / f64::from(n)).exp())
}

/// Certainty over a string value the model wrote last, e.g. the move it picked.
pub fn value_prob(reply: &Reply, value: &str) -> Option<f64> {
    let q = serde_json::to_string(value).ok()?;
    let at = reply.content.rfind(&q)?;
    span_prob(&reply.tokens, (at + 1, at + q.len() - 1))
}

/// For each sentence, the model's certainty over its text and over its citations,
/// found by walking the JSON the tokens spell out. Strings are matched as the model
/// wrote them, so an escape the model chose differently just leaves `None`.
pub fn sentence_probs(reply: &Reply, sentences: &[Sentence]) -> Vec<(Option<f64>, Option<f64>)> {
    let spelled: String = reply.tokens.iter().map(|t| t.text.as_str()).collect();
    if reply.tokens.is_empty() || spelled != reply.content {
        return vec![(None, None); sentences.len()];
    }
    let c = &reply.content;
    let mut cursor = 0;
    sentences
        .iter()
        .map(|s| {
            let Ok(quoted) = serde_json::to_string(&s.text) else {
                return (None, None);
            };
            let Some(rel) = c[cursor..].find(&quoted) else {
                return (None, None);
            };
            let text_span = (cursor + rel + 1, cursor + rel + quoted.len() - 1);
            cursor = text_span.1;
            // The cites array of the same object: the next `[...]` before the object ends.
            let obj_end = c[cursor..].find('}').map_or(c.len(), |o| cursor + o);
            let cite = c[cursor..obj_end].find('[').and_then(|o| {
                let open = cursor + o;
                let close = open + c[open..obj_end].find(']')?;
                Some((open + 1, close))
            });
            if let Some((_, close)) = cite {
                cursor = close;
            }
            (
                span_prob(&reply.tokens, text_span),
                cite.and_then(|sp| span_prob(&reply.tokens, sp)),
            )
        })
        .collect()
}

// ---- checking what the model said against the graph ------------------------------

/// Words in a sentence that name code: `backticked`, snake_case, camelCase, dotted,
/// call() or path/like. Plain English words are never checked.
pub fn code_mentions(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(a) = rest.find('`') {
        let after = &rest[a + 1..];
        let Some(b) = after.find('`') else { break };
        out.push(after[..b].trim().to_owned());
        rest = &after[b + 1..];
    }
    for w in text.split(|ch: char| ch.is_whitespace() || ",;:!?\"'`()[]{}".contains(ch)) {
        let w = w.trim_matches('.');
        if w.len() < 3 || !w.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
            continue;
        }
        let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let snake = w.contains('_') && w.chars().all(word);
        let camel = w.chars().skip(1).any(|c| c.is_ascii_uppercase())
            && w.chars().any(|c| c.is_ascii_lowercase())
            && w.chars().all(|c| c.is_ascii_alphanumeric());
        let dotted = w.contains('.') && w.split('.').all(|p| !p.is_empty() && p.chars().all(word));
        let pathy = w.contains('/') && w.len() > 3;
        if snake || camel || dotted || pathy {
            out.push(w.to_owned());
        }
    }
    out.retain(|m| !m.is_empty());
    out.sort();
    out.dedup();
    out
}

/// Every string in the facts, lowercased, one per line, for looking mentions up.
pub fn fact_text(facts: &Value, out: &mut String) {
    match facts {
        Value::String(s) => {
            out.push_str(&s.to_lowercase());
            out.push('\n');
        }
        Value::Array(a) => a.iter().for_each(|x| fact_text(x, out)),
        Value::Object(o) => o.values().for_each(|x| fact_text(x, out)),
        _ => {}
    }
}

const CALL_WORDS: &[&str] = &[" calls ", " invokes ", " called by ", " is called "];

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    /// `verified`: every code name is in the facts and any stated call is an edge.
    /// `partial`: something named is not in the facts, or a stated call has no edge.
    pub status: &'static str,
    /// Code names the facts do not contain.
    pub unknown: Vec<String>,
    /// The sentence says one cited part calls another, and no edge shows it.
    pub unproven_call: bool,
    /// How many code names were checked.
    pub checked: usize,
}

pub fn check(s: &Sentence, haystack: &str, edges: &[(String, String)]) -> Check {
    let mentions = code_mentions(&s.text);
    let unknown: Vec<String> = mentions
        .iter()
        .filter(|m| {
            let m = m.trim_end_matches("()").to_lowercase();
            // `module.fn` or `dir/file` counts when its last part is known.
            let last = m.rsplit(['.', '/']).next().unwrap_or_default();
            let known = haystack.contains(&m) || (last.len() > 2 && haystack.contains(last));
            !known
        })
        .cloned()
        .collect();
    let lower = format!(" {} ", s.text.to_lowercase());
    let says_call = CALL_WORDS.iter().any(|w| lower.contains(w));
    let linked = |a: &String, b: &String| {
        edges
            .iter()
            .any(|(f, t)| (f == a && t == b) || (f == b && t == a))
    };
    let unproven_call = says_call
        && s.cites.len() >= 2
        && !s
            .cites
            .iter()
            .any(|a| s.cites.iter().any(|b| a != b && linked(a, b)));
    Check {
        status: if unknown.is_empty() && !unproven_call {
            "verified"
        } else {
            "partial"
        },
        unknown,
        unproven_call,
        checked: mentions.len(),
    }
}

// ---- grading a whole answer --------------------------------------------------------

/// A sentence that passed the citation gate, with how it was checked.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Checked {
    pub text: String,
    pub cites: Vec<String>,
    /// Geometric-mean token probability of the sentence text, 0..1.
    pub confidence: Option<f64>,
    /// Same, over the citation ids it chose.
    pub cite_confidence: Option<f64>,
    pub check: Check,
}

#[derive(Serialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Removed {
    /// Cited an id that was not in the facts, or cited nothing.
    pub bad_cite: usize,
    pub empty: usize,
    pub duplicate: usize,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ExplainResponse {
    pub sentences: Vec<Checked>,
    pub dropped: usize,
    pub removed: Removed,
    /// Sentences the model wrote before any filtering.
    pub generated: usize,
    pub verified: usize,
    /// Mean sentence confidence when the server reports token probabilities.
    pub confidence: Option<f64>,
    pub facts: usize,
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub ms: u64,
    pub model: String,
}

/// One fact node the model was shown.
pub struct Fact<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub facts: &'a Value,
}

/// Gate, check and score what the model wrote.
pub fn grade(
    nodes: &[Fact<'_>],
    edges: &[Value],
    reply: &Reply,
    raw: Vec<Sentence>,
    model: &str,
) -> ExplainResponse {
    let ids: Vec<&str> = nodes.iter().map(|n| n.id).collect();
    let probs = sentence_probs(reply, &raw);
    let mut hay = String::new();
    for n in nodes {
        hay.push_str(&n.label.to_lowercase());
        hay.push('\n');
        hay.push_str(&n.id.to_lowercase());
        hay.push('\n');
        fact_text(n.facts, &mut hay);
    }
    let edges: Vec<(String, String)> = edges
        .iter()
        .filter_map(|e| Some((e["from"].as_str()?.to_owned(), e["to"].as_str()?.to_owned())))
        .collect();
    let generated = raw.len();
    let mut removed = Removed::default();
    let mut said = std::collections::BTreeSet::new();
    let mut kept = Vec::new();
    for (s, (p, cp)) in raw.into_iter().zip(probs) {
        if s.text.trim().is_empty() {
            removed.empty += 1;
        } else if s.cites.is_empty() || !s.cites.iter().all(|c| ids.contains(&c.as_str())) {
            removed.bad_cite += 1;
        } else if !said.insert(s.text.trim().to_owned()) {
            removed.duplicate += 1;
        } else {
            let check = check(&s, &hay, &edges);
            kept.push(Checked {
                text: s.text,
                cites: s.cites,
                confidence: p,
                cite_confidence: cp,
                check,
            });
        }
    }
    let confs: Vec<f64> = kept.iter().filter_map(|k| k.confidence).collect();
    #[allow(clippy::cast_precision_loss)]
    let confidence = (!confs.is_empty()).then(|| confs.iter().sum::<f64>() / confs.len() as f64);
    ExplainResponse {
        dropped: generated - kept.len(),
        verified: kept.iter().filter(|k| k.check.status == "verified").count(),
        confidence,
        generated,
        removed,
        sentences: kept,
        facts: nodes.len(),
        prompt_tokens: reply.prompt_tokens,
        completion_tokens: reply.completion_tokens,
        ms: reply.ms,
        model: model.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn reply_from(tokens: &[(&str, f64)]) -> Reply {
        let toks: Vec<Tok> = tokens
            .iter()
            .map(|(t, p)| Tok {
                text: (*t).to_owned(),
                logprob: *p,
            })
            .collect();
        let content: String = toks.iter().map(|t| t.text.as_str()).collect();
        Reply {
            json: serde_json::from_str(&content).unwrap_or(Value::Null),
            content,
            tokens: toks,
            prompt_tokens: None,
            completion_tokens: None,
            ms: 0,
        }
    }

    #[test]
    fn reads_openai_logprobs() {
        let v = json!({"choices": [{"logprobs": {"content": [
            {"token": "{\"", "logprob": -0.01},
            {"token": "a", "logprob": -1.5, "top_logprobs": []}
        ]}}]});
        let t = tokens_of(&v);
        assert_eq!(t.len(), 2);
        assert_eq!(t[1].text, "a");
        assert!(tokens_of(&json!({"choices": [{}]})).is_empty());
    }

    #[test]
    fn folds_probabilities_per_sentence_and_citation() {
        let r = reply_from(&[
            ("{\"sentences\":[{\"text\":\"", 0.0),
            ("Parses", -0.1),
            (" input", -0.1),
            ("\",\"cites\":[\"", 0.0),
            ("fn:a", -2.0),
            ("\"]},{\"text\":\"", 0.0),
            ("Saves", -1.0),
            ("\",\"cites\":[\"", 0.0),
            ("fn:b", 0.0),
            ("\"]}]}", 0.0),
        ]);
        let s: Vec<Sentence> = serde_json::from_value(r.json["sentences"].clone()).unwrap();
        let p = sentence_probs(&r, &s);
        let (t0, c0) = p[0];
        assert!((t0.unwrap() - (-0.1f64).exp()).abs() < 1e-9, "{t0:?}");
        // The cite span overlaps the quote tokens around the id too; the low id token pulls it down.
        assert!(c0.unwrap() < 0.6);
        assert!((p[1].0.unwrap() - (-1.0f64).exp()).abs() < 1e-9);
        assert!(p[1].1.unwrap() > 0.9);
    }

    #[test]
    fn no_probabilities_without_tokens() {
        let mut r = reply_from(&[("{}", 0.0)]);
        r.tokens.clear();
        let s = vec![Sentence {
            text: "x".into(),
            cites: vec![],
        }];
        assert_eq!(sentence_probs(&r, &s), vec![(None, None)]);
    }

    #[test]
    fn picks_out_code_names_only() {
        let m = code_mentions(
            "The `load` step calls parse_config and AppState.init, then writes to src/db.rs. It is fast.",
        );
        assert_eq!(
            m,
            vec!["AppState.init", "load", "parse_config", "src/db.rs"]
        );
        assert!(code_mentions("This handles the request and returns a page.").is_empty());
    }

    #[test]
    fn checks_names_and_calls_against_the_graph() {
        let mut hay = String::new();
        fact_text(
            &json!({"signature": "fn parse_config(path)", "file": "src/config.rs"}),
            &mut hay,
        );
        hay.push_str("load\n");
        let edges = vec![("fn:load".to_owned(), "fn:parse".to_owned())];
        let ok = Sentence {
            text: "`load` calls `parse_config`.".into(),
            cites: vec!["fn:load".into(), "fn:parse".into()],
        };
        assert_eq!(check(&ok, &hay, &edges).status, "verified");
        let made_up = Sentence {
            text: "`load` uses `fetch_remote`.".into(),
            cites: vec!["fn:load".into()],
        };
        let c = check(&made_up, &hay, &edges);
        assert_eq!(c.status, "partial");
        assert_eq!(c.unknown, vec!["fetch_remote"]);
        let no_edge = Sentence {
            text: "`load` calls the saver.".into(),
            cites: vec!["fn:load".into(), "fn:save".into()],
        };
        assert!(check(&no_edge, &hay, &edges).unproven_call);
        let dotted = Sentence {
            text: "It runs config.parse_config first.".into(),
            cites: vec!["fn:load".into()],
        };
        assert_eq!(check(&dotted, &hay, &edges).status, "verified");
    }

    #[test]
    fn grades_a_whole_answer() {
        let f1 = json!({"signature": "fn load()"});
        let f2 = json!({"signature": "fn parse_config()"});
        let nodes = [
            Fact {
                id: "fn:load",
                label: "load",
                facts: &f1,
            },
            Fact {
                id: "fn:parse",
                label: "parse_config",
                facts: &f2,
            },
        ];
        let edges = [json!({"from": "fn:load", "to": "fn:parse", "kind": "call"})];
        let r = reply_from(&[("{}", 0.0)]);
        let s = |t: &str, c: &[&str]| Sentence {
            text: t.into(),
            cites: c.iter().map(|x| (*x).to_owned()).collect(),
        };
        let raw = vec![
            s("`load` calls `parse_config`.", &["fn:load", "fn:parse"]),
            s("`load` calls `parse_config`.", &["fn:load", "fn:parse"]),
            s("It talks to `redis_pool`.", &["fn:load"]),
            s("It writes logs.", &["fn:ghost"]),
            s("  ", &["fn:load"]),
        ];
        let g = grade(&nodes, &edges, &r, raw, "m");
        assert_eq!(g.generated, 5);
        assert_eq!(g.sentences.len(), 2);
        assert_eq!(g.verified, 1);
        assert_eq!(
            (g.removed.duplicate, g.removed.bad_cite, g.removed.empty),
            (1, 1, 1)
        );
        assert_eq!(g.sentences[1].check.unknown, vec!["redis_pool"]);
    }
}
