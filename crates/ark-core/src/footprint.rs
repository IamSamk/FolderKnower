//! Footprint: what the project costs a computer when it runs.
//!
//! RAM is estimated per process (each server, container, browser tab or app window) as
//! a sum of parts: the runtime itself, the heavy libraries it imports, model weights and
//! their working memory, caches and data read fully into memory. Each part is a range
//! with the sentence that explains where the range comes from, and the lines it rests on.
//! Runtime and library figures are typical idle sizes after import, measured on 64-bit
//! desktops; they are labelled as typical, not measured. Model figures come from the
//! parameter count (in the model name, a known model, or the file size) times the bytes
//! one parameter takes at the precision the code asks for.
//!
//! Storage lists every place outside the process the project keeps things: temp files,
//! app data and cache folders, model downloads, browser storage, databases and logs,
//! with the path on Windows, macOS and Linux and who cleans it up.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ark_link::{ParsedFile, file_id};
use ark_parse::CallFact;
use ark_scan::{Language, ScannedFile};
use ark_schema::{
    AiRole, FootKind as K, FootPart, FootProcess, FootStore, Footprint, MemoryLifetime as L,
    MemoryPlace, ProjectKind, Service, StoreKind as S, StorePath, SystemArchitectureGraph,
};

const MB: u64 = 1 << 20;

fn mb(x: u64) -> u64 {
    x * MB
}

fn fmt(b: u64) -> String {
    if b >= 1 << 30 {
        format!("{:.1} GB", b as f64 / (1u64 << 30) as f64)
    } else if b >= MB {
        format!("{} MB", b / MB)
    } else {
        format!("{} KB", (b / 1024).max(1))
    }
}

fn at(path: &str, line: u32) -> String {
    format!("{path}:{line}")
}

fn p(os: &str, path: impl Into<String>) -> StorePath {
    StorePath {
        os: os.into(),
        path: path.into(),
    }
}

/// Same folder layout on every OS (`~/.cache/huggingface/hub`).
fn home(rel: &str) -> Vec<StorePath> {
    vec![
        p(
            "windows",
            format!("%USERPROFILE%\\{}", rel.replace('/', "\\")),
        ),
        p("macos", format!("~/{rel}")),
        p("linux", format!("~/{rel}")),
    ]
}

fn temp(sub: &str) -> Vec<StorePath> {
    let (w, u) = if sub.is_empty() {
        (String::new(), String::new())
    } else {
        (format!("\\{sub}"), format!("/{sub}"))
    };
    vec![
        p("windows", format!("%TEMP%{w}")),
        p("macos", format!("$TMPDIR{u}")),
        p("linux", format!("/tmp{u}")),
    ]
}

/// Typical idle memory of a runtime, before the program's own code and libraries.
struct Runtime {
    name: &'static str,
    low: u64,
    high: u64,
    basis: &'static str,
    procs: &'static [&'static str],
}

fn lang_runtime(l: Language) -> Runtime {
    match l {
        Language::Python => Runtime {
            name: "Python 3",
            low: mb(12),
            high: mb(30),
            basis: "A Python 3 interpreter with its standard library loaded sits around 12 to 30 MB before any imports.",
            procs: &["python", "python3", "uvicorn", "gunicorn"],
        },
        Language::TypeScript | Language::Tsx | Language::JavaScript => Runtime {
            name: "Node.js",
            low: mb(40),
            high: mb(70),
            basis: "Node.js (the V8 engine, its heap and libuv) idles at about 40 to 70 MB.",
            procs: &["node", "bun", "deno"],
        },
        Language::Go => Runtime {
            name: "Go",
            low: mb(5),
            high: mb(20),
            basis: "A compiled Go program starts at roughly 5 to 20 MB; the garbage collector lets the heap grow to about twice the live data.",
            procs: &[],
        },
        Language::Rust => Runtime {
            name: "Rust (native)",
            low: mb(3),
            high: mb(15),
            basis: "A compiled Rust program has no runtime to load: a few MB of code and stack before its own data.",
            procs: &[],
        },
        Language::Java | Language::Scala => Runtime {
            name: "Java VM",
            low: mb(80),
            high: mb(300),
            basis: "A JVM reserves heap up front (default: a quarter of RAM as the ceiling); small services usually sit at 80 to 300 MB.",
            procs: &["java"],
        },
        Language::CSharp => Runtime {
            name: ".NET",
            low: mb(30),
            high: mb(90),
            basis: "The .NET runtime with the base class library loaded uses about 30 to 90 MB.",
            procs: &["dotnet"],
        },
    }
}

/// Typical RAM a library adds once imported: (package, low MB, high MB, note).
const LIBS: &[(&str, u64, u64, &str)] = &[
    // Python
    (
        "torch",
        250,
        600,
        "PyTorch loads its CPU kernels and (with CUDA) the CUDA runtime when imported.",
    ),
    (
        "tensorflow",
        300,
        700,
        "TensorFlow loads its whole runtime and op kernels on import.",
    ),
    (
        "jax",
        150,
        350,
        "JAX loads XLA and reserves device memory on first use.",
    ),
    (
        "transformers",
        80,
        200,
        "Hugging Face Transformers imports its model registry (and PyTorch, counted separately).",
    ),
    (
        "sentence_transformers",
        60,
        150,
        "Sentence-Transformers on top of PyTorch and Transformers.",
    ),
    (
        "diffusers",
        80,
        200,
        "Diffusers model and scheduler classes.",
    ),
    (
        "langchain",
        60,
        150,
        "LangChain and its integrations pull in many modules at import.",
    ),
    (
        "langchain_community",
        60,
        150,
        "LangChain community integrations.",
    ),
    ("llama_index", 100, 220, "LlamaIndex core and its readers."),
    (
        "chromadb",
        80,
        200,
        "Chroma's client, embedded SQLite and HNSW index library.",
    ),
    (
        "faiss",
        20,
        60,
        "The FAISS library itself; the index is counted apart.",
    ),
    ("pandas", 40, 90, "pandas and NumPy."),
    ("numpy", 15, 35, "NumPy and its BLAS library."),
    ("scipy", 30, 70, "SciPy's compiled modules."),
    ("sklearn", 60, 130, "scikit-learn with SciPy."),
    ("cv2", 40, 90, "OpenCV's native library."),
    ("matplotlib", 30, 70, "Matplotlib and its font cache."),
    (
        "spacy",
        60,
        150,
        "spaCy itself; a loaded pipeline adds 15 MB (sm) to 600 MB (trf).",
    ),
    ("nltk", 20, 50, "NLTK; corpora loaded later add more."),
    ("onnxruntime", 30, 90, "ONNX Runtime's native library."),
    (
        "gradio",
        120,
        260,
        "Gradio's server, FastAPI and its UI assets.",
    ),
    (
        "streamlit",
        120,
        260,
        "Streamlit's server, Tornado and pandas.",
    ),
    ("polars", 30, 70, "Polars' native engine."),
    ("pyarrow", 40, 90, "Apache Arrow's native library."),
    ("django", 40, 90, "Django with its apps loaded."),
    ("fastapi", 20, 45, "FastAPI, Starlette and Pydantic."),
    ("flask", 15, 30, "Flask and Werkzeug."),
    ("sqlalchemy", 15, 35, "SQLAlchemy's core and ORM."),
    ("openai", 15, 40, "The OpenAI client and its typed models."),
    (
        "anthropic",
        15,
        40,
        "The Anthropic client and its typed models.",
    ),
    (
        "whisper",
        30,
        60,
        "Whisper itself; the model is counted apart.",
    ),
    ("ultralytics", 80, 200, "Ultralytics YOLO with OpenCV."),
    (
        "llama_cpp",
        20,
        60,
        "llama-cpp-python's native library; weights counted apart.",
    ),
    // JavaScript
    (
        "next",
        150,
        400,
        "The Next.js server keeps compiled routes and its cache in memory (more in dev mode).",
    ),
    (
        "@tensorflow/tfjs-node",
        80,
        200,
        "TensorFlow.js with the native TensorFlow library.",
    ),
    (
        "@tensorflow/tfjs",
        40,
        120,
        "TensorFlow.js and its WebGL/WASM backend.",
    ),
    ("onnxruntime-node", 30, 90, "ONNX Runtime's native library."),
    ("onnxruntime-web", 20, 60, "ONNX Runtime's WASM build."),
    (
        "@xenova/transformers",
        40,
        120,
        "Transformers.js and its ONNX Runtime; the model is counted apart.",
    ),
    (
        "@huggingface/transformers",
        40,
        120,
        "Transformers.js and its ONNX Runtime; the model is counted apart.",
    ),
    ("sharp", 20, 60, "sharp's libvips image library."),
    (
        "three",
        10,
        40,
        "three.js plus the GPU buffers of what it draws.",
    ),
    (
        "@prisma/client",
        20,
        50,
        "Prisma's generated client and query engine.",
    ),
    (
        "mongoose",
        10,
        25,
        "Mongoose models and the MongoDB driver.",
    ),
    (
        "monaco-editor",
        30,
        80,
        "The Monaco editor and its language workers.",
    ),
    (
        "pdfjs-dist",
        20,
        80,
        "PDF.js; each open document adds its pages.",
    ),
    // Rust
    ("ort", 30, 90, "ONNX Runtime's native library."),
    (
        "tree-sitter",
        5,
        40,
        "Tree-sitter grammars plus the syntax trees of the files being parsed at once.",
    ),
    (
        "rusqlite",
        2,
        10,
        "SQLite linked in, with its page cache (2 MB by default).",
    ),
    (
        "candle-core",
        10,
        30,
        "Candle tensors; weights counted apart.",
    ),
    (
        "tantivy",
        20,
        100,
        "Tantivy's index readers and memory-mapped segments.",
    ),
    ("lancedb", 30, 90, "LanceDB and Arrow."),
    ("polars", 30, 70, "Polars' native engine."),
];

/// A process that libraries are not loaded into separately.
const CHILD_BROWSER: &[(&str, &str)] = &[
    ("playwright", "Playwright"),
    ("puppeteer", "Puppeteer"),
    ("selenium", "Selenium"),
];

