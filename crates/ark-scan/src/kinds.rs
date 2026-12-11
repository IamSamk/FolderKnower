//! What every kind of file is, and how far FolderKnower goes with it.
//!
//! One table drives the storage view, the `fknow storage` command and the list in
//! `docs/file-types.md` (a test keeps the doc in step with this table).

use serde::{Deserialize, Serialize};

use crate::{Language, OtherKind};

/// The group a file belongs to in a file explorer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    Code,
    Config,
    Doc,
    Image,
    Video,
    Audio,
    Document,
    Archive,
    Binary,
    Font,
    Model,
    Dataset,
    Database,
    Design,
    Disk,
    Text,
    Other,
}

impl FileKind {
    pub const ALL: [Self; 17] = [
        Self::Code,
        Self::Config,
        Self::Doc,
        Self::Image,
        Self::Video,
        Self::Audio,
        Self::Document,
        Self::Archive,
        Self::Binary,
        Self::Font,
        Self::Model,
        Self::Dataset,
        Self::Database,
        Self::Design,
        Self::Disk,
        Self::Text,
        Self::Other,
    ];

    /// Plain name for people.
    pub fn title(self) -> &'static str {
        match self {
            Self::Code => "Source code",
            Self::Config => "Config and manifests",
            Self::Doc => "Docs",
            Self::Image => "Images",
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::Document => "PDFs and office files",
            Self::Archive => "Archives",
            Self::Binary => "Programs and libraries",
            Self::Font => "Fonts",
            Self::Model => "AI models",
            Self::Dataset => "Datasets",
            Self::Database => "Databases",
            Self::Design => "3D, CAD and design",
            Self::Disk => "Disk images",
            Self::Text => "Plain text and logs",
            Self::Other => "Other",
        }
    }

    /// Assets and storage: everything that is not code, config or docs.
    pub fn is_storage(self) -> bool {
        !matches!(self, Self::Code | Self::Config | Self::Doc)
    }
}

/// How far FolderKnower goes with a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Support {
    /// Parsed with Tree-sitter: code map, call graph, health checks.
    CodeMap,
    /// Read as text for config, manifests, docs, infra and schemas.
    Read,
    /// Source code in a language we recognise and count but do not parse yet.
    Recognised,
    /// Found, sorted and measured by size. The content is never opened.
    Detected,
}

