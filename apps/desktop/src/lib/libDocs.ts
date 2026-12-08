// Official documentation for the libraries FolderKnower recognizes. Keyed by the catalog name.
// Libraries not listed fall back to their package-registry page, derived from the import that
// proved them (npm for "@scope/pkg" and bare names found in JS/TS projects, PyPI for Python).

import type { KnownLibrary } from "../gen";

export const LIB_DOCS: Record<string, string> = {
  LangChain: "https://python.langchain.com/docs/introduction/",
  LangGraph: "https://langchain-ai.github.io/langgraph/",
  LlamaIndex: "https://docs.llamaindex.ai/",
  Haystack: "https://docs.haystack.deepset.ai/docs/intro",
  DSPy: "https://dspy.ai/",
  CrewAI: "https://docs.crewai.com/",
  "AutoGen / AG2": "https://docs.ag2.ai/",
  smolagents: "https://huggingface.co/docs/smolagents",
  "Pydantic AI": "https://ai.pydantic.dev/",
  "OpenAI Agents SDK": "https://openai.github.io/openai-agents-python/",
  "Google ADK": "https://google.github.io/adk-docs/",
  "Model Context Protocol": "https://modelcontextprotocol.io/",
  "OpenAI SDK": "https://platform.openai.com/docs/",
  "Anthropic SDK": "https://docs.claude.com/",
  "Vercel AI SDK": "https://ai-sdk.dev/docs",
  LiteLLM: "https://docs.litellm.ai/",
  Ollama: "https://github.com/ollama/ollama/tree/main/docs",
  "llama.cpp": "https://github.com/ggml-org/llama.cpp/tree/master/docs",
  vLLM: "https://docs.vllm.ai/",
  SGLang: "https://docs.sglang.ai/",
  "Hugging Face Transformers": "https://huggingface.co/docs/transformers",
  "sentence-transformers": "https://sbert.net/",
  "FlagEmbedding (BGE)": "https://bge-model.com/",
  PyTorch: "https://pytorch.org/docs/stable/",
  "JAX / Flax": "https://docs.jax.dev/",
  "TensorFlow / Keras": "https://keras.io/api/",
  "PEFT (LoRA)": "https://huggingface.co/docs/peft",
  TRL: "https://huggingface.co/docs/trl",
  Accelerate: "https://huggingface.co/docs/accelerate",
  bitsandbytes: "https://huggingface.co/docs/bitsandbytes",
  FAISS: "https://faiss.ai/",
  Chroma: "https://docs.trychroma.com/",
  Qdrant: "https://qdrant.tech/documentation/",
  Pinecone: "https://docs.pinecone.io/",
  Weaviate: "https://weaviate.io/developers/weaviate",
  Milvus: "https://milvus.io/docs",
  LanceDB: "https://lancedb.github.io/lancedb/",
  pgvector: "https://github.com/pgvector/pgvector#readme",
  "rank-bm25 / bm25s": "https://github.com/xhluca/bm25s#readme",
  tiktoken: "https://github.com/openai/tiktoken#readme",
  Ragas: "https://docs.ragas.io/",
  OpenTelemetry: "https://opentelemetry.io/docs/",
  "Langfuse / LangSmith": "https://langfuse.com/docs",
  NumPy: "https://numpy.org/doc/stable/",
  pandas: "https://pandas.pydata.org/docs/",
  "scikit-learn": "https://scikit-learn.org/stable/user_guide.html",
  NetworkX: "https://networkx.org/documentation/stable/",
  FastAPI: "https://fastapi.tiangolo.com/",
  Express: "https://expressjs.com/",
  "Next.js": "https://nextjs.org/docs",
  React: "https://react.dev/learn",
  Celery: "https://docs.celeryq.dev/",
  Redis: "https://redis.io/docs/",
  SQLAlchemy: "https://docs.sqlalchemy.org/",
  Prisma: "https://www.prisma.io/docs",
  Tokio: "https://tokio.rs/tokio/tutorial",
  Tauri: "https://tauri.app/start/",
};

export interface LibLink {
  label: string;
  url: string;
}

const NPM_LIKE = /^(@[\w.-]+\/[\w.-]+|[a-z][\w.-]*)$/;

/** Documentation first, then the registry page the evidence points to. */
export function libLinks(lib: KnownLibrary): LibLink[] {
  const out: LibLink[] = [];
  const docs = LIB_DOCS[lib.name];
  if (docs) out.push({ label: "Official docs", url: docs });
  const seen = new Set<string>();
  for (const e of lib.evidence) {
    if (e.startsWith(".") || e.startsWith("/") || e.includes(" ")) continue;
    const scoped = e.startsWith("@");
    const pkg = scoped ? e.split("/").slice(0, 2).join("/") : e.split(/[/.]/)[0];
    if (!pkg || seen.has(pkg) || !NPM_LIKE.test(pkg)) continue;
    // with official docs in hand, a guessed unscoped registry page is noise
    if (docs && !scoped) continue;
    seen.add(pkg);
    if (scoped) out.push({ label: `${pkg} on npm`, url: `https://www.npmjs.com/package/${pkg}` });
    else out.push({ label: `${pkg} on PyPI`, url: `https://pypi.org/project/${pkg}/` });
    if (seen.size >= 2) break;
  }
  return out;
}