/// Services started from an image: (substring, low MB, high MB, basis).
const IMAGES: &[(&str, u64, u64, &str)] = &[
    (
        "postgres",
        40,
        200,
        "PostgreSQL: shared_buffers defaults to 128 MB (shared), plus about 5 to 10 MB per connection.",
    ),
    (
        "mysql",
        350,
        600,
        "MySQL 8: the InnoDB buffer pool defaults to 128 MB and performance_schema adds a few hundred MB.",
    ),
    (
        "mariadb",
        150,
        400,
        "MariaDB: InnoDB buffer pool (128 MB default) plus per-connection buffers.",
    ),
    (
        "mongo",
        150,
        1024,
        "MongoDB: the WiredTiger cache takes up to half of (RAM minus 1 GB) unless capped.",
    ),
    (
        "redis",
        5,
        30,
        "Redis itself is small; the data it holds is counted by maxmemory.",
    ),
    (
        "valkey",
        5,
        30,
        "Valkey itself is small; the data it holds is counted by maxmemory.",
    ),
    (
        "elasticsearch",
        1024,
        4096,
        "Elasticsearch sizes its JVM heap to half of RAM (up to 31 GB) unless ES_JAVA_OPTS sets -Xmx.",
    ),
    (
        "opensearch",
        512,
        2048,
        "OpenSearch's JVM heap (512 MB to 1 GB in the default compose files).",
    ),
    (
        "pgvector",
        40,
        200,
        "PostgreSQL with pgvector: shared_buffers defaults to 128 MB (shared), plus about 5 to 10 MB per connection; HNSW indexes are read through that cache.",
    ),
    (
        "llama.cpp",
        20,
        60,
        "llama.cpp's server before the model loads; the model is counted apart.",
    ),
    (
        "qdrant",
        50,
        200,
        "Qdrant itself; vectors are counted with the index.",
    ),
    (
        "chroma",
        100,
        300,
        "Chroma's server with its HNSW index library.",
    ),
    (
        "weaviate",
        100,
        300,
        "Weaviate's server; vectors come on top.",
    ),
    (
        "milvus",
        500,
        2048,
        "Milvus standalone with etcd and MinIO embedded.",
    ),
    (
        "ollama",
        30,
        80,
        "The Ollama server; each loaded model is counted apart.",
    ),
    (
        "vllm",
        500,
        1500,
        "vLLM's Python runtime; it then takes gpu_memory_utilization (0.9 by default) of the GPU.",
    ),
    ("nginx", 5, 20, "nginx worker processes."),
    ("traefik", 30, 80, "Traefik proxy."),
    ("caddy", 20, 60, "Caddy web server."),
    ("rabbitmq", 100, 250, "RabbitMQ on the Erlang VM."),
    ("kafka", 400, 1200, "Kafka's JVM heap (1 GB default)."),
    ("zookeeper", 100, 300, "ZooKeeper's JVM."),
    ("minio", 100, 300, "MinIO object store."),
    (
        "clickhouse",
        300,
        1500,
        "ClickHouse caches marks and uncompressed blocks.",
    ),
    ("neo4j", 500, 1500, "Neo4j's JVM heap and page cache."),
    ("grafana", 60, 150, "Grafana server."),
    (
        "prometheus",
        100,
        500,
        "Prometheus keeps recent samples in memory.",
    ),
    ("meilisearch", 50, 300, "Meilisearch memory-maps its index."),
    ("typesense", 50, 300, "Typesense keeps its index in RAM."),
    ("keycloak", 400, 800, "Keycloak on the JVM."),
    ("python", 12, 30, "A Python base image."),
    ("node", 40, 70, "A Node.js base image."),
];

/// Bare Ollama tags and well-known models whose size is not in the name: (needle, params).
const KNOWN: &[(&str, f64)] = &[
    ("all-minilm-l6", 0.0227),
    ("all-minilm-l12", 0.0334),
    ("paraphrase-minilm-l6", 0.0227),
    ("multi-qa-minilm", 0.0227),
    ("all-mpnet-base", 0.110),
    ("ms-marco-minilm-l-6", 0.0227),
    ("ms-marco-minilm-l-12", 0.0334),
    ("bge-small", 0.0334),
    ("bge-base", 0.110),
    ("bge-large", 0.335),
    ("bge-m3", 0.568),
    ("bge-reranker-base", 0.278),
    ("bge-reranker-large", 0.560),
    ("bge-reranker-v2-m3", 0.568),
    ("e5-small", 0.0334),
    ("e5-base", 0.110),
    ("e5-large", 0.335),
    ("gte-small", 0.0334),
    ("gte-base", 0.110),
    ("gte-large", 0.335),
    ("nomic-embed-text", 0.137),
    ("mxbai-embed-large", 0.335),
    ("snowflake-arctic-embed", 0.110),
    ("whisper-tiny", 0.039),
    ("whisper-base", 0.074),
    ("whisper-small", 0.244),
    ("whisper-medium", 0.769),
    ("whisper-large", 1.55),
    ("distilbert", 0.066),
    ("bert-base", 0.110),
    ("bert-large", 0.340),
    ("roberta-base", 0.125),
    ("roberta-large", 0.355),
    ("t5-small", 0.060),
    ("t5-base", 0.220),
    ("gpt2", 0.124),
    ("llama3", 8.0),
    ("llama2", 7.0),
    ("mistral", 7.2),
    ("mixtral", 46.7),
    ("phi3", 3.8),
    ("phi4", 14.7),
    ("gemma2", 9.2),
    ("gemma3", 4.3),
    ("qwen2.5", 7.6),
    ("qwen3", 8.2),
    ("deepseek-r1", 8.0),
    ("codellama", 7.0),
    ("tinyllama", 1.1),
];

/// Hosted models: nothing runs on this computer.
const REMOTE: &[&str] = &[
    "ChatOpenAI",
    "OpenAI",
    "AzureChatOpenAI",
    "ChatAnthropic",
    "Anthropic",
    "ChatGoogleGenerativeAI",
    "ChatVertexAI",
    "ChatMistralAI",
    "ChatGroq",
    "ChatCohere",
    "ChatBedrock",
    "OpenAIEmbeddings",
    "CohereEmbeddings",
    "VoyageAIEmbeddings",
    "GoogleGenerativeAIEmbeddings",
    "AzureOpenAIEmbeddings",
    "CohereRerank",
];

/// Parameters (in billions) from a model name: `qwen3:4b`, `Llama-3.1-8B`, `all-MiniLM-L6-v2`.
pub(crate) fn params_of(name: &str) -> Option<(f64, &'static str)> {
    let l = name.to_ascii_lowercase();
    let b = l.as_bytes();
    // `8b`, `0.5b`, `1.5b`, `135m` with a non-alphanumeric before the number.
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() && (i == 0 || !b[i - 1].is_ascii_alphanumeric()) {
            let st = i;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                i += 1;
            }
            let unit = b.get(i).copied();
            let after = b.get(i + 1).copied();
            let ends = after.is_none_or(|c| !c.is_ascii_alphanumeric() || c == b'x');
            if let (Some(u), true) = (unit, ends)
                && let Ok(v) = l[st..i].parse::<f64>()
            {
                match u {
                    b'b' if v > 0.0 && v < 2000.0 => return Some((v, "the size in its name")),
                    b'm' if (10.0..2000.0).contains(&v) => {
                        return Some((v / 1000.0, "the size in its name"));
                    }
                    _ => {}
                }
            }
        }
        i += 1;
    }
    KNOWN
        .iter()
        .find(|(k, _)| l.contains(k))
        .map(|(_, v)| (*v, "its published parameter count"))
}

/// Bytes per parameter from the name or settings; `default` when nothing says.
fn precision(text: &str, default: (f64, &'static str)) -> (f64, &'static str) {
    let l = text.to_ascii_lowercase();
    let has = |n: &[&str]| n.iter().any(|x| l.contains(x));
    if has(&["q2_", "q2k"]) {
        (0.35, "2-bit quantized")
    } else if has(&["q3_"]) {
        (0.45, "3-bit quantized")
    } else if has(&["q4", "int4", "4bit", "awq", "gptq", "nf4"]) {
        (0.58, "4-bit quantized")
    } else if has(&["q5"]) {
        (0.70, "5-bit quantized")
    } else if has(&["q6"]) {
        (0.82, "6-bit quantized")
    } else if has(&["q8", "int8", "8bit"]) {
        (1.07, "8-bit quantized")
    } else if has(&["float16", "fp16", "f16", "bfloat16", "bf16", "half"]) {
        (2.0, "16-bit floats")
    } else if has(&["float32", "fp32", "f32"]) {
        (4.0, "32-bit floats")
    } else {
        default
    }
}

struct Proc {
    name: String,
    runtime: String,
    procs: Vec<String>,
    parts: Vec<FootPart>,
    limit: Option<u64>,
}

struct Ctx<'a> {
    g: &'a SystemArchitectureGraph,
    root: &'a Path,
    services: &'a [Service],
    tier_of: BTreeMap<&'a str, String>,
    procs: BTreeMap<String, Proc>,
    stores: Vec<FootStore>,
    /// Tauri `identifier` or the package name, for app folders.
    app_id: Option<String>,
    sizes: BTreeMap<&'a str, u64>,
    /// Package folder of the desktop window's UI, and every package (root, name).
    ui_root: Option<String>,
    pkgs: Vec<(String, String)>,
}