impl Support {
    pub fn title(self) -> &'static str {
        match self {
            Self::CodeMap => "Code map",
            Self::Read => "Read as text",
            Self::Recognised => "Counted, not parsed yet",
            Self::Detected => "Detected by size",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Classified {
    pub kind: FileKind,
    pub support: Support,
    /// What the file is, in two or three words ("MP4 video").
    pub label: String,
}

use FileKind as K;

/// Extension (lower case, no dot), kind, label. Source languages the parser reads are not
/// listed here: they come from [`Language`]. Config, manifests, docs, infra and schemas
/// come from [`OtherKind`].
pub const TABLE: &[(&str, FileKind, &str)] = &[
    // Source we count but do not parse.
    ("kt", K::Code, "Kotlin"),
    ("kts", K::Code, "Kotlin script"),
    ("swift", K::Code, "Swift"),
    ("rb", K::Code, "Ruby"),
    ("php", K::Code, "PHP"),
    ("c", K::Code, "C"),
    ("h", K::Code, "C header"),
    ("cc", K::Code, "C++"),
    ("cpp", K::Code, "C++"),
    ("cxx", K::Code, "C++"),
    ("hpp", K::Code, "C++ header"),
    ("m", K::Code, "Objective-C"),
    ("mm", K::Code, "Objective-C++"),
    ("dart", K::Code, "Dart"),
    ("ex", K::Code, "Elixir"),
    ("exs", K::Code, "Elixir script"),
    ("erl", K::Code, "Erlang"),
    ("lua", K::Code, "Lua"),
    ("zig", K::Code, "Zig"),
    ("vue", K::Code, "Vue component"),
    ("svelte", K::Code, "Svelte component"),
    ("astro", K::Code, "Astro component"),
    ("sh", K::Code, "Shell script"),
    ("bash", K::Code, "Shell script"),
    ("zsh", K::Code, "Shell script"),
    ("ps1", K::Code, "PowerShell"),
    ("bat", K::Code, "Batch file"),
    ("cmd", K::Code, "Batch file"),
    ("r", K::Code, "R"),
    ("jl", K::Code, "Julia"),
    ("pl", K::Code, "Perl"),
    ("hs", K::Code, "Haskell"),
    ("clj", K::Code, "Clojure"),
    ("ml", K::Code, "OCaml"),
    ("fs", K::Code, "F#"),
    ("vb", K::Code, "Visual Basic"),
    ("groovy", K::Code, "Groovy"),
    ("sol", K::Code, "Solidity"),
    ("nim", K::Code, "Nim"),
    ("v", K::Code, "V or Verilog"),
    ("asm", K::Code, "Assembly"),
    ("s", K::Code, "Assembly"),
    ("css", K::Code, "CSS"),
    ("scss", K::Code, "Sass"),
    ("less", K::Code, "Less"),
    ("html", K::Code, "HTML"),
    ("htm", K::Code, "HTML"),
    ("xml", K::Code, "XML"),
    ("xaml", K::Code, "XAML"),
    ("ipynb", K::Code, "Jupyter notebook"),
    // Images.
    ("png", K::Image, "PNG image"),
    ("jpg", K::Image, "JPEG image"),
    ("jpeg", K::Image, "JPEG image"),
    ("gif", K::Image, "GIF image"),
    ("webp", K::Image, "WebP image"),
    ("avif", K::Image, "AVIF image"),
    ("heic", K::Image, "HEIC photo"),
    ("heif", K::Image, "HEIF photo"),
    ("bmp", K::Image, "Bitmap image"),
    ("tif", K::Image, "TIFF image"),
    ("tiff", K::Image, "TIFF image"),
    ("ico", K::Image, "Icon"),
    ("icns", K::Image, "Mac icon"),
    ("svg", K::Image, "SVG vector image"),
    ("raw", K::Image, "Camera raw photo"),
    ("cr2", K::Image, "Canon raw photo"),
    ("nef", K::Image, "Nikon raw photo"),
    ("arw", K::Image, "Sony raw photo"),
    ("dng", K::Image, "Raw photo (DNG)"),
    ("psd", K::Image, "Photoshop file"),
    ("ai", K::Image, "Illustrator file"),
    ("eps", K::Image, "EPS graphic"),
    ("xcf", K::Image, "GIMP image"),
    ("exr", K::Image, "OpenEXR image"),
    ("hdr", K::Image, "HDR image"),
    // Video.
    ("mp4", K::Video, "MP4 video"),
    ("m4v", K::Video, "MP4 video"),
    ("mov", K::Video, "QuickTime video"),
    ("mkv", K::Video, "Matroska video"),
    ("avi", K::Video, "AVI video"),
    ("wmv", K::Video, "Windows video"),
    ("webm", K::Video, "WebM video"),
    ("flv", K::Video, "Flash video"),
    ("mpg", K::Video, "MPEG video"),
    ("mpeg", K::Video, "MPEG video"),
    ("3gp", K::Video, "Phone video"),
    ("m2ts", K::Video, "Blu-ray video"),
    ("vob", K::Video, "DVD video"),
    ("ogv", K::Video, "Ogg video"),
    ("prproj", K::Video, "Premiere project"),
    ("aep", K::Video, "After Effects project"),
    ("drp", K::Video, "DaVinci Resolve project"),
    // Audio.
    ("mp3", K::Audio, "MP3 audio"),
    ("wav", K::Audio, "WAV audio"),
    ("flac", K::Audio, "FLAC audio"),
    ("aac", K::Audio, "AAC audio"),
    ("m4a", K::Audio, "M4A audio"),
    ("ogg", K::Audio, "Ogg audio"),
    ("oga", K::Audio, "Ogg audio"),
    ("opus", K::Audio, "Opus audio"),
    ("wma", K::Audio, "Windows audio"),
    ("aif", K::Audio, "AIFF audio"),
    ("aiff", K::Audio, "AIFF audio"),
    ("mid", K::Audio, "MIDI music"),
    ("midi", K::Audio, "MIDI music"),
    ("amr", K::Audio, "Voice recording"),
    ("als", K::Audio, "Ableton project"),
    ("flp", K::Audio, "FL Studio project"),
    // PDFs and office files.
    ("pdf", K::Document, "PDF"),
    ("doc", K::Document, "Word document"),
    ("docx", K::Document, "Word document"),
    ("odt", K::Document, "OpenDocument text"),
    ("rtf", K::Document, "Rich text"),
    ("xls", K::Document, "Excel sheet"),
    ("xlsx", K::Document, "Excel sheet"),
    ("xlsm", K::Document, "Excel sheet with macros"),
    ("ods", K::Document, "OpenDocument sheet"),
    ("ppt", K::Document, "PowerPoint"),
    ("pptx", K::Document, "PowerPoint"),
    ("odp", K::Document, "OpenDocument slides"),
    ("key", K::Document, "Keynote"),
    ("pages", K::Document, "Pages document"),
    ("numbers", K::Document, "Numbers sheet"),
    ("epub", K::Document, "E-book"),
    ("mobi", K::Document, "E-book"),
    ("djvu", K::Document, "Scanned book"),
    ("tex", K::Document, "LaTeX source"),
    ("pub", K::Document, "Publisher file"),
    ("vsdx", K::Document, "Visio diagram"),
    // Archives.
    ("zip", K::Archive, "ZIP archive"),
    ("tar", K::Archive, "Tar archive"),
    ("gz", K::Archive, "Gzip archive"),
    ("tgz", K::Archive, "Gzip tar archive"),
    ("bz2", K::Archive, "Bzip2 archive"),
    ("xz", K::Archive, "XZ archive"),
    ("zst", K::Archive, "Zstandard archive"),
    ("7z", K::Archive, "7-Zip archive"),
    ("rar", K::Archive, "RAR archive"),
    ("lz4", K::Archive, "LZ4 archive"),
    ("cab", K::Archive, "Cabinet archive"),
    ("jar", K::Archive, "Java archive"),
    ("war", K::Archive, "Java web archive"),
    ("ear", K::Archive, "Java enterprise archive"),
    ("apk", K::Archive, "Android app"),
    ("aab", K::Archive, "Android app bundle"),
    ("ipa", K::Archive, "iOS app"),
    ("whl", K::Archive, "Python wheel"),
    ("egg", K::Archive, "Python egg"),
    ("crate", K::Archive, "Rust crate"),
    ("nupkg", K::Archive, "NuGet package"),
    ("deb", K::Archive, "Debian package"),
    ("rpm", K::Archive, "RPM package"),
    ("msi", K::Archive, "Windows installer"),
    ("pkg", K::Archive, "Mac installer"),
    ("vsix", K::Archive, "VS Code extension"),
    ("crx", K::Archive, "Chrome extension"),
    // Programs and libraries.
    ("exe", K::Binary, "Windows program"),
    ("dll", K::Binary, "Windows library"),
    ("sys", K::Binary, "Windows driver"),
    ("so", K::Binary, "Linux library"),
    ("a", K::Binary, "Static library"),
    ("lib", K::Binary, "Static library"),
    ("o", K::Binary, "Compiled object"),
    ("obj", K::Binary, "Compiled object"),
    ("dylib", K::Binary, "Mac library"),
    ("bin", K::Binary, "Binary file"),
    ("elf", K::Binary, "Linux program"),
    ("class", K::Binary, "Java bytecode"),
    ("pyc", K::Binary, "Python bytecode"),
    ("pyd", K::Binary, "Python extension"),
    ("wasm", K::Binary, "WebAssembly"),
    ("node", K::Binary, "Node native addon"),
    ("rlib", K::Binary, "Rust library"),
    ("pdb", K::Binary, "Debug symbols"),
    ("dmp", K::Binary, "Crash dump"),
    ("hex", K::Binary, "Firmware image"),
    // Fonts.
    ("ttf", K::Font, "TrueType font"),
    ("otf", K::Font, "OpenType font"),
    ("woff", K::Font, "Web font"),
    ("woff2", K::Font, "Web font"),
    ("eot", K::Font, "Web font"),
    ("ttc", K::Font, "Font collection"),
    // AI models and their weights.
    ("gguf", K::Model, "GGUF model"),
    ("ggml", K::Model, "GGML model"),
    ("safetensors", K::Model, "Safetensors weights"),
    ("pt", K::Model, "PyTorch weights"),
    ("pth", K::Model, "PyTorch weights"),
    ("ckpt", K::Model, "Checkpoint"),
    ("onnx", K::Model, "ONNX model"),
    ("tflite", K::Model, "TensorFlow Lite model"),
    ("h5", K::Model, "Keras or HDF5 file"),
    ("hdf5", K::Model, "HDF5 file"),
    ("pb", K::Model, "TensorFlow graph"),
    ("mlmodel", K::Model, "Core ML model"),
    ("llamafile", K::Model, "Llamafile"),
    ("npz", K::Model, "NumPy arrays"),
    ("npy", K::Model, "NumPy array"),
    ("joblib", K::Model, "Saved scikit-learn model"),
    ("pkl", K::Model, "Python pickle"),
    ("pickle", K::Model, "Python pickle"),
    // Datasets.
    ("csv", K::Dataset, "CSV table"),
    ("tsv", K::Dataset, "TSV table"),
    ("jsonl", K::Dataset, "JSON lines"),
    ("ndjson", K::Dataset, "JSON lines"),
    ("parquet", K::Dataset, "Parquet table"),
    ("feather", K::Dataset, "Feather table"),
    ("arrow", K::Dataset, "Arrow table"),
    ("avro", K::Dataset, "Avro data"),
    ("orc", K::Dataset, "ORC table"),
    ("dta", K::Dataset, "Stata data"),
    ("sav", K::Dataset, "SPSS data"),
    ("rds", K::Dataset, "R data"),
    ("rdata", K::Dataset, "R data"),
    ("mat", K::Dataset, "MATLAB data"),
    ("nc", K::Dataset, "NetCDF data"),
    ("tfrecord", K::Dataset, "TensorFlow records"),
    ("geojson", K::Dataset, "GeoJSON map data"),
    ("shp", K::Dataset, "Shapefile"),
    ("gpx", K::Dataset, "GPS track"),
    ("kml", K::Dataset, "Map markup"),
    // Databases.
    ("db", K::Database, "Database"),
    ("sqlite", K::Database, "SQLite database"),
    ("sqlite3", K::Database, "SQLite database"),
    ("mdb", K::Database, "Access database"),
    ("accdb", K::Database, "Access database"),
    ("mdf", K::Database, "SQL Server database"),
    ("ldf", K::Database, "SQL Server log"),
    ("bak", K::Database, "Backup"),
    ("dump", K::Database, "Database dump"),
    ("rdb", K::Database, "Redis snapshot"),
    ("duckdb", K::Database, "DuckDB database"),
    ("lmdb", K::Database, "LMDB database"),
    // 3D, CAD and design.
    ("fbx", K::Design, "FBX 3D model"),
    ("gltf", K::Design, "glTF 3D model"),
    ("glb", K::Design, "glTF 3D model"),
    ("stl", K::Design, "STL 3D model"),
    ("blend", K::Design, "Blender scene"),
    ("3ds", K::Design, "3D Studio model"),
    ("max", K::Design, "3ds Max scene"),
    ("ma", K::Design, "Maya scene"),
    ("mb", K::Design, "Maya scene"),
    ("usd", K::Design, "USD scene"),
    ("usdz", K::Design, "USD scene"),
    ("dae", K::Design, "Collada model"),
    ("uasset", K::Design, "Unreal asset"),
    ("umap", K::Design, "Unreal level"),
    ("unity", K::Design, "Unity scene"),
    ("prefab", K::Design, "Unity prefab"),
    ("dwg", K::Design, "AutoCAD drawing"),
    ("dxf", K::Design, "CAD drawing"),
    ("step", K::Design, "CAD model"),
    ("stp", K::Design, "CAD model"),
    ("iges", K::Design, "CAD model"),
    ("sldprt", K::Design, "SolidWorks part"),
    ("f3d", K::Design, "Fusion 360 design"),
    ("fig", K::Design, "Figma file"),
    ("sketch", K::Design, "Sketch file"),
    ("xd", K::Design, "Adobe XD file"),
    ("indd", K::Design, "InDesign file"),
    ("kra", K::Design, "Krita image"),
    // Disk images.
    ("iso", K::Disk, "Disc image"),
    ("img", K::Disk, "Disk image"),
    ("vmdk", K::Disk, "VMware disk"),
    ("vdi", K::Disk, "VirtualBox disk"),
    ("vhd", K::Disk, "Virtual hard disk"),
    ("vhdx", K::Disk, "Virtual hard disk"),
    ("qcow2", K::Disk, "QEMU disk"),
    ("dmg", K::Disk, "Mac disk image"),
    ("wim", K::Disk, "Windows image"),
    ("ova", K::Disk, "Virtual machine"),
    ("ovf", K::Disk, "Virtual machine"),
    // Plain text.
    ("txt", K::Text, "Text"),
    ("log", K::Text, "Log"),
    ("out", K::Text, "Program output"),
    ("lst", K::Text, "List"),
    ("diff", K::Text, "Diff"),
    ("patch", K::Text, "Patch"),
    ("pem", K::Text, "Certificate or key"),
    ("crt", K::Text, "Certificate"),
    ("lock", K::Text, "Lock file"),
];

/// Names without an extension that are source or config, so never "unknown".
const KNOWN_NAMES: &[(&str, FileKind, &str)] = &[
    ("makefile", K::Code, "Makefile"),
    ("cmakelists.txt", K::Code, "CMake"),
    ("rakefile", K::Code, "Rake"),
    ("jenkinsfile", K::Code, "Jenkins pipeline"),
    ("vagrantfile", K::Code, "Vagrant"),
    ("license", K::Doc, "License"),
    ("licence", K::Doc, "License"),
    ("readme", K::Doc, "Readme"),
    ("changelog", K::Doc, "Changelog"),
    ("authors", K::Doc, "Authors"),
    (".gitignore", K::Config, "Git ignore rules"),
    (".gitattributes", K::Config, "Git attributes"),
    (".editorconfig", K::Config, "Editor settings"),
    (".npmrc", K::Config, "npm settings"),
    (".dockerignore", K::Config, "Docker ignore rules"),
    (".prettierrc", K::Config, "Prettier settings"),
    (".eslintrc", K::Config, "ESLint settings"),
];

fn lang_title(l: Language) -> &'static str {
    match l {
        Language::TypeScript => "TypeScript",
        Language::Tsx => "TSX",
        Language::JavaScript => "JavaScript",
        Language::Python => "Python",
        Language::Rust => "Rust",
        Language::Go => "Go",
        Language::Java => "Java",
        Language::CSharp => "C#",
        Language::Scala => "Scala",
    }
}

fn ext_of(name: &str) -> Option<&str> {
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty() && !ext.is_empty()).then_some(ext)
}

