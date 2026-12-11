# File types: what FolderKnower reads, and what it only detects

FolderKnower sorts every file it finds into one of four levels. The level tells you how far
the app goes with that file.

| Level | What happens | Example |
| --- | --- | --- |
| Code map | Parsed with Tree-sitter. Shows in the code map, call graph, data models and health checks. | `.rs`, `.py`, `.ts`, `.go` |
| Read as text | Opened and read for config, manifests, docs, infrastructure and schemas. Feeds the tiers, the ER diagram and the run steps. | `package.json`, `Dockerfile`, `schema.prisma`, `README.md` |
| Counted, not parsed yet | Source code in a language we recognise. It counts toward size and language totals. There is no code map for it yet. | `.kt`, `.swift`, `.cpp`, `.sh` |
| Detected by size | Found, sorted into a group and measured. The content is never opened. There is no code map. | `.mp4`, `.pdf`, `.zip`, `.gguf` |

Files in the last level are still part of the Storage view. It works like a file explorer
(WinDirStat, `tree`): a size map, a breakdown by type, and the largest files.

## Code map (parsed)

| Language | Extensions |
| --- | --- |
| TypeScript | `.ts` `.mts` `.cts` `.tsx` (`.d.ts` files are skipped) |
| JavaScript | `.js` `.mjs` `.cjs` `.jsx` |
| Python | `.py` `.pyi` |
| Rust | `.rs` |
| Go | `.go` |
| Java | `.java` |
| C# | `.cs` |
| Scala | `.scala` `.sc` |

## Read as text

| What | Names it matches |
| --- | --- |
| Package manifests | `package.json`, `Cargo.toml`, `go.mod`, `pyproject.toml`, `requirements.txt`, `Pipfile`, `setup.py`, `setup.cfg`, `composer.json`, `Gemfile`, `pom.xml`, `build.gradle(.kts)`, `build.sbt`, `*.csproj` |
| Schemas | `*.prisma`, `*.sql`, `*.graphql`, `*.proto` |
| Migrations | the schema types above, when the path has `migration` in it |
| Infrastructure | `Dockerfile*`, `docker-compose*`, `compose.*`, `*.tf`, `.github/workflows/*`, `k8s/`, Kubernetes and Kustomize YAML, `vercel.json`, `netlify.toml`, `nginx.conf`, `Procfile` |
| Docs | `*.md`, `*.mdx`, `*.rst` |
| Config | `*.yaml`, `*.yml`, `*.toml`, `*.ini`, `.env*`, `*.json`, `*.config.js`, `*.config.ts` |

## What is never read, and why

- Folders: dependencies, build output, caches, installed environments and test inputs
  (`node_modules`, `target`, `dist`, `build`, `.venv`, `site-packages`, `vendor`, `.git`,
  `fixtures`, `third_party` and more). The full list is `DENY_DIRS` in `crates/ark-scan`.
  The Storage view names the ones it skipped but does not measure them.
- On a drive root: the operating system folders (`Windows`, `Program Files`, `usr`, `System`
  and more).
- Files over 1 MB are not read for the code map. Their size still counts in the Storage view.
- Lock files (`package-lock.json`, `Cargo.lock`, `yarn.lock` and similar), minified files
  (`*.min.*`, `*.bundle.js`, `*.map`) and machine-written code (`*.pb.go`, `*_pb2.py`,
  `*.generated.ts` and similar). They add noise, not meaning.
- Symbolic links are never followed.
- Large folders stop at 40,000 files or 1.5 million entries. The result says so. Pick the
  project folder for the full picture.
- Files `.gitignore` hides are skipped by the code map but counted by the Storage view,
  because ignored data and build output still use disk space.

## Files with a name we do not know

If a name has no rule, FolderKnower reads the first 512 bytes. It tells text from binary and
spots a few formats by their first bytes (programs, ZIP-based files, PDF, PNG, JPEG,
SQLite, GGUF). Nothing else in the file is read.

