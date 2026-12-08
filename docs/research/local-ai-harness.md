# Local AI harness: how far llama.cpp goes, and what FolderKnower builds on it

December 2026. The question: is llama.cpp customizable enough for an explainable
(XAI) layer, or should the local model run on something else?

## Verdict

**Keep llama.cpp's `llama-server` as a pinned sidecar.** It already exposes every lever
an explainable harness needs, over a stable HTTP API, with a permissive license (MIT)
and prebuilt CPU binaries for every desktop target. Switching runtimes would buy speed
on some GPUs, not explainability. What was missing was ours: the harness around the
model. That is what this milestone builds.

## What llama-server gives us (build b12606, Nov 2026)

From the server README ([tools/server/README.md](https://raw.githubusercontent.com/ggml-org/llama.cpp/HEAD/tools/server/README.md)):

| Lever | How | Used for |
| --- | --- | --- |
| Grammar / schema decoding | `response_format: json_schema` (or raw GBNF `grammar`) | Citation field is an enum of the fact ids shown, so the model *cannot* cite something it never saw. Move picks are an enum too. |
| Token probabilities | OAI `logprobs` + `top_logprobs` on `/v1/chat/completions`; `n_probs` / `post_sampling_probs` on `/completion` | Per-sentence and per-citation certainty in the UI. |
| Determinism | `temperature: 0`, `seed`, `cache_prompt: false` | The README warns a reused prompt cache can change logits across batch sizes; we turn it off so the same facts give the same answer. |
| Tool calling | `--jinja` (default on) + `tools`, `parallel_tool_calls`; built-in `--tools` and stdio MCP servers (`--mcp-servers-config`) | Not used for the narrator: a 0.5B model calls tools unreliably. Our looks are an enum the model picks from (below). Worth revisiting with a 2B+ model. |
| Logit bias | `logit_bias` | Unused; available to ban phrases ("I think") if needed. |
| Embeddings / rerank | `--embedding`, `/v1/embeddings`, `--reranking`, `/rerank` | Not needed yet: prior research (synthesis.md) found graph hops beat embeddings for small models. |
| KV cache | `--slot-save-path`, `/slots/{id}?action=save/restore`, `-ctk/-ctv` cache types | Later: save the "facts" prefix per project to cut first-token latency. Conflicts with `cache_prompt: false`; measure first. |
| Speculative decoding | `--spec-type` (draft, EAGLE3, MTP, n-gram) | Later: n-gram drafting suits our echo-heavy JSON. |
| Reasoning control | `--reasoning`, `--reasoning-budget` | Off for small narrators; a budget makes thinking models usable. |
| LoRA per request | `--lora`, request `lora` | Later: a tiny "cite-and-check" adapter trained on our own graded answers. |
| Observability | `/metrics`, `/slots`, `timings`, `usage` | Token counts and tokens/s in the scorecard. |

Ollama and LM Studio also speak the OpenAI shape; Ollama returns `logprobs` on its
OpenAI-compatible endpoint since v0.12.11 ([docs](https://docs.ollama.com/API/openai-compatibility)).
Servers that ignore the fields just leave certainty blank; nothing breaks.

## Alternatives weighed

| Option | Why not now |
| --- | --- |
| **llama-cpp-2 Rust bindings** (in-process) | Same engine, direct sampler and logits access. Costs a C++ build in our CI for three OSes and GPU feature flags per target; a crash takes the app down. The HTTP sidecar already gives logprobs and grammars. Revisit only if we need custom samplers. |
| **mistral.rs** (pure Rust) | Good structured output and tool calling, ISQ, MCP client. Fewer prebuilt binaries, narrower GGUF/arch coverage than llama.cpp, and we would lose users' existing llama-server/LM Studio setups. |
| **Ollama as the only runtime** | Great onboarding, but another daemon the user must install; we keep supporting it as an external server. |
| **candle / ONNX Runtime GenAI** | Would mean owning tokenizer, templates, grammar decoding ourselves. |

## The harness (what we built)

Three gates, all deterministic and outside the model (`crates/ark-xai`, unit-tested in CI):

1. **Grammar gate.** JSON schema with an id enum. Sentences citing an unknown id are
   still dropped (defence in depth against servers that ignore `strict`).
2. **Certainty.** Token log-probabilities folded into a geometric-mean probability per
   sentence text and per citation list, by walking the JSON the tokens spell out. Shown
   as "sure / fairly sure / guessing" with the percentage.
3. **Fact check.** Every code-looking name in a sentence (`backticks`, snake_case,
   camelCase, dotted, paths) must appear in the facts the model was shown; any "A calls
   B" between two cited parts must be an edge in the static graph. Sentences that fail
   stay visible but are marked, with the unknown names listed.

Around the model:

- **More looks (tools).** Read code, callers, callees, same file, subsystem, plus new:
  *which web routes reach* a handler, *which screen elements trigger* it, and a plain
  lexical *find code named like* search seeded from the question. Every look reads the
  static graph; the model picks from a fixed list and cannot invent a target.
- **Decider picks the looks when installed.** Laya returns calibrated probabilities, so
  each step of the trace says who chose it and how sure it was. Without Laya the narrator
  picks, and its certainty comes from logprobs.
- **Trace.** "How this answer was made": each step, its chooser, its certainty, and how
  many facts it added, clickable back to the canvas.
- **Scorecard.** Verified sentences / kept, what was removed and why, average certainty,
  facts read, tokens and tokens/s.
- **Ledger.** A rolling tally over the last 50 answers on this computer (localStorage):
  share of sentences that checked out, share removed. This is "how well the app is doing"
  over time, so a model swap shows its effect.

## Next

- Pick a stronger default narrator (2–4B, Apache-2.0) and pin its SHA-256; compare on
  the ledger. Candidates: Qwen3.5-2B, LFM2.5, Granite 4.x small. Needs a licence check.
- Native tool calling (`--jinja` + `tools`) behind a model-capability check.
- Save the facts prefix per project with slot save/restore and measure determinism.
- An offline eval set: fixed selections from the self example with expected cites, run
  in CI against a mock server replaying recorded logprobs.