fn other_label(o: OtherKind) -> &'static str {
    match o {
        OtherKind::Config => "Config file",
        OtherKind::Doc => "Documentation",
        OtherKind::Migration => "Database migration",
        OtherKind::Infra => "Infrastructure file",
        OtherKind::Manifest => "Package manifest",
        OtherKind::Schema => "Schema",
    }
}

/// Sort one path into a kind, from its name alone. Returns `None` for names we have
/// no rule for; the survey then looks inside the file to tell text from binary.
pub fn classify(path: &str) -> Option<Classified> {
    let lower = path.to_ascii_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    if let Some(lang) = Language::from_path(path) {
        return Some(Classified {
            kind: K::Code,
            support: Support::CodeMap,
            label: format!("{} source", lang_title(lang)),
        });
    }
    if let Some(o) = OtherKind::from_path(path) {
        let kind = if o == OtherKind::Doc {
            K::Doc
        } else {
            K::Config
        };
        let ext = ext_of(name).unwrap_or("");
        let label = TABLE
            .iter()
            .find(|(e, _, _)| *e == ext)
            .map_or(other_label(o), |t| t.2);
        let label = if matches!(o, OtherKind::Doc) {
            other_label(o)
        } else {
            label
        };
        return Some(Classified {
            kind,
            support: Support::Read,
            label: label.to_owned(),
        });
    }
    if let Some((_, kind, label)) = KNOWN_NAMES.iter().find(|(n, _, _)| *n == name) {
        let support = if *kind == K::Code {
            Support::Recognised
        } else {
            Support::Read
        };
        return Some(Classified {
            kind: *kind,
            support,
            label: (*label).to_owned(),
        });
    }
    let ext = ext_of(name)?;
    let (_, kind, label) = TABLE.iter().find(|(e, _, _)| *e == ext)?;
    let support = if *kind == K::Code {
        Support::Recognised
    } else {
        Support::Detected
    };
    Some(Classified {
        kind: *kind,
        support,
        label: (*label).to_owned(),
    })
}