impl Ctx<'_> {
    /// Process id and display name for a source file.
    fn holder(&self, f: &ParsedFile) -> (String, String) {
        let path = f.scan.path.as_str();
        let mut best: Option<&Service> = None;
        for s in self.services {
            let Some(c) = &s.build_context else { continue };
            if (c.is_empty() || path.starts_with(&format!("{c}/")))
                && best.is_none_or(|b| b.build_context.as_deref().unwrap_or("").len() < c.len())
            {
                best = Some(s);
            }
        }
        if let Some(s) = best {
            return (s.id.clone(), s.name.clone());
        }
        let tier = self.tier_of.get(path).map(String::as_str).unwrap_or("");
        let js = matches!(
            f.scan.language,
            Some(Language::TypeScript | Language::Tsx | Language::JavaScript)
        );
        let kind = self.g.summary.kind;
        let ui = js
            && (tier == "frontend"
                || (kind == ProjectKind::Frontend)
                || (kind == ProjectKind::Desktop && tier != "backend" && tier != "workers"));
        if js
            && kind == ProjectKind::Desktop
            && let Some(ui) = &self.ui_root
            && !(ui.is_empty() || path.starts_with(&format!("{ui}/")))
        {
            let pkg = self
                .pkgs
                .iter()
                .filter(|(r, _)| r.is_empty() || path.starts_with(&format!("{r}/")))
                .max_by_key(|(r, _)| r.len());
            if let Some((r, n)) = pkg {
                return (format!("proc:browser:{r}"), format!("{n} (browser tab)"));
            }
        }
        if ui {
            if kind == ProjectKind::Desktop {
                return ("proc:window".into(), "App window (web view)".into());
            }
            return ("proc:browser".into(), "Browser tab".into());
        }
        if kind == ProjectKind::Desktop
            && matches!(f.scan.language, Some(Language::Rust | Language::Go))
        {
            return ("proc:app".into(), "App native process".into());
        }
        let l = f.scan.language.unwrap_or(Language::Python);
        let r = lang_runtime(l);
        let n = if tier == "workers" {
            format!("{} worker", r.name)
        } else if js {
            "Node.js server".into()
        } else {
            format!("{} process", r.name)
        };
        (
            format!("proc:{}", r.name.to_ascii_lowercase().replace(' ', "-")),
            n,
        )
    }

    fn proc(&mut self, id: &str, name: &str) -> &mut Proc {
        self.procs.entry(id.to_owned()).or_insert_with(|| Proc {
            name: name.to_owned(),
            runtime: String::new(),
            procs: Vec::new(),
            parts: Vec::new(),
            limit: None,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn part(
        &mut self,
        holder: (&str, &str),
        what: impl Into<String>,
        kind: K,
        low: u64,
        high: u64,
        basis: impl Into<String>,
        proof: Vec<String>,
        unbounded: bool,
        gpu: bool,
    ) {
        let what = what.into();
        let pr = self.proc(holder.0, holder.1);
        if let Some(x) = pr.parts.iter_mut().find(|x| x.what == what) {
            x.proof.extend(proof);
            x.proof.sort();
            x.proof.dedup();
            x.proof.truncate(6);
            return;
        }
        let id = format!("{}#{}", holder.0, pr.parts.len());
        pr.parts.push(FootPart {
            id,
            what,
            kind,
            low,
            high: high.max(low),
            gpu,
            basis: basis.into(),
            unbounded,
            proof,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn store(
        &mut self,
        holder: &str,
        what: impl Into<String>,
        kind: S,
        paths: Vec<StorePath>,
        own: bool,
        lifetime: L,
        size: Option<String>,
        cleanup: impl Into<String>,
        env: Option<&str>,
        unbounded: bool,
        proof: Vec<String>,
        explain: impl Into<String>,
    ) {
        let what = what.into();
        if let Some(x) = self
            .stores
            .iter_mut()
            .find(|x| x.what == what && x.holder == holder)
        {
            x.proof.extend(proof);
            x.proof.sort();
            x.proof.dedup();
            x.proof.truncate(6);
            return;
        }
        self.stores.push(FootStore {
            id: String::new(),
            what,
            kind,
            holder: holder.to_owned(),
            paths,
            own,
            lifetime,
            size,
            cleanup: cleanup.into(),
            env: env.map(str::to_owned),
            unbounded,
            proof,
            explain: explain.into(),
        });
    }

    /// Size of a project file named by a string literal (`data/books.csv`).
    fn file_size(&self, lit: &str, from: &str) -> Option<(String, u64)> {
        let lit = lit.trim_start_matches("./");
        if lit.len() < 3 || lit.contains("://") || lit.contains('{') {
            return None;
        }
        let dir = from.rsplit_once('/').map(|x| x.0).unwrap_or("");
        let joined = if dir.is_empty() {
            lit.to_owned()
        } else {
            format!("{dir}/{lit}")
        };
        for cand in [lit, joined.as_str()] {
            if let Some(s) = self.sizes.get(cand) {
                return Some((cand.to_owned(), *s));
            }
            if let Ok(m) = std::fs::metadata(self.root.join(cand))
                && m.is_file()
            {
                return Some((cand.to_owned(), m.len()));
            }
        }
        // `books.csv` read from the working directory: match a unique file name.
        let mut hits = self
            .sizes
            .iter()
            .filter(|(k, _)| k.rsplit('/').next() == Some(lit));
        match (hits.next(), hits.next()) {
            (Some((k, s)), None) => Some(((*k).to_owned(), *s)),
            _ => None,
        }
    }

    fn app_name(&self) -> String {
        self.app_id
            .clone()
            .unwrap_or_else(|| self.g.repo_name.clone())
    }
}

/// Test functions run under the test runner, not when the project runs.
fn is_test_fn(f: &ark_parse::FnFact) -> bool {
    f.name.starts_with("test_")
        || f.qualname
            .split("::")
            .any(|seg| seg == "tests" || seg.ends_with("_tests"))
        || f.decorators.iter().any(|d| {
            let d = d.replace(' ', "");
            d.contains("#[test]") || d.contains("::test]") || d.contains("pytest.")
        })
}

fn is_test_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name == "tests.rs"
        || name.starts_with("test_")
        || name.ends_with("_test.go")
        || name.ends_with("_test.py")
        || name.contains(".test.")
        || name.contains(".spec.")
        || path
            .split('/')
            .any(|d| d == "tests" || d == "__tests__" || d == "test")
}

fn calls(f: &ParsedFile) -> impl Iterator<Item = &CallFact> {
    f.facts
        .functions
        .iter()
        .filter(|x| !is_test_fn(x))
        .flat_map(|x| x.calls.iter())
        .chain(f.facts.top_calls.iter())
}

/// `name.gguf` literals in a source file (consts and URLs the call facts do not keep).
fn gguf_names(root: &Path, path: &str) -> Vec<(String, u32)> {
    let Ok(t) = std::fs::read_to_string(root.join(path)) else {
        return Vec::new();
    };
    let mut out: Vec<(String, u32)> = Vec::new();
    for (i, line) in t.lines().enumerate() {
        if line.trim_start().starts_with("//") || line.contains("assert") {
            continue;
        }
        let low = line.to_ascii_lowercase();
        let mut rest = low.as_str();
        while let Some(k) = rest.find(".gguf") {
            let head = &rest[..k];
            let start = head
                .rfind(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
                .map(|x| x + 1)
                .unwrap_or(0);
            let name = format!("{}.gguf", &head[start..]);
            if name.len() > 8 && !out.iter().any(|o| o.0 == name) {
                out.push((name, i as u32 + 1));
            }
            rest = &rest[k + 5..];
        }
    }
    out
}

fn recv(c: &CallFact) -> &str {
    c.receiver.as_deref().unwrap_or("")
}

fn kw<'a>(c: &'a CallFact, k: &str) -> Option<&'a str> {
    c.kwargs
        .iter()
        .find(|(a, _)| a == k)
        .map(|(_, v)| v.trim_matches(['"', '\'']))
}

/// `10 * 1024 * 1024`, `10485760`, `1e6` -> bytes.
fn num(v: &str) -> Option<u64> {
    let mut acc: f64 = 1.0;
    for t in v.split('*') {
        acc *= t.trim().replace('_', "").parse::<f64>().ok()?;
    }
    (acc >= 0.0).then_some(acc as u64)
}

/// Tauri `identifier` (tauri.conf.json) or Electron/package `name`, for the app folders.
fn read_app_id(root: &Path, files: &[ScannedFile]) -> Option<String> {
    let read = |path: &str, key: &str| -> Option<String> {
        let t = std::fs::read_to_string(root.join(path)).ok()?;
        let v: serde_json::Value = serde_json::from_str(&t).ok()?;
        v.get(key)?.as_str().map(str::to_owned)
    };
    files
        .iter()
        .filter(|f| f.path.ends_with("tauri.conf.json"))
        .find_map(|f| read(&f.path, "identifier"))
}

fn electron_name(root: &Path) -> Option<String> {
    let t = std::fs::read_to_string(root.join("package.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&t).ok()?;
    v.get("productName")
        .or_else(|| v.get("name"))?
        .as_str()
        .map(str::to_owned)
}

pub fn build(
    root: &Path,
    g: &SystemArchitectureGraph,
    scanned: &[ScannedFile],
    app: &[ParsedFile],
    externals: &BTreeMap<String, BTreeSet<String>>,
) -> Option<Footprint> {
    if app.is_empty() {
        return None;
    }
    let services: &[Service] = g
        .insights
        .as_ref()
        .and_then(|i| i.deployment.as_ref())
        .map(|d| d.services.as_slice())
        .unwrap_or(&[]);
    let mut tier_of = BTreeMap::new();
    for t in &g.tiers {
        let name = format!("{:?}", t.label).to_ascii_lowercase();
        for cl in &t.clusters {
            for f in &cl.files {
                tier_of.insert(f.path.as_str(), name.clone());
            }
        }
    }
    let all_ext: BTreeSet<&str> = externals.values().flatten().map(String::as_str).collect();
    let tauri = all_ext.contains("tauri") || all_ext.contains("@tauri-apps/api");
    let electron = all_ext.contains("electron");
    let mut c = Ctx {
        g,
        root,
        services,
        tier_of,
        procs: BTreeMap::new(),
        stores: Vec::new(),
        app_id: read_app_id(root, scanned).or_else(|| electron.then(|| electron_name(root))?),
        sizes: scanned.iter().map(|f| (f.path.as_str(), f.size)).collect(),
        ui_root: None,
        pkgs: g
            .insights
            .as_ref()
            .map(|i| {
                i.packages
                    .iter()
                    .map(|p| (p.root.clone(), p.name.clone()))
                    .collect()
            })
            .unwrap_or_default(),
    };
    // The window's UI package: the one that imports the desktop shell's JS API.
    let ui_file = externals.iter().find_map(|(path, pk)| {
        (pk.contains("@tauri-apps/api") || pk.contains("electron")).then_some(path.as_str())
    });
    if let Some(uf) = ui_file {
        c.ui_root = c
            .pkgs
            .iter()
            .filter(|(r, _)| r.is_empty() || uf.starts_with(&format!("{r}/")))
            .max_by_key(|(r, _)| r.len())
            .map(|(r, _)| r.clone());
    }

    // 1. Processes and their runtimes.
    for s in services {
        let img = s.image.as_deref().unwrap_or("").to_ascii_lowercase();
        let hit = IMAGES
            .iter()
            .find(|(k, ..)| img.contains(k) || s.name.to_ascii_lowercase().contains(k));
        let built = s.build_context.is_some() && s.code_files > 0;
        let pr = c.proc(&s.id, &s.name);
        pr.limit = s.memory_limit;
        pr.procs.push(s.name.clone());
        if built {
            continue; // runtime comes from its code below
        }
        pr.runtime = s.image.clone().unwrap_or_else(|| "container".into());
        if let Some((k, lo, hi, basis)) = hit {
            let (mut lo, mut hi) = (mb(*lo), mb(*hi));
            let mut basis = (*basis).to_owned();
            if *k == "redis" || *k == "valkey" {
                let cmd = s.command.as_deref().unwrap_or("");
                let toks: Vec<&str> = cmd.split_whitespace().collect();
                if let Some(m) = toks
                    .iter()
                    .position(|t| *t == "--maxmemory")
                    .and_then(|i| toks.get(i + 1))
                    .and_then(|v| parse_size(v))
                {
                    hi += m;
                    lo += m / 10;
                    basis.push_str(&format!(" maxmemory caps the data at {}.", fmt(m)));
                }
            }
            if let Some(l) = s.memory_limit {
                hi = hi.min(l);
                lo = lo.min(hi);
            }
            c.part(
                (&s.id, &s.name),
                format!("{} server", s.name),
                K::Service,
                lo,
                hi,
                basis,
                vec![s.declared_in.clone()],
                false,
                false,
            );
        }
    }

    // Per-file: runtime of its process, heavy libraries.
    for f in app {
        if is_test_file(&f.scan.path) {
            continue;
        }
        let Some(lang) = f.scan.language else {
            continue;
        };
        let (hid, hname) = c.holder(f);
        let path = f.scan.path.as_str();
        // runtime
        let rt_set = c.procs.get(&hid).is_some_and(|p| !p.runtime.is_empty());
        if !rt_set {
            let (rname, lo, hi, basis, names): (String, u64, u64, String, Vec<String>) =
                match hid.as_str() {
                    "proc:window" if tauri => (
                        "System web view (WebView2 / WKWebView / WebKitGTK)".into(),
                        mb(80),
                        mb(250),
                        "Tauri draws the window with the system web view. On Windows WebView2 runs as several msedgewebview2 processes (browser, renderer, GPU) totalling about 80 to 250 MB; WKWebView on macOS is lighter.".into(),
                        vec!["msedgewebview2".into(), "WebKitWebProcess".into(), "com.apple.WebKit".into()],
                    ),
                    "proc:window" if electron => (
                        "Electron (Chromium + Node.js)".into(),
                        mb(150),
                        mb(350),
                        "Electron ships its own Chromium: a main process, a renderer per window and a GPU process, about 150 to 350 MB together.".into(),
                        vec!["electron".into()],
                    ),
                    "proc:window" => (
                        "Web view".into(),
                        mb(80),
                        mb(250),
                        "A desktop web view runs its own renderer and GPU processes, about 80 to 250 MB.".into(),
                        vec![],
                    ),
                    h if h.starts_with("proc:browser") => (
                        "Browser tab".into(),
                        mb(50),
                        mb(150),
                        "One browser tab running a single-page app: its renderer process, the JS heap and the DOM, about 50 to 150 MB on top of the browser already open.".into(),
                        vec![],
                    ),
                    _ => {
                        let r = lang_runtime(lang);
                        let mut names: Vec<String> =
                            r.procs.iter().map(|s| (*s).to_owned()).collect();
                        if hid == "proc:app"
                            && let Some(id) = &c.app_id
                        {
                            names.push(id.rsplit('.').next().unwrap_or(id).to_owned());
                        }
                        names.push(g.repo_name.to_ascii_lowercase());
                        (r.name.into(), r.low, r.high, r.basis.into(), names)
                    }
                };
            let pr = c.proc(&hid, &hname);
            pr.runtime = rname.clone();
            pr.procs.extend(names);
            c.part(
                (&hid, &hname),
                rname,
                K::Runtime,
                lo,
                hi,
                basis,
                Vec::new(),
                false,
                false,
            );
        }
        // libraries
        if let Some(pkgs) = externals.get(path) {
            for pkg in pkgs {
                let line = f
                    .facts
                    .imports
                    .iter()
                    .find(|i| ark_link::external_package(lang, &i.source).as_deref() == Some(pkg))
                    .map(|i| i.line)
                    .unwrap_or(1);
                if let Some((_, lo, hi, note)) = LIBS.iter().find(|(n, ..)| n == pkg) {
                    // Next.js code shown in a tab still runs a Node server to serve it.
                    let (lid, lname) = if pkg == "next" && hid.starts_with("proc:browser") {
                        let r = hid
                            .trim_start_matches("proc:browser")
                            .trim_start_matches(':');
                        let id = format!("proc:next:{r}");
                        let name = format!(
                            "{} server (Next.js)",
                            hname.trim_end_matches(" (browser tab)")
                        );
                        if !c.procs.contains_key(&id) {
                            let rt = lang_runtime(Language::JavaScript);
                            let pr = c.proc(&id, &name);
                            pr.runtime = "Node.js".into();
                            pr.procs.push("node".into());
                            c.part(
                                (&id, &name),
                                "Node.js",
                                K::Runtime,
                                rt.low,
                                rt.high,
                                rt.basis,
                                Vec::new(),
                                false,
                                false,
                            );
                        }
                        (id, name)
                    } else {
                        (hid.clone(), hname.clone())
                    };
                    c.part(
                        (&lid, &lname),
                        pkg.clone(),
                        K::Library,
                        mb(*lo),
                        mb(*hi),
                        format!("{note} Typical size once imported: {lo} to {hi} MB."),
                        vec![at(path, line)],
                        false,
                        false,
                    );
                }
                if let Some((_, label)) = CHILD_BROWSER.iter().find(|(n, _)| pkg.starts_with(n)) {
                    let id = "proc:headless";
                    let name = format!("Headless browser ({label})");
                    c.proc(id, &name).runtime = "Chromium".into();
                    c.proc(id, &name).procs.push("chrome".into());
                    c.part(
                        (id, &name),
                        "Chromium",
                        K::Runtime,
                        mb(150),
                        mb(400),
                        format!("{label} starts a separate Chromium; each page it opens adds 30 to 100 MB."),
                        vec![at(path, line)],
                        false,
                        false,
                    );
                    c.store(
                        id,
                        format!("Browser downloaded by {label}"),
                        S::Cache,
                        if *label == "Playwright" {
                            vec![
                                p("windows", "%LOCALAPPDATA%\\ms-playwright"),
                                p("macos", "~/Library/Caches/ms-playwright"),
                                p("linux", "~/.cache/ms-playwright"),
                            ]
                        } else {
                            home(".cache/puppeteer")
                        },
                        false,
                        L::Persistent,
                        Some("about 150 to 500 MB per browser".into()),
                        "Kept until you delete the folder; shared by every project that uses it.",
                        Some(if *label == "Playwright" {
                            "PLAYWRIGHT_BROWSERS_PATH"
                        } else {
                            "PUPPETEER_CACHE_DIR"
                        }),
                        false,
                        vec![at(path, line)],
                        "The install step downloads a full browser build here once.",
                    );
                }
            }
        }
    }

    // Models a service loads from its start command (`llama-server -m model.gguf`).
    let mut svc_models: Vec<String> = Vec::new();
    for sv in services {
        let cmd = sv.command.as_deref().unwrap_or("");
        let toks: Vec<String> = cmd
            .split(|ch: char| ch.is_whitespace() || matches!(ch, '[' | ']' | ',' | '"' | '\''))
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
            .collect();
        let Some(model) = toks
            .iter()
            .position(|t| t == "-m" || t == "--model")
            .and_then(|i| toks.get(i + 1))
        else {
            continue;
        };
        let name = model.rsplit('/').next().unwrap_or(model).to_owned();
        svc_models.push(name.to_ascii_lowercase());
        let gpu = sv.gpu || toks.iter().any(|t| t == "-ngl" || t == "--n-gpu-layers");
        let ctx = toks
            .iter()
            .position(|t| t == "-c" || t == "--ctx-size")
            .and_then(|i| toks.get(i + 1))
            .and_then(|v| v.parse::<u64>().ok());
        let proof = vec![sv.declared_in.clone()];
        let Some((pb, src)) = params_of(&name) else {
            c.part((&sv.id, &sv.name), format!("Model weights ({name})"), K::Model, 0, 0, format!("The parameter count of {name} is not in its name; its file size is what it takes once loaded."), proof, false, gpu);
            continue;
        };
        let (bpp, pl) = precision(&name, (0.58, "4-bit quantized"));
        let w = pb * 1e9 * bpp;
        c.part(
            (&sv.id, &sv.name),
            format!("Model weights ({name})"),
            K::Model,
            w as u64,
            (w * 1.1) as u64,
            format!("{pb} billion parameters ({src}) x {bpp} bytes ({pl}) = {}. llama.cpp memory-maps the file, so this is about its size.", fmt(w as u64)),
            proof.clone(),
            false,
            gpu,
        );
        let embed = toks
            .iter()
            .any(|t| t == "--embeddings" || t == "--embedding");
        if !embed {
            let n = ctx.unwrap_or(4096);
            c.part(
                (&sv.id, &sv.name),
                format!("KV cache ({n} tokens)"),
                K::ModelWork,
                (pb * 16.0 * 1024.0) as u64 * n,
                (pb * 64.0 * 1024.0) as u64 * n,
                format!("Keys and values of every token in the context window ({n}, {}). About 16 KB per token per billion parameters with grouped-query attention, up to 64 KB without it, at 16-bit.", if ctx.is_some() { "set by -c" } else { "assumed; -c is not set, and newer llama.cpp builds may use the model's full context" }),
                proof,
                false,
                gpu,
            );
        }
    }

    // 2. Models: AI stages that run here.
    if let Some(ai) = g.insights.as_ref().and_then(|i| i.ai.as_ref()) {
        for st in &ai.stages {
            if !matches!(
                st.role,
                AiRole::Embedder | AiRole::Llm | AiRole::Reranker | AiRole::NeuralLayer
            ) {
                continue;
            }
            let base = st.name.split('.').next().unwrap_or(&st.name);
            if REMOTE.contains(&base) {
                continue;
            }
            let lname = st
                .params
                .get("model")
                .map(|m| m.trim_matches(['"', '\'']).to_ascii_lowercase())
                .unwrap_or_default();
            if !lname.is_empty()
                && svc_models
                    .iter()
                    .any(|m| m.contains(lname.trim_end_matches(".gguf")))
            {
                continue; // counted on the service that loads it
            }
            let get = |keys: &[&str]| {
                keys.iter()
                    .find_map(|k| st.params.get(*k))
                    .map(|v| v.trim_matches(['"', '\'']).to_owned())
            };
            let Some(model) = get(&[
                "model",
                "model_name",
                "model_id",
                "repo_id",
                "pretrained_model_name_or_path",
                "model_path",
            ]) else {
                continue;
            };
            let path = st.file_id.strip_prefix("file:").unwrap_or(&st.file_id);
            let Some(pf) = app.iter().find(|f| f.scan.path == path) else {
                continue;
            };
            let lib = st.library.to_ascii_lowercase();
            let vllm = lib.contains("vllm")
                || st.params.contains_key("gpu_memory_utilization")
                || externals.get(path).is_some_and(|e| e.contains("vllm"));
            let ollama = lib.contains("ollama") || st.name.contains("Ollama");
            let (hid, hname) = if ollama {
                services
                    .iter()
                    .find(|s| {
                        s.name.contains("ollama")
                            || s.image.as_deref().unwrap_or("").contains("ollama")
                    })
                    .map(|s| (s.id.clone(), s.name.clone()))
                    .unwrap_or_else(|| ("proc:ollama".into(), "Ollama server".into()))
            } else {
                c.holder(pf)
            };
            if hid == "proc:ollama" && !c.procs.contains_key("proc:ollama") {
                c.proc("proc:ollama", "Ollama server").runtime = "Ollama".into();
                c.proc("proc:ollama", "Ollama server")
                    .procs
                    .push("ollama".into());
                c.part(
                    ("proc:ollama", "Ollama server"),
                    "Ollama",
                    K::Runtime,
                    mb(30),
                    mb(80),
                    "The Ollama server process; models load into a runner it starts.",
                    Vec::new(),
                    false,
                    false,
                );
                c.store(
                    "proc:ollama",
                    "Ollama models",
                    S::Models,
                    home(".ollama/models"),
                    false,
                    L::Persistent,
                    None,
                    "Kept until `ollama rm`; shared with every app that uses Ollama.",
                    Some("OLLAMA_MODELS"),
                    false,
                    vec![at(path, st.line)],
                    "`ollama pull` writes each model's layers here once; the server memory-maps them on load.",
                );
            }
            let gpu = st.params.iter().any(|(k, v)| {
                (k == "device" || k == "device_map")
                    && (v.contains("cuda") || v.contains("auto") || v.contains("mps"))
            }) || vllm
                || services.iter().any(|s| s.id == hid && s.gpu);
            let settings: String = st.params.values().cloned().collect::<Vec<_>>().join(" ");
            let default = if ollama || model.contains(':') || model.ends_with(".gguf") {
                (0.58, "4-bit quantized, Ollama's default")
            } else if gpu {
                (2.0, "16-bit floats, usual on a GPU")
            } else {
                (4.0, "32-bit floats, the default when no dtype is set")
            };
            let (bpp, plabel) = precision(&format!("{model} {settings}"), default);
            let proof = vec![at(path, st.line)];
            let Some((pb, src)) = params_of(&model) else {
                c.part(
                    (&hid, &hname),
                    format!("Model weights ({model})"),
                    K::Model,
                    0,
                    0,
                    format!("The size of {model} is not in its name and is not a model this app knows, so it is not counted. Weights take parameters x bytes per parameter."),
                    proof,
                    false,
                    gpu,
                );
                continue;
            };
            let w = pb * 1e9 * bpp;
            let (lo, hi) = (w as u64, (w * 1.15) as u64);
            c.part(
                (&hid, &hname),
                format!("Model weights ({model})"),
                K::Model,
                lo,
                hi,
                format!(
                    "{:.2} billion parameters ({src}) x {bpp} bytes each ({plabel}) = {}; up to 15% more for the runtime's buffers.",
                    pb,
                    fmt(lo)
                ),
                proof.clone(),
                false,
                gpu,
            );
            if st.role == AiRole::Llm {
                let (ctx, csrc) = match get(&[
                    "num_ctx",
                    "n_ctx",
                    "context_length",
                    "max_model_len",
                    "max_seq_len",
                    "context_window",
                ]) {
                    Some(v) => (v.parse::<u64>().unwrap_or(4096), "set in the code"),
                    None => (4096, "assumed; the code does not set it"),
                };
                // fp16 KV per token: ~16 KB per billion params with grouped-query attention,
                // up to ~64 KB without it.
                let kv8 = get(&["kv_cache_dtype", "cache_type_k"]).is_some_and(|v| v.contains('8'));
                let f = if kv8 { 0.5 } else { 1.0 };
                let lo = (pb * 16.0 * 1024.0 * f) as u64 * ctx;
                let hi = (pb * 64.0 * 1024.0 * f) as u64 * ctx;
                c.part(
                    (&hid, &hname),
                    format!("KV cache ({ctx} tokens)"),
                    K::ModelWork,
                    lo,
                    hi,
                    format!("Keys and values of every token in the context window ({ctx}, {csrc}). About 16 KB per token per billion parameters with grouped-query attention, up to 64 KB without it, at 16-bit{}.{}", if kv8 { ", halved for the 8-bit KV cache set here" } else { "" }, if vllm { " vLLM pre-allocates gpu_memory_utilization of the whole GPU for weights plus KV blocks, so the GPU looks full regardless." } else { "" }),
                    proof,
                    false,
                    gpu,
                );
            } else {
                let lo = mb(20).max((pb * 1e9 * 0.2) as u64);
                c.part(
                    (&hid, &hname),
                    format!("Activations while encoding ({model})"),
                    K::ModelWork,
                    lo,
                    lo * 4,
                    "Temporary tensors for one batch of text; bigger batches and longer texts take more, and it is freed after each batch.",
                    proof,
                    false,
                    gpu,
                );
            }
            // where the weights come from
            if !ollama {
                let repo = model.replace('/', "--");
                let hf = model.contains('/')
                    || lib.contains("sentence")
                    || lib.contains("hugging")
                    || lib.contains("transformers");
                if hf {
                    let full = if model.contains('/') {
                        model.clone()
                    } else if lib.contains("sentence") {
                        format!("sentence-transformers/{model}")
                    } else {
                        model.clone()
                    };
                    let dir = format!(".cache/huggingface/hub/models--{}", full.replace('/', "--"));
                    let _ = repo;
                    c.store(
                        &hid,
                        format!("Model download: {full}"),
                        S::Models,
                        home(&dir),
                        true,
                        L::Persistent,
                        Some(format!("about {}", fmt((pb * 1e9 * 4.0) as u64))),
                        "Kept in the Hugging Face cache until you delete it (`hf cache delete`); other projects reuse it.",
                        Some("HF_HOME / HF_HUB_CACHE"),
                        false,
                        vec![at(path, st.line)],
                        "Downloaded the first time the model is loaded, then read from here on every start.",
                    );
                }
            }
        }
    }

    // 3. Per-file calls: model files, data read whole, caches, temp, app folders, logs.
    for f in app {
        if is_test_file(&f.scan.path) {
            continue;
        }
        let path = f.scan.path.as_str();
        let (hid, hname) = c.holder(f);
        let lang = f.scan.language;
        let py = lang == Some(Language::Python);
        let rust = lang == Some(Language::Rust);
        let all: Vec<&CallFact> = calls(f).collect();
        // Lines of calls inside functions that create or write files.
        let writes = |c: &CallFact| {
            matches!(
                c.callee.as_str(),
                "create_dir_all"
                    | "create_dir"
                    | "write"
                    | "create"
                    | "makedirs"
                    | "mkdir"
                    | "mkdirSync"
                    | "writeFile"
                    | "writeFileSync"
                    | "to_csv"
                    | "save"
                    | "dump"
                    | "copy"
                    | "WriteFile"
                    | "MkdirAll"
                    | "Create"
                    | "persist"
            )
        };
        let writers: BTreeSet<u32> = f
            .facts
            .functions
            .iter()
            .filter(|x| !is_test_fn(x) && x.calls.iter().any(writes))
            .flat_map(|x| x.calls.iter().map(|c| c.line))
            .chain(
                f.facts
                    .top_calls
                    .iter()
                    .any(writes)
                    .then(|| f.facts.top_calls.iter().map(|c| c.line))
                    .into_iter()
                    .flatten(),
            )
            .collect();
        let deletes = all.iter().any(|x| {
            matches!(
                x.callee.as_str(),
                "rmtree"
                    | "remove_dir_all"
                    | "RemoveAll"
                    | "rmSync"
                    | "rm"
                    | "unlink"
                    | "remove_file"
                    | "cleanup"
            )
        });
        for call in &all {
            let r = recv(call);
            let s = call.first_string.as_deref().unwrap_or("");
            let pr = vec![at(path, call.line)];
            // GGUF / ONNX / safetensors model files named in the code
            let low = s.to_ascii_lowercase();
            if [".gguf", ".onnx", ".safetensors", ".pt", ".bin", ".pth"]
                .iter()
                .any(|e| low.ends_with(e))
                && low.len() > 6
            {
                let name = s.rsplit(['/', '\\']).next().unwrap_or(s).to_owned();
                let (size, how) = match c.file_size(s, path) {
                    Some((p, n)) => (Some(n), format!("{p} is {} on disk", fmt(n))),
                    None => match params_of(&name) {
                        Some((pb, _)) => {
                            let (bpp, pl) = precision(&name, (0.58, "4-bit quantized"));
                            (
                                Some((pb * 1e9 * bpp) as u64),
                                format!("{pb} billion parameters x {bpp} bytes ({pl})"),
                            )
                        }
                        None => (None, String::new()),
                    },
                };
                if let Some(n) = size {
                    let runtime_id = if c
                        .g
                        .memory_map
                        .iter()
                        .any(|m| m.holder == "proc:model-runtime")
                    {
                        (
                            "proc:model-runtime".to_owned(),
                            "Local model runtime".to_owned(),
                        )
                    } else {
                        (hid.clone(), hname.clone())
                    };
                    if runtime_id.0 == "proc:model-runtime"
                        && !c.procs.contains_key("proc:model-runtime")
                    {
                        let pr2 = c.proc("proc:model-runtime", "Local model runtime");
                        pr2.runtime = "llama.cpp server".into();
                        pr2.procs
                            .extend(["llama-server".to_owned(), "llama".to_owned()]);
                        c.part(
                            ("proc:model-runtime", "Local model runtime"),
                            "llama-server",
                            K::Runtime,
                            mb(20),
                            mb(60),
                            "llama.cpp's server binary before a model is loaded.",
                            Vec::new(),
                            false,
                            false,
                        );
                    }
                    c.part(
                        (&runtime_id.0, &runtime_id.1),
                        format!("Model weights ({name})"),
                        K::Model,
                        n,
                        n + n / 10,
                        format!("{how}. The file is memory-mapped, so RAM use is about its size once every layer has been read."),
                        pr.clone(),
                        false,
                        false,
                    );
                }
                continue;
            }
            // Data read whole into memory.
            let factor: Option<(f64, f64, &str)> = match call.callee.as_str() {
                "read_csv" | "read_table" => Some((
                    2.0,
                    5.0,
                    "pandas keeps each column as typed arrays plus Python strings for text, usually 2 to 5 times the CSV size",
                )),
                "read_json" => Some((3.0, 8.0, "pandas from JSON")),
                "read_parquet" | "read_feather" => Some((
                    3.0,
                    8.0,
                    "Parquet is compressed on disk; in memory it is usually 3 to 8 times bigger",
                )),
                "read_excel" => Some((3.0, 10.0, "spreadsheets expand to typed columns")),
                "load" | "loads" if r == "json" => Some((
                    4.0,
                    10.0,
                    "Python objects for parsed JSON take 4 to 10 times the text",
                )),
                "load" if r == "np" || r == "numpy" => {
                    Some((1.0, 1.1, "NumPy arrays load at their file size"))
                }
                "load" if r == "pickle" || r == "joblib" || r == "torch" => Some((
                    1.0,
                    3.0,
                    "unpickled objects are usually 1 to 3 times the file",
                )),
                "readFileSync" | "readFile" => Some((
                    1.0,
                    2.0,
                    "the file is read as one buffer (twice for a string)",
                )),
                "read_to_string" | "read" if r == "fs" || r.ends_with("fs") => {
                    Some((1.0, 1.0, "the whole file is read into one buffer"))
                }
                "loadtxt" | "genfromtxt" => Some((1.0, 3.0, "NumPy parses text into arrays")),
                _ => None,
            };
            if let Some((lo_f, hi_f, why)) = factor
                && let Some((fp, n)) = c.file_size(s, path)
                && n >= 64 * 1024
            {
                c.part(
                    (&hid, &hname),
                    format!("{} read into memory", fp.rsplit('/').next().unwrap_or(&fp)),
                    K::Data,
                    (n as f64 * lo_f) as u64,
                    (n as f64 * hi_f) as u64,
                    format!("{fp} is {} on disk; {why}.", fmt(n)),
                    pr.clone(),
                    false,
                    false,
                );
            }
            // Bounded caches made with a size.
            let cap = |keys: &[&str]| keys.iter().find_map(|k| kw(call, k)).map(str::to_owned);
            match call.callee.as_str() {
                "LRUCache" | "LruCache" | "TTLCache" | "LFUCache" => {
                    let n = cap(&["max", "maxsize", "capacity"]);
                    c.part(
                        (&hid, &hname),
                        format!("{} in {}", call.callee, path.rsplit('/').next().unwrap_or(path)),
                        K::Cache,
                        0,
                        0,
                        match &n {
                            Some(n) => format!("Holds at most {n} entries; the size of each entry decides the total."),
                            None => "Bounded by the capacity it is created with; the size of each entry decides the total.".into(),
                        },
                        pr.clone(),
                        false,
                        false,
                    );
                }
                "QueryClient" => c.part(
                    (&hid, &hname),
                    "React Query cache",
                    K::Cache,
                    0,
                    0,
                    "Keeps every fetched response in memory; unused ones are dropped after gcTime (5 minutes by default).",
                    pr.clone(),
                    false,
                    false,
                ),
                _ => {}
            }
            // Temp files.
            let tmp = match (call.callee.as_str(), r) {
                (
                    "NamedTemporaryFile"
                    | "TemporaryDirectory"
                    | "TemporaryFile"
                    | "SpooledTemporaryFile",
                    _,
                ) => Some(true),
                ("mkdtemp" | "mkstemp", _) => Some(false),
                ("MkdirTemp" | "CreateTemp", "os") => Some(false),
                // Only asks where the temp folder is: counts when the same function writes.
                ("gettempdir", _)
                | ("tmpdir", _)
                | ("TempDir", "os")
                | ("temp_dir", "env" | "std::env")
                    if writers.contains(&call.line) =>
                {
                    Some(false)
                }
                ("tempdir" | "tempfile" | "new", _)
                    if rust
                        && (r.is_empty()
                            || r.contains("NamedTempFile")
                            || r.contains("TempDir")
                            || r == "tempfile")
                        && (call.callee != "new" || r.contains("Temp")) =>
                {
                    Some(true)
                }
                ("mkdtempSync", _) => Some(false),
                _ => None,
            };
            if let Some(auto) = tmp {
                let cleanup = if auto {
                    "Deleted automatically when the file or folder object is closed or dropped."
                        .to_owned()
                } else if deletes {
                    "This file also deletes what it made, so it should not pile up; if the program crashes first, it stays until the OS cleans the temp folder.".to_owned()
                } else {
                    "Nothing in this file deletes it, so it stays until the OS or a disk-cleanup tool empties the temp folder. Windows does not clear %TEMP% on its own.".to_owned()
                };
                c.store(
                    &hid,
                    format!(
                        "Temporary files ({})",
                        path.rsplit('/').next().unwrap_or(path)
                    ),
                    S::Temp,
                    temp(""),
                    false,
                    L::Session,
                    None,
                    cleanup,
                    Some("TMPDIR / TEMP"),
                    !auto && !deletes,
                    pr.clone(),
                    format!(
                        "{}() writes scratch files to the system temp folder.",
                        call.callee
                    ),
                );
            }
            // App folders.
            let app_dir = match call.callee.as_str() {
                "app_data_dir" | "appDataDir" => Some(("App data folder", S::AppData, "data")),
                "app_local_data_dir" | "appLocalDataDir" => {
                    Some(("App local data folder", S::AppData, "local"))
                }
                "app_cache_dir" | "appCacheDir" => Some(("App cache folder", S::Cache, "cache")),
                "app_log_dir" | "appLogDir" => Some(("App log folder", S::Logs, "log")),
                "app_config_dir" | "appConfigDir" => {
                    Some(("App settings folder", S::AppData, "config"))
                }
                "user_data_dir" | "user_cache_dir" | "user_log_dir" if py => {
                    Some(match call.callee.as_str() {
                        "user_data_dir" => ("App data folder", S::AppData, "data"),
                        "user_cache_dir" => ("App cache folder", S::Cache, "cache"),
                        _ => ("App log folder", S::Logs, "log"),
                    })
                }
                "getPath" if s == "userData" => Some(("App data folder", S::AppData, "electron")),
                "getPath" if s == "temp" => Some(("Temporary files", S::Temp, "temp")),
                "cache_dir" | "data_dir" | "data_local_dir" if rust && r.contains("dirs") => {
                    Some(match call.callee.as_str() {
                        "cache_dir" => ("Cache folder", S::Cache, "cache"),
                        "data_local_dir" => ("App local data folder", S::AppData, "local"),
                        _ => ("App data folder", S::AppData, "data"),
                    })
                }
                "UserCacheDir" if r == "os" => Some(("Cache folder", S::Cache, "cache")),
                "UserConfigDir" if r == "os" => Some(("App settings folder", S::AppData, "config")),
                _ => None,
            };
            if let Some((what, kind, which)) = app_dir {
                let id = if py && !s.is_empty() {
                    s.to_owned()
                } else {
                    c.app_name()
                };
                let paths = match which {
                    "data" => vec![
                        p("windows", format!("%APPDATA%\\{id}")),
                        p("macos", format!("~/Library/Application Support/{id}")),
                        p("linux", format!("~/.local/share/{id}")),
                    ],
                    "local" => vec![
                        p("windows", format!("%LOCALAPPDATA%\\{id}")),
                        p("macos", format!("~/Library/Application Support/{id}")),
                        p("linux", format!("~/.local/share/{id}")),
                    ],
                    "config" => vec![
                        p("windows", format!("%APPDATA%\\{id}")),
                        p("macos", format!("~/Library/Application Support/{id}")),
                        p("linux", format!("~/.config/{id}")),
                    ],
                    "cache" => vec![
                        p("windows", format!("%LOCALAPPDATA%\\{id}")),
                        p("macos", format!("~/Library/Caches/{id}")),
                        p("linux", format!("~/.cache/{id}")),
                    ],
                    "log" => vec![
                        p("windows", format!("%LOCALAPPDATA%\\{id}\\logs")),
                        p("macos", format!("~/Library/Logs/{id}")),
                        p("linux", format!("~/.local/share/{id}/logs")),
                    ],
                    "electron" => vec![
                        p("windows", format!("%APPDATA%\\{id}")),
                        p("macos", format!("~/Library/Application Support/{id}")),
                        p("linux", format!("~/.config/{id}")),
                    ],
                    _ => temp(""),
                };
                let own = which != "temp";
                c.store(
                    &hid,
                    what,
                    kind,
                    paths,
                    own,
                    if kind == S::Temp { L::Session } else { L::Persistent },
                    None,
                    match kind {
                        S::Cache => "Safe to delete: the app rebuilds it, only slower the first time. Uninstalling may leave it behind.",
                        S::Logs => "Kept until the app or you delete old logs.",
                        S::Temp => "Until the OS empties the temp folder.",
                        _ => "Kept between runs; usually left behind when the app is uninstalled.",
                    },
                    None,
                    false,
                    pr.clone(),
                    format!("{}() returns this folder; what the app writes inside lives here.", call.callee),
                );
            }
            // SQLite and other embedded database files.
            let db = (call.callee == "connect" && r == "sqlite3")
                || (call.callee == "open" && r == "Connection")
                || (call.callee == "Database"
                    && (s.ends_with(".db") || s.ends_with(".sqlite") || s.ends_with(".sqlite3")))
                || (call.callee == "create_engine" && s.starts_with("sqlite:///"));
            if db {
                let file = s.trim_start_matches("sqlite:///");
                let shown = if file.is_empty() {
                    "a path built at runtime".to_owned()
                } else {
                    file.to_owned()
                };
                let size = c.file_size(file, path).map(|(_, n)| fmt(n));
                c.store(
                    &hid,
                    format!("SQLite database ({shown})"),
                    S::Database,
                    if file.is_empty() || file == ":memory:" {
                        vec![p("any", "set at runtime")]
                    } else {
                        vec![p("any", format!("<project>/{file}"))]
                    },
                    true,
                    L::Persistent,
                    size,
                    "Grows with the rows written; SQLite never shrinks the file unless VACUUM runs.",
                    None,
                    true,
                    pr.clone(),
                    "An embedded database in one file, plus -wal and -shm files next to it while open.",
                );
            }
            // Log files.
            let log = match call.callee.as_str() {
                "FileHandler" | "WatchedFileHandler" if py => Some((None, true)),
                "RotatingFileHandler" if py => {
                    let mx = kw(call, "maxBytes").and_then(num);
                    let n = kw(call, "backupCount").and_then(num);
                    match (mx, n) {
                        (Some(m), Some(n)) if m > 0 && n > 0 => Some((
                            Some(format!(
                                "up to {} x {} files = {}",
                                fmt(m),
                                n + 1,
                                fmt(m * (n + 1))
                            )),
                            false,
                        )),
                        _ => Some((None, mx.is_none_or(|m| m == 0))),
                    }
                }
                "TimedRotatingFileHandler" if py => Some((
                    kw(call, "backupCount").map(|n| format!("keeps {n} old files")),
                    kw(call, "backupCount").is_none_or(|n| n == "0"),
                )),
                "basicConfig" if py && kw(call, "filename").is_some() => Some((None, true)),
                "daily" | "hourly" | "minutely" | "never" if r.contains("rolling") => {
                    Some((None, true))
                }
                "createWriteStream" if low.ends_with(".log") => Some((None, true)),
                _ => None,
            };
            if let Some((size, unbounded)) = log {
                let file = kw(call, "filename")
                    .map(str::to_owned)
                    .unwrap_or_else(|| s.to_owned());
                c.store(
                    &hid,
                    format!("Log file{}", if file.is_empty() { String::new() } else { format!(" ({file})") }),
                    S::Logs,
                    vec![p("any", if file.is_empty() { "set at runtime".into() } else { format!("<project>/{file}") })],
                    true,
                    L::Persistent,
                    size,
                    if unbounded {
                        "Nothing rotates or deletes it, so it grows for as long as the program runs."
                    } else {
                        "Rotated: old files are deleted once the limit is reached."
                    },
                    None,
                    unbounded,
                    pr.clone(),
                    "Every log line the program writes ends up here.",
                );
            }
            // Model caches that libraries fill on their own.
            if (call.callee == "download" && r == "nltk")
                || call.callee == "load_model" && r == "whisper"
            {
                let (what, dir) = if r == "nltk" {
                    ("NLTK data", "nltk_data")
                } else {
                    ("Whisper models", ".cache/whisper")
                };
                c.store(
                    &hid,
                    what,
                    S::Models,
                    home(dir),
                    false,
                    L::Persistent,
                    None,
                    "Kept until you delete the folder.",
                    None,
                    false,
                    pr.clone(),
                    "Downloaded on first use and reused after.",
                );
            }
            if call.callee == "TextEmbedding"
                || call.callee == "TextEmbedding::try_new"
                || (r == "TextEmbedding" && call.callee == "try_new")
            {
                c.store(
                    &hid,
                    "fastembed model cache",
                    S::Models,
                    if rust { vec![p("any", "<working folder>/.fastembed_cache")] } else { temp("fastembed_cache") },
                    !rust,
                    L::Persistent,
                    None,
                    if rust { "Kept next to wherever the program was started; set FASTEMBED_CACHE_DIR to choose." } else { "In the temp folder, so the OS may delete it and force a new download." },
                    Some("FASTEMBED_CACHE_DIR"),
                    false,
                    pr.clone(),
                    "fastembed downloads its ONNX model on first use.",
                );
            }
            // Browser storage.
            let br = if r.ends_with("localStorage") && call.callee == "setItem" {
                Some((
                    "localStorage",
                    L::Persistent,
                    "Up to about 5 MB per site, kept until site data is cleared.",
                ))
            } else if r.ends_with("sessionStorage") && call.callee == "setItem" {
                Some(("sessionStorage", L::Session, "Cleared when the tab closes."))
            } else if r.ends_with("indexedDB") && call.callee == "open" {
                Some((
                    "IndexedDB",
                    L::Persistent,
                    "Can hold hundreds of MB, up to the browser's quota (a share of free disk); kept until site data is cleared.",
                ))
            } else if r.ends_with("caches") && call.callee == "open" {
                Some((
                    "Cache Storage",
                    L::Persistent,
                    "Responses saved by the page or service worker; counts against the same quota as IndexedDB.",
                ))
            } else if call.callee == "persist" && r.is_empty() && !py {
                Some((
                    "localStorage (persisted store)",
                    L::Persistent,
                    "The store writes its state to localStorage on every change.",
                ))
            } else {
                None
            };
            if let Some((what, life, cleanup)) = br {
                let key = if s.is_empty() || call.callee == "persist" {
                    String::new()
                } else {
                    format!(" \"{s}\"")
                };
                let paths = if tauri {
                    vec![
                        p(
                            "windows",
                            format!("%LOCALAPPDATA%\\{}\\EBWebView", c.app_name()),
                        ),
                        p("macos", format!("~/Library/WebKit/{}", c.app_name())),
                        p("linux", format!("~/.local/share/{}", c.app_name())),
                    ]
                } else if electron {
                    vec![
                        p(
                            "windows",
                            format!("%APPDATA%\\{}\\Local Storage", c.app_name()),
                        ),
                        p(
                            "macos",
                            format!(
                                "~/Library/Application Support/{}/Local Storage",
                                c.app_name()
                            ),
                        ),
                        p("linux", format!("~/.config/{}/Local Storage", c.app_name())),
                    ]
                } else {
                    vec![p("any", "inside the browser profile, per site")]
                };
                let own = tauri || electron;
                c.store(
                    "browser",
                    format!("{what}{key}"),
                    S::Browser,
                    paths,
                    own,
                    life,
                    None,
                    cleanup,
                    None,
                    what == "IndexedDB",
                    pr.clone(),
                    "Kept by the browser engine for this site, not by the program.",
                );
            }
        }
        // Unbounded in-memory caches: @cache / @lru_cache(maxsize=None).
        for func in &f.facts.functions {
            for d in &func.decorators {
                let d = d.trim_start_matches('@').replace("functools.", "");
                let (bounded, label) = if d == "cache" || d == "cache()" {
                    (false, "@cache".to_owned())
                } else if d.starts_with("lru_cache") {
                    if d.contains("maxsize=None") {
                        (false, "@lru_cache(maxsize=None)".into())
                    } else {
                        let n = d
                            .split("maxsize=")
                            .nth(1)
                            .map(|x| x.trim_end_matches(')').to_owned())
                            .unwrap_or_else(|| "128".into());
                        (true, format!("@lru_cache({n})"))
                    }
                } else if d.starts_with("st.cache_data") || d.starts_with("st.cache_resource") {
                    (
                        d.contains("max_entries") || d.contains("ttl"),
                        d.split('(').next().unwrap_or(&d).to_owned(),
                    )
                } else if d.starts_with("cached(") || d.starts_with("memoize") {
                    (
                        d.contains("maxsize") || d.contains("TTLCache") || d.contains("LRUCache"),
                        d.split('(').next().unwrap_or(&d).to_owned(),
                    )
                } else {
                    continue;
                };
                c.part(
                    (&hid, &hname),
                    format!("{label} on {}()", func.name),
                    K::Cache,
                    0,
                    0,
                    if bounded {
                        format!("{label} keeps the most recent results of {}(); the total is that count times the size of one result.", func.name)
                    } else {
                        format!("{label} keeps every distinct result of {}() for the life of the process, with no limit.", func.name)
                    },
                    vec![at(path, func.line_start)],
                    !bounded,
                    false,
                );
            }
        }
    }

    // Caching settings the AI catalog recognized (KV cache options, semantic caches ...).
    if let Some(ins) = &g.insights {
        for m in &ins.memory_techniques {
            let path = m.file_id.strip_prefix("file:").unwrap_or(&m.file_id);
            let Some(pf) = app.iter().find(|f| f.scan.path == path) else {
                continue;
            };
            if m.name.to_ascii_lowercase().contains("model weights") {
                continue; // sized with the model itself
            }
            // A Redis or Ollama setting lives in that service, not in the code calling it.
            let eng = m.engine.to_ascii_lowercase();
            let (hid, hname) = services
                .iter()
                .find(|sv| {
                    let img = sv.image.as_deref().unwrap_or("").to_ascii_lowercase();
                    eng.split([' ', '/']).any(|w| {
                        w.len() > 3 && (img.contains(w) || sv.name.to_ascii_lowercase().contains(w))
                    })
                })
                .map(|sv| (sv.id.clone(), sv.name.clone()))
                .unwrap_or_else(|| c.holder(pf));
            c.part(
                (&hid, &hname),
                format!("{} ({})", m.name, m.engine),
                K::Cache,
                0,
                0,
                format!("{} {}", m.setting, m.explain),
                vec![at(path, m.line)],
                false,
                false,
            );
        }
    }

    // Models a local runtime child process loads (llama-server -m <file>).
    let runtime_files: BTreeSet<&str> = g
        .memory_map
        .iter()
        .filter(|m| m.holder == "proc:model-runtime")
        .flat_map(|m| m.proof.iter())
        .map(|p| p.rsplit_once(':').map(|x| x.0).unwrap_or(p))
        .collect();
    if !runtime_files.is_empty() {
        let (rid, rname) = ("proc:model-runtime", "Local model runtime");
        if !c.procs.contains_key(rid) {
            let pr = c.proc(rid, rname);
            pr.runtime = "llama.cpp server (child process)".into();
            pr.procs
                .extend(["llama-server".to_owned(), "llama".to_owned()]);
            c.part(
                (rid, rname),
                "llama-server",
                K::Runtime,
                mb(20),
                mb(60),
                "llama.cpp's server binary before a model is loaded.",
                Vec::new(),
                false,
                false,
            );
        }
        for file in &runtime_files {
            for (name, line) in gguf_names(root, file) {
                let pr = vec![at(file, line)];
                match params_of(&name) {
                    Some((pb, src)) => {
                        let (bpp, pl) = precision(&name, (0.58, "4-bit quantized"));
                        let w = (pb * 1e9 * bpp) as u64;
                        c.part(
                            (rid, rname),
                            format!("Model weights ({name}), while loaded"),
                            K::Model,
                            w,
                            w + w / 10,
                            format!("{pb} billion parameters ({src}) x {bpp} bytes ({pl}) = {}. The file is memory-mapped; it only counts while this model is running.", fmt(w)),
                            pr,
                            false,
                            false,
                        );
                    }
                    None => c.part(
                        (rid, rname),
                        format!("Model weights ({name}), while loaded"),
                        K::Model,
                        0,
                        0,
                        format!("The parameter count of {name} is not in its name; once downloaded, its file size is what it takes in RAM."),
                        pr,
                        false,
                        false,
                    ),
                }
            }
        }
    }

    // RAM the memory map proved but no rule above sized (shared state, in-memory DBs).
    for m in &g.memory_map {
        let lw = m.what.to_ascii_lowercase();
        if !matches!(m.place, MemoryPlace::Ram | MemoryPlace::Vram)
            || lw.contains("model weights")
            || lw.contains("kv cache")
            || !c.procs.contains_key(&m.holder)
        {
            continue;
        }
        let name = c.procs[&m.holder].name.clone();
        let basis = match &m.bound {
            Some(b) => format!("{} Bounded by {b}.", m.explain),
            None => format!(
                "{} Its size depends on what the program puts in it.",
                m.explain
            ),
        };
        c.part(
            (&m.holder, &name),
            m.what.clone(),
            K::Cache,
            0,
            0,
            basis,
            m.proof.clone(),
            false,
            m.place == MemoryPlace::Vram,
        );
    }

    // Disk placements the memory map already proved (vector index folders, volumes ...).
    for m in &g.memory_map {
        if m.place != MemoryPlace::Disk || m.what.starts_with("Model files") {
            continue;
        }
        let low = m.what.to_ascii_lowercase();
        if low.contains("sqlite") || low.contains("app data") || low.contains("cache folder") {
            continue;
        }
        let holder = m.holder.clone();
        c.store(
            &holder,
            m.what.clone(),
            if low.contains("model") {
                S::Models
            } else {
                S::Database
            },
            vec![p(
                "any",
                m.proof
                    .iter()
                    .find_map(|x| x.strip_prefix("volume "))
                    .and_then(|v| v.split_once(':'))
                    .map(|(vol, at)| {
                        if vol.starts_with('.') || vol.starts_with('/') {
                            format!("<project>/{}", vol.trim_start_matches("./"))
                        } else {
                            format!("Docker volume \"{vol}\", at {at} in {}", m.holder_name)
                        }
                    })
                    .unwrap_or_else(|| format!("inside {}", m.holder_name)),
            )],
            true,
            m.lifetime,
            m.bound.clone(),
            if m.bound.is_none() {
                "Grows with what is stored; nothing caps it. Kept until the volume or folder is deleted (`docker compose down -v` removes volumes)."
            } else {
                "Kept until the volume or folder is deleted; the bound above caps it."
            },
            None,
            m.bound.is_none(),
            m.proof.clone(),
            m.explain.clone(),
        );
    }

    // The desktop web view keeps its own profile: cache, local storage, GPU cache.
    if tauri {
        let id = c.app_name();
        c.store(
            "proc:window",
            "Web view profile (HTTP cache, GPU cache, storage)",
            S::Cache,
            vec![
                p("windows", format!("%LOCALAPPDATA%\\{id}\\EBWebView")),
                p("macos", format!("~/Library/WebKit/{id}")),
                p("linux", format!("~/.local/share/{id}")),
            ],
            true,
            L::Persistent,
            Some("usually 20 to 150 MB".into()),
            "Kept between runs and usually left behind on uninstall; deleting it only resets the window's saved state.",
            None,
            false,
            Vec::new(),
            "The system web view writes its cache, cookies, localStorage and IndexedDB for this app here.",
        );
    } else if electron {
        let id = c.app_name();
        c.store(
            "proc:window",
            "Chromium profile (Cache, Code Cache, GPUCache, storage)",
            S::Cache,
            vec![
                p("windows", format!("%APPDATA%\\{id}")),
                p("macos", format!("~/Library/Application Support/{id}")),
                p("linux", format!("~/.config/{id}")),
            ],
            true,
            L::Persistent,
            Some("usually 50 to 300 MB".into()),
            "Kept between runs; the HTTP cache is trimmed by Chromium, the rest stays until uninstall.",
            None,
            false,
            Vec::new(),
            "Electron's Chromium keeps its caches and site storage in the app's userData folder.",
        );
    }

    // Folders made while developing.
    let has = |n: &str| {
        scanned
            .iter()
            .any(|f| f.path == n || f.path.ends_with(&format!("/{n}")))
    };
    let dev: [(&str, &str, &str, &str); 5] = [
        (
            "package.json",
            "node_modules",
            "JavaScript dependencies (node_modules)",
            "Recreated by the package manager; often 200 MB to 1 GB. pnpm shares one store per computer.",
        ),
        (
            "Cargo.toml",
            "target",
            "Rust build output (target)",
            "Recreated by cargo build; debug builds commonly reach several GB.",
        ),
        (
            "pyproject.toml",
            ".venv",
            "Python virtual environment (.venv)",
            "Recreated from the lock file; machine-learning stacks reach several GB.",
        ),
        (
            "requirements.txt",
            ".venv",
            "Python virtual environment (.venv)",
            "Recreated from requirements.txt; machine-learning stacks reach several GB.",
        ),
        (
            "go.mod",
            "",
            "Go module and build cache",
            "Shared by all Go projects; `go clean -cache -modcache` empties it.",
        ),
    ];
    for (marker, dir, what, cleanup) in dev {
        if !has(marker) {
            continue;
        }
        let paths = if dir.is_empty() {
            vec![
                p("windows", "%LOCALAPPDATA%\\go-build"),
                p("macos", "~/Library/Caches/go-build"),
                p("linux", "~/.cache/go-build"),
            ]
        } else {
            vec![p("any", format!("<project>/{dir}"))]
        };
        c.store(
            "dev",
            what,
            S::Dev,
            paths,
            !dir.is_empty(),
            L::Persistent,
            None,
            cleanup,
            None,
            false,
            vec![marker.to_owned()],
            "Made on your disk while you install and build; not part of the running program.",
        );
    }

    // Finish: drop zero-sized duplicate rows of libraries, total up.
    let mut processes = Vec::new();
    let (mut rl, mut rh, mut vl, mut vh) = (0u64, 0u64, 0u64, 0u64);
    for (id, mut pr) in c.procs {
        pr.parts
            .retain(|x| !(x.kind == K::Library && x.high == 0 && x.basis.is_empty()));
        if pr.parts.is_empty() {
            continue;
        }
        pr.parts
            .sort_by(|a, b| b.high.cmp(&a.high).then(a.what.cmp(&b.what)));
        let lo: u64 = pr.parts.iter().filter(|x| !x.gpu).map(|x| x.low).sum();
        let hi: u64 = pr.parts.iter().filter(|x| !x.gpu).map(|x| x.high).sum();
        rl += lo.min(hi);
        rh += hi;
        vl += pr
            .parts
            .iter()
            .filter(|x| x.gpu)
            .map(|x| x.low)
            .sum::<u64>();
        vh += pr
            .parts
            .iter()
            .filter(|x| x.gpu)
            .map(|x| x.high)
            .sum::<u64>();
        let mut names = pr.procs;
        names.sort();
        names.dedup();
        names.retain(|n| !n.is_empty());
        processes.push(FootProcess {
            id,
            name: pr.name,
            runtime: pr.runtime,
            parts: pr.parts,
            low: lo.min(hi),
            high: hi,
            limit: pr.limit,
            match_names: names,
        });
    }
    processes.sort_by(|a, b| b.high.cmp(&a.high).then(a.id.cmp(&b.id)));
    let mut stores = c.stores;
    for s in &mut stores {
        s.proof.sort();
        s.proof.dedup();
    }
    stores.sort_by(|a, b| (a.kind, &a.what).cmp(&(b.kind, &b.what)));
    for (i, s) in stores.iter_mut().enumerate() {
        s.id = format!("store:{i}");
    }
    if processes.is_empty() && stores.is_empty() {
        return None;
    }
    let _ = file_id;
    Some(Footprint {
        processes,
        stores,
        ram_low: rl,
        ram_high: rh,
        vram_low: vl,
        vram_high: vh,
    })
}

/// `256mb`, `1gb`, `512m` -> bytes.
fn parse_size(v: &str) -> Option<u64> {
    let l = v.to_ascii_lowercase();
    let digits: String = l.chars().take_while(|c| c.is_ascii_digit()).collect();
    let n: u64 = digits.parse().ok()?;
    let unit = l[digits.len()..].trim_end_matches('b');
    Some(match unit {
        "k" => n << 10,
        "m" => n << 20,
        "g" => n << 30,
        "" => n,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_sizes_from_names() {
        assert_eq!(params_of("qwen3:4b").map(|x| x.0), Some(4.0));
        assert_eq!(params_of("Llama-3.1-8B-Instruct").map(|x| x.0), Some(8.0));
        assert_eq!(
            params_of("Qwen2.5-0.5B-Instruct-Q4_K_M.gguf").map(|x| x.0),
            Some(0.5)
        );
        assert_eq!(params_of("SmolLM2-135M").map(|x| x.0), Some(0.135));
        assert_eq!(params_of("all-MiniLM-L6-v2").map(|x| x.0), Some(0.0227));
        assert_eq!(params_of("llama3").map(|x| x.0), Some(8.0));
        assert!(params_of("text-embedding-3-small").is_none());
        assert!(params_of("v2").is_none());
    }

    #[test]
    fn precision_from_names() {
        assert_eq!(precision("x-Q4_K_M.gguf", (4.0, "")).0, 0.58);
        assert_eq!(precision("torch_dtype=torch.float16", (4.0, "")).0, 2.0);
        assert_eq!(precision("plain", (4.0, "d")).1, "d");
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_size("256mb"), Some(256 << 20));
        assert_eq!(num("10 * 1024 * 1024"), Some(10 << 20));
    }
}

/// Expand the tokens of a [`StorePath`] for this computer: `~`, `%APPDATA%`,
/// `%LOCALAPPDATA%`, `%USERPROFILE%`, `%TEMP%`, `$TMPDIR`, `<project>`. `None` when the
/// path is not a concrete folder (`set at runtime`, `inside db`).
pub fn resolve_path(template: &str, project: &Path) -> Option<std::path::PathBuf> {
    let t = template.trim();
    if t.is_empty() || t.starts_with("inside ") || t.contains("runtime") || t.contains("<working") {
        return None;
    }
    let env = |k: &str| std::env::var_os(k).map(std::path::PathBuf::from);
    let home = dirs::home_dir();
    let (base, rest): (Option<std::path::PathBuf>, &str) =
        if let Some(r) = t.strip_prefix("<project>") {
            (Some(project.to_path_buf()), r)
        } else if let Some(r) = t.strip_prefix("~") {
            (home, r)
        } else if let Some(r) = t.strip_prefix("%USERPROFILE%") {
            (env("USERPROFILE").or(home), r)
        } else if let Some(r) = t.strip_prefix("%APPDATA%") {
            (env("APPDATA").or_else(dirs::config_dir), r)
        } else if let Some(r) = t.strip_prefix("%LOCALAPPDATA%") {
            (env("LOCALAPPDATA").or_else(dirs::data_local_dir), r)
        } else if let Some(r) = t
            .strip_prefix("%TEMP%")
            .or_else(|| t.strip_prefix("$TMPDIR"))
        {
            (Some(std::env::temp_dir()), r)
        } else if t.starts_with('/') {
            (Some(std::path::PathBuf::from("/")), t)
        } else {
            return None;
        };
    let mut p = base?;
    for seg in rest.split(['/', '\\']).filter(|s| !s.is_empty()) {
        if seg == ".." {
            return None;
        }
        p.push(seg);
    }
    Some(p)
}

/// Bytes under a folder (or one file), walking at most `budget` entries. The flag is
/// true when the walk stopped early, so the size is a lower bound.
pub fn measure(path: &Path, budget: usize) -> Option<(u64, bool)> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if meta.is_file() {
        return Some((meta.len(), false));
    }
    let mut total = 0u64;
    let mut seen = 0usize;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            seen += 1;
            if seen > budget {
                return Some((total, true));
            }
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() && !e.file_type().is_ok_and(|t| t.is_symlink()) {
                stack.push(e.path());
            } else if m.is_file() {
                total += m.len();
            }
        }
    }
    Some((total, false))
}

#[cfg(test)]
mod measure_tests {
    use super::*;

    #[test]
    fn resolves_and_measures() {
        let dir = std::env::temp_dir().join(format!("fk-measure-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a")).unwrap();
        std::fs::write(dir.join("a/x.bin"), vec![0u8; 1000]).unwrap();
        std::fs::write(dir.join("y.bin"), vec![0u8; 24]).unwrap();
        let p = resolve_path("<project>/a", &dir).unwrap();
        assert_eq!(measure(&p, 100), Some((1000, false)));
        assert_eq!(measure(&dir, 100), Some((1024, false)));
        assert!(resolve_path("set at runtime", &dir).is_none());
        assert!(resolve_path("<project>/../etc", &dir).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