## Every known type

The tables below come from `crates/ark-scan/src/kinds.rs`. A test keeps them in step with the
code. To update them after a change, run `UPDATE_DOCS=1 cargo test -p ark-scan docs_in_step`.

<!-- table:start -->
### Source code (counted, not parsed yet)

| Extension | What it is |
| --- | --- |
| `.kt` | Kotlin |
| `.kts` | Kotlin script |
| `.swift` | Swift |
| `.rb` | Ruby |
| `.php` | PHP |
| `.c` | C |
| `.h` | C header |
| `.cc` | C++ |
| `.cpp` | C++ |
| `.cxx` | C++ |
| `.hpp` | C++ header |
| `.m` | Objective-C |
| `.mm` | Objective-C++ |
| `.dart` | Dart |
| `.ex` | Elixir |
| `.exs` | Elixir script |
| `.erl` | Erlang |
| `.lua` | Lua |
| `.zig` | Zig |
| `.vue` | Vue component |
| `.svelte` | Svelte component |
| `.astro` | Astro component |
| `.sh` | Shell script |
| `.bash` | Shell script |
| `.zsh` | Shell script |
| `.ps1` | PowerShell |
| `.bat` | Batch file |
| `.cmd` | Batch file |
| `.r` | R |
| `.jl` | Julia |
| `.pl` | Perl |
| `.hs` | Haskell |
| `.clj` | Clojure |
| `.ml` | OCaml |
| `.fs` | F# |
| `.vb` | Visual Basic |
| `.groovy` | Groovy |
| `.sol` | Solidity |
| `.nim` | Nim |
| `.v` | V or Verilog |
| `.asm` | Assembly |
| `.s` | Assembly |
| `.css` | CSS |
| `.scss` | Sass |
| `.less` | Less |
| `.html` | HTML |
| `.htm` | HTML |
| `.xml` | XML |
| `.xaml` | XAML |
| `.ipynb` | Jupyter notebook |

### Images (detected by size)

| Extension | What it is |
| --- | --- |
| `.png` | PNG image |
| `.jpg` | JPEG image |
| `.jpeg` | JPEG image |
| `.gif` | GIF image |
| `.webp` | WebP image |
| `.avif` | AVIF image |
| `.heic` | HEIC photo |
| `.heif` | HEIF photo |
| `.bmp` | Bitmap image |
| `.tif` | TIFF image |
| `.tiff` | TIFF image |
| `.ico` | Icon |
| `.icns` | Mac icon |
| `.svg` | SVG vector image |
| `.raw` | Camera raw photo |
| `.cr2` | Canon raw photo |
| `.nef` | Nikon raw photo |
| `.arw` | Sony raw photo |
| `.dng` | Raw photo (DNG) |
| `.psd` | Photoshop file |
| `.ai` | Illustrator file |
| `.eps` | EPS graphic |
| `.xcf` | GIMP image |
| `.exr` | OpenEXR image |
| `.hdr` | HDR image |

### Video (detected by size)

| Extension | What it is |
| --- | --- |
| `.mp4` | MP4 video |
| `.m4v` | MP4 video |
| `.mov` | QuickTime video |
| `.mkv` | Matroska video |
| `.avi` | AVI video |
| `.wmv` | Windows video |
| `.webm` | WebM video |
| `.flv` | Flash video |
| `.mpg` | MPEG video |
| `.mpeg` | MPEG video |
| `.3gp` | Phone video |
| `.m2ts` | Blu-ray video |
| `.vob` | DVD video |
| `.ogv` | Ogg video |
| `.prproj` | Premiere project |
| `.aep` | After Effects project |
| `.drp` | DaVinci Resolve project |

### Audio (detected by size)