/// Fallback for names with no rule: look at the first bytes.
pub fn sniff(head: &[u8]) -> Classified {
    let binary = head.contains(&0)
        || head.starts_with(b"MZ")
        || head.starts_with(b"\x7fELF")
        || head.starts_with(b"PK\x03\x04");
    if head.is_empty() {
        return Classified {
            kind: K::Other,
            support: Support::Detected,
            label: "Empty file".to_owned(),
        };
    }
    let (kind, label) = if head.starts_with(b"\x7fELF") || head.starts_with(b"MZ") {
        (K::Binary, "Program")
    } else if head.starts_with(b"PK\x03\x04") {
        (K::Archive, "ZIP-based file")
    } else if head.starts_with(b"%PDF") {
        (K::Document, "PDF")
    } else if head.starts_with(b"\x89PNG") || head.starts_with(b"\xff\xd8\xff") {
        (K::Image, "Image")
    } else if head.starts_with(b"SQLite format 3") {
        (K::Database, "SQLite database")
    } else if head.starts_with(b"GGUF") {
        (K::Model, "GGUF model")
    } else if binary {
        (K::Other, "Binary file")
    } else {
        (K::Text, "Text file")
    };
    Classified {
        kind,
        support: Support::Detected,
        label: label.to_owned(),
    }
}

/// Markdown table of every known type, grouped by kind. Used by `docs/file-types.md`.
pub fn render_markdown() -> String {
    let mut out = String::new();
    for kind in FileKind::ALL {
        let rows: Vec<_> = TABLE.iter().filter(|t| t.1 == kind).collect();
        if rows.is_empty() {
            continue;
        }
        let support = if kind == K::Code {
            Support::Recognised
        } else {
            Support::Detected
        };
        out.push_str(&format!(
            "### {} ({})\n\n| Extension | What it is |\n| --- | --- |\n",
            kind.title(),
            support.title().to_lowercase()
        ));
        for (ext, _, label) in rows {
            out.push_str(&format!("| `.{ext}` | {label} |\n"));
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_lower_case_and_unique() {
        let mut seen = std::collections::BTreeSet::new();
        for (ext, _, _) in TABLE {
            assert_eq!(*ext, ext.to_ascii_lowercase());
            assert!(seen.insert(*ext), "duplicate extension {ext}");
        }
    }

    #[test]
    fn sorts_by_name() {
        let c = |p: &str| classify(p).map(|c| (c.kind, c.support));
        assert_eq!(c("a/b.rs"), Some((K::Code, Support::CodeMap)));
        assert_eq!(c("a/b.MP4"), Some((K::Video, Support::Detected)));
        assert_eq!(c("a/b.kt"), Some((K::Code, Support::Recognised)));
        assert_eq!(c("package.json"), Some((K::Config, Support::Read)));
        assert_eq!(c("README.md"), Some((K::Doc, Support::Read)));
        assert_eq!(c("model.gguf"), Some((K::Model, Support::Detected)));
        assert_eq!(c("Makefile"), Some((K::Code, Support::Recognised)));
        assert_eq!(c("mystery"), None);
        assert_eq!(c(".hidden"), None);
    }

    #[test]
    fn sniffs_content() {
        assert_eq!(sniff(b"hello\n").kind, K::Text);
        assert_eq!(sniff(b"\x7fELF\x02").kind, K::Binary);
        assert_eq!(sniff(b"ab\0cd").kind, K::Other);
        assert_eq!(sniff(b"").kind, K::Other);
    }

    #[test]
    fn docs_in_step() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/file-types.md");
        let doc = std::fs::read_to_string(&path).unwrap();
        let (a, b) = ("<!-- table:start -->\n", "<!-- table:end -->");
        let (i, j) = (doc.find(a).unwrap() + a.len(), doc.find(b).unwrap());
        let want = render_markdown();
        if std::env::var_os("UPDATE_DOCS").is_some() {
            std::fs::write(&path, format!("{}{want}{}", &doc[..i], &doc[j..])).unwrap();
        } else {
            assert_eq!(
                &doc[i..j],
                want,
                "run UPDATE_DOCS=1 cargo test -p ark-scan docs_in_step"
            );
        }
    }
}