| Extension | What it is |
| --- | --- |
| `.mp3` | MP3 audio |
| `.wav` | WAV audio |
| `.flac` | FLAC audio |
| `.aac` | AAC audio |
| `.m4a` | M4A audio |
| `.ogg` | Ogg audio |
| `.oga` | Ogg audio |
| `.opus` | Opus audio |
| `.wma` | Windows audio |
| `.aif` | AIFF audio |
| `.aiff` | AIFF audio |
| `.mid` | MIDI music |
| `.midi` | MIDI music |
| `.amr` | Voice recording |
| `.als` | Ableton project |
| `.flp` | FL Studio project |

### PDFs and office files (detected by size)

| Extension | What it is |
| --- | --- |
| `.pdf` | PDF |
| `.doc` | Word document |
| `.docx` | Word document |
| `.odt` | OpenDocument text |
| `.rtf` | Rich text |
| `.xls` | Excel sheet |
| `.xlsx` | Excel sheet |
| `.xlsm` | Excel sheet with macros |
| `.ods` | OpenDocument sheet |
| `.ppt` | PowerPoint |
| `.pptx` | PowerPoint |
| `.odp` | OpenDocument slides |
| `.key` | Keynote |
| `.pages` | Pages document |
| `.numbers` | Numbers sheet |
| `.epub` | E-book |
| `.mobi` | E-book |
| `.djvu` | Scanned book |
| `.tex` | LaTeX source |
| `.pub` | Publisher file |
| `.vsdx` | Visio diagram |

### Archives (detected by size)

| Extension | What it is |
| --- | --- |
| `.zip` | ZIP archive |
| `.tar` | Tar archive |
| `.gz` | Gzip archive |
| `.tgz` | Gzip tar archive |
| `.bz2` | Bzip2 archive |
| `.xz` | XZ archive |
| `.zst` | Zstandard archive |
| `.7z` | 7-Zip archive |
| `.rar` | RAR archive |
| `.lz4` | LZ4 archive |
| `.cab` | Cabinet archive |
| `.jar` | Java archive |
| `.war` | Java web archive |
| `.ear` | Java enterprise archive |
| `.apk` | Android app |
| `.aab` | Android app bundle |
| `.ipa` | iOS app |
| `.whl` | Python wheel |
| `.egg` | Python egg |
| `.crate` | Rust crate |
| `.nupkg` | NuGet package |
| `.deb` | Debian package |
| `.rpm` | RPM package |
| `.msi` | Windows installer |
| `.pkg` | Mac installer |
| `.vsix` | VS Code extension |
| `.crx` | Chrome extension |

### Programs and libraries (detected by size)

| Extension | What it is |
| --- | --- |
| `.exe` | Windows program |
| `.dll` | Windows library |
| `.sys` | Windows driver |
| `.so` | Linux library |
| `.a` | Static library |
| `.lib` | Static library |
| `.o` | Compiled object |
| `.obj` | Compiled object |
| `.dylib` | Mac library |
| `.bin` | Binary file |
| `.elf` | Linux program |
| `.class` | Java bytecode |
| `.pyc` | Python bytecode |
| `.pyd` | Python extension |
| `.wasm` | WebAssembly |
| `.node` | Node native addon |
| `.rlib` | Rust library |
| `.pdb` | Debug symbols |
| `.dmp` | Crash dump |
| `.hex` | Firmware image |

### Fonts (detected by size)

| Extension | What it is |
| --- | --- |
| `.ttf` | TrueType font |
| `.otf` | OpenType font |
| `.woff` | Web font |
| `.woff2` | Web font |
| `.eot` | Web font |
| `.ttc` | Font collection |

### AI models (detected by size)

| Extension | What it is |
| --- | --- |
| `.gguf` | GGUF model |
| `.ggml` | GGML model |
| `.safetensors` | Safetensors weights |
| `.pt` | PyTorch weights |
| `.pth` | PyTorch weights |
| `.ckpt` | Checkpoint |
| `.onnx` | ONNX model |
| `.tflite` | TensorFlow Lite model |
| `.h5` | Keras or HDF5 file |
| `.hdf5` | HDF5 file |
| `.pb` | TensorFlow graph |
| `.mlmodel` | Core ML model |
| `.llamafile` | Llamafile |
| `.npz` | NumPy arrays |
| `.npy` | NumPy array |
| `.joblib` | Saved scikit-learn model |
| `.pkl` | Python pickle |
| `.pickle` | Python pickle |

### Datasets (detected by size)

| Extension | What it is |
| --- | --- |
| `.csv` | CSV table |
| `.tsv` | TSV table |
| `.jsonl` | JSON lines |
| `.ndjson` | JSON lines |
| `.parquet` | Parquet table |
| `.feather` | Feather table |
| `.arrow` | Arrow table |
| `.avro` | Avro data |
| `.orc` | ORC table |
| `.dta` | Stata data |
| `.sav` | SPSS data |
| `.rds` | R data |
| `.rdata` | R data |
| `.mat` | MATLAB data |
| `.nc` | NetCDF data |
| `.tfrecord` | TensorFlow records |
| `.geojson` | GeoJSON map data |
| `.shp` | Shapefile |
| `.gpx` | GPS track |
| `.kml` | Map markup |

### Databases (detected by size)

| Extension | What it is |
| --- | --- |
| `.db` | Database |
| `.sqlite` | SQLite database |
| `.sqlite3` | SQLite database |
| `.mdb` | Access database |
| `.accdb` | Access database |
| `.mdf` | SQL Server database |
| `.ldf` | SQL Server log |
| `.bak` | Backup |
| `.dump` | Database dump |
| `.rdb` | Redis snapshot |
| `.duckdb` | DuckDB database |
| `.lmdb` | LMDB database |

### 3D, CAD and design (detected by size)

| Extension | What it is |
| --- | --- |
| `.fbx` | FBX 3D model |
| `.gltf` | glTF 3D model |
| `.glb` | glTF 3D model |
| `.stl` | STL 3D model |
| `.blend` | Blender scene |
| `.3ds` | 3D Studio model |
| `.max` | 3ds Max scene |
| `.ma` | Maya scene |
| `.mb` | Maya scene |
| `.usd` | USD scene |
| `.usdz` | USD scene |
| `.dae` | Collada model |
| `.uasset` | Unreal asset |
| `.umap` | Unreal level |
| `.unity` | Unity scene |
| `.prefab` | Unity prefab |
| `.dwg` | AutoCAD drawing |
| `.dxf` | CAD drawing |
| `.step` | CAD model |
| `.stp` | CAD model |
| `.iges` | CAD model |
| `.sldprt` | SolidWorks part |
| `.f3d` | Fusion 360 design |
| `.fig` | Figma file |
| `.sketch` | Sketch file |
| `.xd` | Adobe XD file |
| `.indd` | InDesign file |
| `.kra` | Krita image |

### Disk images (detected by size)

| Extension | What it is |
| --- | --- |
| `.iso` | Disc image |
| `.img` | Disk image |
| `.vmdk` | VMware disk |
| `.vdi` | VirtualBox disk |
| `.vhd` | Virtual hard disk |
| `.vhdx` | Virtual hard disk |
| `.qcow2` | QEMU disk |
| `.dmg` | Mac disk image |
| `.wim` | Windows image |
| `.ova` | Virtual machine |
| `.ovf` | Virtual machine |

### Plain text and logs (detected by size)

| Extension | What it is |
| --- | --- |
| `.txt` | Text |
| `.log` | Log |
| `.out` | Program output |
| `.lst` | List |
| `.diff` | Diff |
| `.patch` | Patch |
| `.pem` | Certificate or key |
| `.crt` | Certificate |
| `.lock` | Lock file |

<!-- table:end -->

Not listed here: an extension we have no rule for lands in "Other" (binary) or "Plain text and
logs" (text), after the first-bytes check above.
