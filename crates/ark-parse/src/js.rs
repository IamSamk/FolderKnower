//! TypeScript / TSX / JavaScript extraction.

use ark_scan::Language;
use ark_schema::Visibility;
use tree_sitter::Node;

use crate::facts::*;
use crate::uiname;
use crate::util::*;

struct X<'a, 'f> {
    lang: Language,
    src: &'a [u8],
    facts: &'f mut FileFacts,
    fn_stack: Vec<usize>,
    class_stack: Vec<String>,
    exported: std::collections::BTreeSet<String>,
    /// Enclosing JSX elements that decide what their children do (links, forms).
    jsx_ctx: Vec<JsxCtx>,
}

#[derive(Default)]
struct JsxCtx {
    /// `href`/`to` of an enclosing link: a button inside it navigates.
    href: Option<String>,
    /// `<form onSubmit>`: handler, action. A submit button inside it runs this.
    form: Option<(Option<String>, Option<String>)>,
}

pub fn extract(lang: Language, root: Node, src: &[u8], _path: &str, facts: &mut FileFacts) {
    let mut x = X {
        lang,
        src,
        facts,
        fn_stack: Vec::new(),
        class_stack: Vec::new(),
        exported: Default::default(),
        jsx_ctx: Vec::new(),
    };
    x.visit(root);
    let exported = std::mem::take(&mut x.exported);
    for f in &mut x.facts.functions {
        let top = f.qualname.split('.').next().unwrap_or(&f.qualname);
        if exported.contains(top) && f.visibility == Visibility::Internal {
            f.visibility = Visibility::Public;
        }
    }
    x.facts.exports.extend(exported);
}

fn is_fn(kind: &str) -> bool {
    matches!(
        kind,
        "function_declaration"
            | "generator_function_declaration"
            | "function_expression"
            | "function"
            | "arrow_function"
            | "method_definition"
    )
}

fn strip_type(t: &str) -> String {
    clip(t.trim_start_matches(':').trim(), 80)
}

impl X<'_, '_> {
    fn t(&self, n: Node) -> &str {
        text(n, self.src)
    }

    /// Icon components rendered inside `node` (two levels deep): `<TrashIcon />`, `<FaSearch />`.
    fn icon_children(&self, node: Node, depth: u8) -> Vec<String> {
        let mut out = Vec::new();
        for c in named_children(node) {
            let tag = match c.kind() {
                "jsx_self_closing_element" => c.child_by_field_name("name"),
                "jsx_element" => c
                    .child_by_field_name("open_tag")
                    .and_then(|o| o.child_by_field_name("name")),
                _ => None,
            };
            if let Some(t) = tag {
                let n = self.t(t);
                let up = |p: &str| {
                    n.strip_prefix(p)
                        .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_uppercase()))
                };
                if n.ends_with("Icon")
                    || ["Fa", "Lu", "Md", "Io", "Bs", "Ri", "Hi", "Fi", "Ai", "Tb"]
                        .iter()
                        .any(|p| up(p))
                {
                    out.push(n.to_owned());
                }
            }
            if depth < 2 && matches!(c.kind(), "jsx_element" | "jsx_expression") {
                out.extend(self.icon_children(c, depth + 1));
            }
        }
        out
    }

    fn cur_fn(&self) -> Option<String> {
        self.fn_stack
            .last()
            .map(|&i| self.facts.functions[i].qualname.clone())
    }

    fn visit(&mut self, node: Node) {
        let kind = node.kind();
        match kind {
            "import_statement" => self.import(node),
            "export_statement" => self.export(node),
            "class_declaration" | "class" | "abstract_class_declaration" => {
                self.class(node);
                return;
            }
            "variable_declarator" => {
                self.zod_schema(node);
                self.trpc_router(node);
            }
            "call_expression" => self.call(node),
            "jsx_element" | "jsx_self_closing_element" => {
                let ctx = self.jsx(node);
                if node.kind() == "jsx_element" {
                    self.jsx_ctx.push(ctx);
                    for c in named_children(node) {
                        self.visit(c);
                    }
                    self.jsx_ctx.pop();
                    return;
                }
            }
            "string" => self.verb_check(node),
            _ => {}
        }
        if is_fn(kind)
            && let Some(name) = self.fn_name(node)
        {
            self.function(node, name);
            return;
        }
        for c in named_children(node) {
            self.visit(c);
        }
    }

    /// Record `"POST"` in `req.method === "POST"`, `case "POST":` or `["GET", "POST"].includes(..)`.
    fn verb_check(&mut self, node: Node) {
        let v = self.t(node).trim_matches(['"', '\'']);
        if !matches!(
            v,
            "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS"
        ) {
            return;
        }
        let ok = node
            .parent()
            .is_some_and(|p| matches!(p.kind(), "binary_expression" | "switch_case" | "array"));
        if ok && !self.facts.verbs_checked.iter().any(|x| x == v) {
            self.facts.verbs_checked.push(v.to_owned());
        }
    }

    /// Name for a function node, or None for anonymous inline callbacks
    /// (their body is attributed to the enclosing function).
    fn fn_name(&self, node: Node) -> Option<String> {
        if let Some(n) = node.child_by_field_name("name") {
            return Some(self.t(n).to_owned());
        }
        let parent = node.parent()?;
        match parent.kind() {
            "variable_declarator" => parent
                .child_by_field_name("name")
                .filter(|n| n.kind() == "identifier")
                .map(|n| self.t(n).to_owned()),
            "pair" => parent
                .child_by_field_name("key")
                .map(|n| self.t(n).trim_matches(['"', '\'']).to_owned()),
            "assignment_expression" => parent.child_by_field_name("left").map(|n| {
                let l = self.t(n);
                l.rsplit('.').next().unwrap_or(l).to_owned()
            }),
            "public_field_definition" | "field_definition" => parent
                .child_by_field_name("property")
                .or_else(|| parent.child_by_field_name("name"))
                .map(|n| self.t(n).to_owned()),
            // Inline callback at module level, e.g. `app.get("/x", (req, res) => ...)`.
            "arguments" if self.fn_stack.is_empty() => {
                let call = parent.parent()?;
                let callee = ark_metrics::callee_name(self.lang, call, self.src)?;
                Some(format!("{callee}@L{}", line(node)))
            }
            // `export default function () {}` / `export default () => ...`
            "export_statement" => Some("default".to_owned()),
            // `const go = useCallback((i) => ..., [])`: the wrapper keeps the function's name.
            "arguments" => {
                let call = parent.parent()?;
                let callee = call.child_by_field_name("function").map(|f| self.t(f))?;
                if !matches!(
                    callee.rsplit('.').next().unwrap_or(callee),
                    "useCallback" | "memo" | "forwardRef" | "useEvent" | "useEffectEvent"
                ) {
                    return None;
                }
                let decl = call
                    .parent()
                    .filter(|p| p.kind() == "variable_declarator")?;
                decl.child_by_field_name("name")
                    .filter(|n| n.kind() == "identifier")
                    .map(|n| self.t(n).to_owned())
            }
            _ => None,
        }
    }

    fn function(&mut self, node: Node, name: String) {
        let qualname = match self.class_stack.last() {
            Some(c) => format!("{c}.{name}"),
            None => name.clone(),
        };
        let text_all = self.t(node);
        let visibility = if node.kind() == "method_definition" {
            let has = |k: &str| named_children(node).iter().any(|c| self.t(*c) == k);
            if name.starts_with('#') || has("private") {
                Visibility::Private
            } else if has("protected") {
                Visibility::Protected
            } else {
                Visibility::Public
            }
        } else {
            Visibility::Internal
        };
        let params = node
            .child_by_field_name("parameters")
            .map(|p| self.params(p))
            .or_else(|| {
                // `x => ...` single bare parameter
                node.child_by_field_name("parameter").map(|p| {
                    vec![ParamFact {
                        name: self.t(p).to_owned(),
                        ty: None,
                        default: None,
                    }]
                })
            })
            .unwrap_or_default();
        let return_type = node
            .child_by_field_name("return_type")
            .map(|r| strip_type(self.t(r)));
        let body = node.child_by_field_name("body").unwrap_or(node);
        let complexity = ark_metrics::analyze(self.lang, body, self.src, &name);
        let decorators = named_children(node)
            .into_iter()
            .filter(|c| c.kind() == "decorator")
            .map(|c| clip(self.t(c), 120))
            .collect();
        let is_async = text_all.trim_start().starts_with("async")
            || named_children(node).iter().any(|c| self.t(*c) == "async");
        self.facts.functions.push(FnFact {
            name,
            qualname,
            visibility,
            params,
            return_type,
            line_start: line(node),
            line_end: node.end_position().row as u32 + 1,
            byte_start: node.start_byte() as u32,
            byte_end: node.end_byte() as u32,
            calls: Vec::new(),
            decorators,
            complexity,
            is_component: false,
            is_async,
            idents: Vec::new(),
            flow: Vec::new(),
        });
        self.fn_stack.push(self.facts.functions.len() - 1);
        for c in named_children(node) {
            if c.kind() != "formal_parameters" {
                self.visit(c);
            }
        }
        self.fn_stack.pop();
    }

    fn params(&self, p: Node) -> Vec<ParamFact> {
        let mut out = Vec::new();
        for c in named_children(p) {
            let (name, ty, default) = match c.kind() {
                "identifier" => (self.t(c).to_owned(), None, None),
                "required_parameter" | "optional_parameter" => {
                    let name = c
                        .child_by_field_name("pattern")
                        .map(|n| clip(self.t(n), 40))
                        .unwrap_or_default();
                    let ty = c.child_by_field_name("type").map(|t| strip_type(self.t(t)));
                    let def = c.child_by_field_name("value").map(|v| clip(self.t(v), 40));
                    (name, ty, def)
                }
                "assignment_pattern" => (
                    c.child_by_field_name("left")
                        .map(|n| clip(self.t(n), 40))
                        .unwrap_or_default(),
                    None,
                    c.child_by_field_name("right").map(|v| clip(self.t(v), 40)),
                ),
                "comment" => continue,
                _ => (clip(self.t(c), 40), None, None),
            };
            if name == "this" {
                continue;
            }
            out.push(ParamFact { name, ty, default });
        }
        out
    }

    fn import(&mut self, node: Node) {
        let Some(src_node) = node.child_by_field_name("source") else {
            return;
        };
        let Some(source) = unquote(self.t(src_node)) else {
            return;
        };
        let mut names = Vec::new();
        fn collect(n: Node, src: &[u8], out: &mut Vec<String>) {
            match n.kind() {
                "import_specifier" => {
                    let local = n
                        .child_by_field_name("alias")
                        .or_else(|| n.child_by_field_name("name"));
                    if let Some(l) = local {
                        out.push(text(l, src).to_owned());
                    }
                }
                "identifier" => out.push(text(n, src).to_owned()),
                _ => {
                    for c in named_children(n) {
                        collect(c, src, out);
                    }
                }
            }
        }
        for c in named_children(node) {
            if c.kind() == "import_clause" {
                collect(c, self.src, &mut names);
            }
        }
        self.facts.imports.push(ImportFact {
            source,
            names,
            line: line(node),
        });
    }

    fn export(&mut self, node: Node) {
        if let Some(decl) = node.child_by_field_name("declaration") {
            if let Some(n) = decl.child_by_field_name("name") {
                self.exported.insert(self.t(n).to_owned());
            }
            for c in named_children(decl) {
                if c.kind() == "variable_declarator"
                    && let Some(n) = c.child_by_field_name("name")
                {
                    self.exported.insert(self.t(n).to_owned());
                }
            }
        }
        for c in named_children(node) {
            if c.kind() == "export_clause" {
                for s in named_children(c) {
                    if let Some(n) = s.child_by_field_name("name") {
                        self.exported.insert(self.t(n).to_owned());
                    }
                }
            }
        }
        if self.t(node).starts_with("export default") {
            if let Some(v) = node.child_by_field_name("value")
                && v.kind() == "identifier"
            {
                self.exported.insert(self.t(v).to_owned());
            }
            self.exported.insert("default".to_owned());
        }
    }

    fn class(&mut self, node: Node) {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.t(n).to_owned())
            .unwrap_or_else(|| format!("Class@L{}", line(node)));
        let mut bases = Vec::new();
        let mut decorators = Vec::new();
        for c in named_children(node) {
            match c.kind() {
                "class_heritage" => {
                    for h in named_children(c) {
                        for v in named_children(h) {
                            bases.push(clip(self.t(v), 60));
                        }
                    }
                }
                "decorator" => decorators.push(clip(self.t(c), 120)),
                _ => {}
            }
        }
        // Decorators may also sit on the parent export statement.
        if let Some(p) = node.parent()
            && p.kind() == "export_statement"
        {
            for c in named_children(p) {
                if c.kind() == "decorator" {
                    decorators.push(clip(self.t(c), 120));
                }
            }
        }
        let mut fields = Vec::new();
        if let Some(body) = node.child_by_field_name("body") {
            for m in named_children(body) {
                if matches!(m.kind(), "public_field_definition" | "field_definition") {
                    let fname = m
                        .child_by_field_name("property")
                        .or_else(|| m.child_by_field_name("name"))
                        .map(|n| self.t(n).to_owned())
                        .unwrap_or_default();
                    let ty = m.child_by_field_name("type").map(|t| strip_type(self.t(t)));
                    let decs: Vec<String> = named_children(m)
                        .into_iter()
                        .filter(|c| c.kind() == "decorator")
                        .map(|c| clip(self.t(c), 120))
                        .collect();
                    let value = if decs.is_empty() {
                        m.child_by_field_name("value").map(|v| clip(self.t(v), 120))
                    } else {
                        Some(decs.join(" "))
                    };
                    fields.push(FieldFact {
                        name: fname,
                        ty,
                        value,
                    });
                }
            }
        }
        self.facts.classes.push(ClassFact {
            name: name.clone(),
            bases,
            decorators,
            line: line(node),
            fields,
        });
        self.class_stack.push(name);
        for c in named_children(node) {
            self.visit(c);
        }
        self.class_stack.pop();
    }

    /// `export const userRouter = createTRPCRouter({ list: publicProcedure.query(..) })`:
    /// each procedure is an endpoint named `/trpc/user.list`.
    fn trpc_router(&mut self, node: Node) {
        let (Some(name), Some(value)) = (
            node.child_by_field_name("name"),
            node.child_by_field_name("value"),
        ) else {
            return;
        };
        if value.kind() != "call_expression" {
            return;
        }
        let Some(func) = value.child_by_field_name("function") else {
            return;
        };
        let ft = self.t(func);
        let last = ft.rsplit('.').next().unwrap_or(ft);
        if !matches!(last, "createTRPCRouter" | "router" | "createRouter") {
            return;
        }
        let Some(args) = value.child_by_field_name("arguments") else {
            return;
        };
        let Some(obj) = named_children(args)
            .into_iter()
            .find(|a| a.kind() == "object")
        else {
            return;
        };
        let var = self.t(name);
        let router = var
            .strip_suffix("Router")
            .or_else(|| var.strip_suffix("router"))
            .unwrap_or(var)
            .to_owned();
        for p in named_children(obj) {
            if p.kind() != "pair" {
                continue;
            }
            let (Some(k), Some(v)) = (p.child_by_field_name("key"), p.child_by_field_name("value"))
            else {
                continue;
            };
            if v.kind() != "call_expression" {
                continue;
            }
            let Some(vf) = v.child_by_field_name("function") else {
                continue;
            };
            let verb = self.t(vf).rsplit('.').next().unwrap_or("").to_owned();
            if !matches!(verb.as_str(), "query" | "mutation" | "subscription") {
                continue;
            }
            let key = self.t(k).trim_matches(['"', '\'']).to_owned();
            self.facts.routes.push(RouteFact {
                method: verb.to_ascii_uppercase(),
                path: format!("/trpc/{router}.{key}"),
                framework: "trpc".to_owned(),
                line: line(p),
                handler: None,
            });
        }
    }

    /// `const Todo = z.object({ title: z.string() })` is a schema shape.
    fn zod_schema(&mut self, node: Node) {
        let (Some(name), Some(value)) = (
            node.child_by_field_name("name"),
            node.child_by_field_name("value"),
        ) else {
            return;
        };
        if value.kind() != "call_expression" {
            return;
        }
        let Some(func) = value.child_by_field_name("function") else {
            return;
        };
        let ft = self.t(func);
        if !(ft == "z.object" || ft == "yup.object" || ft.ends_with("z.object")) {
            return;
        }
        let mut fields = Vec::new();
        if let Some(args) = value.child_by_field_name("arguments")
            && let Some(obj) = named_children(args).into_iter().next()
        {
            for p in named_children(obj) {
                if p.kind() == "pair"
                    && let (Some(k), Some(v)) =
                        (p.child_by_field_name("key"), p.child_by_field_name("value"))
                {
                    fields.push(FieldFact {
                        name: self.t(k).trim_matches(['"', '\'']).to_owned(),
                        ty: Some(clip(self.t(v), 60)),
                        value: None,
                    });
                }
            }
        }
        self.facts.classes.push(ClassFact {
            name: self.t(name).to_owned(),
            bases: vec!["zod".to_owned()],
            decorators: Vec::new(),
            line: line(node),
            fields,
        });
    }

    fn call(&mut self, node: Node) {
        let Some(func) = node.child_by_field_name("function") else {
            return;
        };
        let args = node.child_by_field_name("arguments");
        let arg_nodes = args.map(named_children).unwrap_or_default();
        let first_string = arg_nodes
            .first()
            .filter(|a| matches!(a.kind(), "string" | "template_string"))
            .and_then(|a| unquote(self.t(*a)));

        // require("x") / import("x")
        if (self.t(func) == "require" || func.kind() == "import")
            && let Some(source) = first_string.clone()
        {
            let names = node
                .parent()
                .filter(|p| p.kind() == "variable_declarator")
                .and_then(|p| p.child_by_field_name("name"))
                .map(|n| {
                    if n.kind() == "identifier" {
                        vec![self.t(n).to_owned()]
                    } else {
                        named_children(n)
                            .into_iter()
                            .map(|c| clip(self.t(c), 40))
                            .collect()
                    }
                })
                .unwrap_or_default();
            self.facts.imports.push(ImportFact {
                source,
                names,
                line: line(node),
            });
            return;
        }

        let Some(callee) = ark_metrics::callee_name(self.lang, node, self.src).map(str::to_owned)
        else {
            return;
        };
        let receiver = (func.kind() == "member_expression")
            .then(|| func.child_by_field_name("object"))
            .flatten()
            .map(|o| clip(self.t(o), 48));
        let mut ident_args: Vec<String> = arg_nodes
            .iter()
            .filter(|a| matches!(a.kind(), "identifier" | "member_expression"))
            .map(|a| clip(self.t(*a), 48))
            .collect();
        // Callbacks passed in option objects: useMutation({ mutationFn: createTodo }).
        for a in &arg_nodes {
            if a.kind() != "object" {
                continue;
            }
            for p in named_children(*a) {
                let v = match p.kind() {
                    "pair" => p.child_by_field_name("value"),
                    "shorthand_property_identifier" => Some(p),
                    _ => None,
                };
                if let Some(v) = v
                    && matches!(
                        v.kind(),
                        "identifier" | "member_expression" | "shorthand_property_identifier"
                    )
                {
                    ident_args.push(clip(self.t(v), 48));
                }
            }
        }
        let fact = CallFact {
            callee: callee.clone(),
            receiver: receiver.clone(),
            line: line(node),
            first_string: first_string.clone(),
            ident_args: ident_args.clone(),
            ..CallFact::default()
        };

        let recv_last = receiver
            .as_deref()
            .map(|r| r.rsplit('.').next().unwrap_or(r).to_ascii_lowercase());

        // Server routes: app.get("/path", handler), router.post(...)
        if let (Some(r), Some(path)) = (&recv_last, &first_string)
            && path.starts_with('/')
            && (is_http_method(&callee) || callee == "all")
            && (matches!(
                r.as_str(),
                "app" | "server" | "api" | "r" | "fastify" | "hono"
            ) || r.contains("router")
                || r.contains("route"))
        {
            let handler = ident_args.last().cloned().or_else(|| {
                arg_nodes
                    .iter()
                    .rev()
                    .find(|a| matches!(a.kind(), "arrow_function" | "function_expression"))
                    .map(|a| format!("{callee}@L{}", line(*a)))
            });
            self.facts.routes.push(RouteFact {
                method: callee.to_ascii_uppercase(),
                path: path.clone(),
                framework: "express".to_owned(),
                line: line(node),
                handler,
            });
        }

        // HTTP clients: fetch(url, { method }), axios.get(url), api.post(url)
        if let Some(url) = &first_string
            && (url.starts_with('/') || url.starts_with("http") || url.starts_with(":param"))
        {
            let mut method = None;
            let mut client = None;
            if callee == "fetch" || callee == "$fetch" || callee == "ofetch" {
                client = Some(callee.clone());
                method = Some(
                    arg_nodes
                        .get(1)
                        .and_then(|o| self.object_prop(*o, "method"))
                        .unwrap_or_else(|| "GET".to_owned()),
                );
            } else if let Some(r) = &recv_last
                && is_http_method(&callee)
                && (r.contains("axios")
                    || r.contains("api")
                    || r.contains("http")
                    || r.contains("client")
                    || r == "ky"
                    || r.contains("request"))
            {
                client = Some(r.clone());
                method = Some(callee.to_ascii_uppercase());
            } else if callee == "axios" || callee == "useSWR" || callee == "useFetch" {
                client = Some(callee.clone());
                method = Some("GET".to_owned());
            } else if is_api_path(url) && recv_last.is_none() {
                // Project wrapper such as req("/api/ask", body): the verb lives in
                // the wrapper, so take it from the name or options, else match any.
                client = Some(callee.clone());
                method = Some(if is_http_method(&callee) {
                    callee.to_ascii_uppercase()
                } else {
                    arg_nodes
                        .get(1)
                        .and_then(|o| self.object_prop(*o, "method"))
                        .unwrap_or_else(|| "ANY".to_owned())
                });
            }
            if let (Some(method), Some(client)) = (method, client) {
                self.facts.http_calls.push(HttpCallFact {
                    method: method.to_ascii_uppercase(),
                    url: url.clone(),
                    client,
                    line: line(node),
                    in_fn: self.cur_fn(),
                });
            }
        }

        // Desktop IPC. Tauri: invoke("cmd") reaches a Rust #[tauri::command] fn cmd.
        // Electron: ipcRenderer.invoke("ch") reaches ipcMain.handle("ch", fn).
        if let Some(name) = first_string.as_deref().filter(|n| is_ipc_name(n)) {
            let r = recv_last.as_deref().unwrap_or("");
            let client = match (callee.as_str(), r) {
                ("invoke", "" | "core" | "tauri" | "window.__tauri__") => Some("tauri"),
                ("invoke" | "send" | "sendsync", "ipcrenderer") => Some("electron"),
                _ => None,
            };
            if let Some(client) = client {
                self.facts.http_calls.push(HttpCallFact {
                    method: "IPC".to_owned(),
                    url: name.to_owned(),
                    client: client.to_owned(),
                    line: line(node),
                    in_fn: self.cur_fn(),
                });
            }
            if r == "ipcmain" && matches!(callee.as_str(), "handle" | "handleOnce" | "on") {
                let handler = ident_args.last().cloned().or_else(|| {
                    arg_nodes
                        .iter()
                        .rev()
                        .find(|a| matches!(a.kind(), "arrow_function" | "function_expression"))
                        .map(|a| format!("{callee}@L{}", line(*a)))
                });
                self.facts.routes.push(RouteFact {
                    method: "IPC".to_owned(),
                    path: name.to_owned(),
                    framework: "electron".to_owned(),
                    line: line(node),
                    handler,
                });
            }
        }

        match self.fn_stack.last() {
            Some(&i) => self.facts.functions[i].calls.push(fact),
            None => self.facts.top_calls.push(fact),
        }
    }

    fn object_prop(&self, obj: Node, key: &str) -> Option<String> {
        if obj.kind() != "object" {
            return None;
        }
        for p in named_children(obj) {
            if p.kind() == "pair"
                && p.child_by_field_name("key")
                    .map(|k| self.t(k).trim_matches(['"', '\'']))
                    == Some(key)
            {
                return p
                    .child_by_field_name("value")
                    .and_then(|v| unquote(self.t(v)));
            }
        }
        None
    }

    fn jsx(&mut self, node: Node) -> JsxCtx {
        if let Some(&i) = self.fn_stack.last() {
            let f = &mut self.facts.functions[i];
            if f.name
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase())
            {
                f.is_component = true;
            }
        }
        let open = if node.kind() == "jsx_element" {
            node.child_by_field_name("open_tag")
        } else {
            Some(node)
        };
        let Some(open) = open else {
            return JsxCtx::default();
        };
        let Some(tag_node) = open.child_by_field_name("name") else {
            return JsxCtx::default();
        };
        let tag = self.t(tag_node).to_owned();
        // Rendering a component is a dependency on it: <TodoList /> -> TodoList.
        if tag.starts_with(|c: char| c.is_ascii_uppercase())
            && let Some(&i) = self.fn_stack.last()
        {
            let (receiver, callee) = match tag.rsplit_once('.') {
                Some((r, c)) => (Some(r.to_owned()), c.to_owned()),
                None => (None, tag.clone()),
            };
            self.facts.functions[i].calls.push(CallFact {
                callee,
                receiver,
                line: line(node),
                first_string: None,
                ident_args: Vec::new(),
                ..CallFact::default()
            });
        }
        let mut event = None;
        let mut handler = None;
        let mut action = None;
        let mut callbacks = Vec::new();
        let mut label_attr = None;
        let mut href = None;
        let mut type_attr = None;
        let mut hints = uiname::Hints::default();
        for a in named_children(open) {
            if a.kind() != "jsx_attribute" {
                continue;
            }
            let kids = named_children(a);
            let Some(name) = kids.first().map(|n| self.t(*n).to_owned()) else {
                continue;
            };
            let value = kids.get(1).copied();
            {
                let lit = value.and_then(|v| unquote(self.t(v)));
                match name.as_str() {
                    "aria-label" => hints.aria = lit,
                    "title" => hints.title = lit,
                    "placeholder" => hints.placeholder = lit,
                    "alt" => hints.alt = lit,
                    "role" => hints.role = lit,
                    "id" => hints.id = lit,
                    "name" => hints.name_attr = lit,
                    "data-testid" | "data-test" | "data-cy" => hints.test_id = lit,
                    "className" | "class" => {
                        hints.class =
                            lit.or_else(|| value.and_then(|v| first_string_lit(self.t(v))))
                    }
                    _ => {}
                }
            }
            if name.len() > 2
                && name.starts_with("on")
                && name[2..].starts_with(|c: char| c.is_ascii_uppercase())
            {
                let (h, a) = value.map_or((None, None), |v| self.handler_of(v));
                callbacks.push((name.clone(), h.clone(), a.clone()));
                if event.is_none() {
                    event = Some(name);
                    (handler, action) = (h, a);
                }
            } else if matches!(name.as_str(), "href" | "to") && href.is_none() {
                href = value.map(|v| {
                    let raw = self.t(v).trim();
                    let raw = raw
                        .strip_prefix('{')
                        .and_then(|r| r.strip_suffix('}'))
                        .unwrap_or(raw);
                    clip(raw.trim().trim_matches(['"', '\'', '`']), 60)
                });
                if label_attr.is_none() {
                    label_attr = value.and_then(|v| unquote(self.t(v)));
                }
            } else if name == "type" {
                type_attr = value.and_then(|v| unquote(self.t(v)));
            } else if matches!(
                name.as_str(),
                "aria-label"
                    | "placeholder"
                    | "title"
                    | "alt"
                    | "label"
                    | "value"
                    | "href"
                    | "type"
            ) && label_attr.is_none()
            {
                label_attr = value.and_then(|v| unquote(self.t(v)));
            }
        }
        let ctx = JsxCtx {
            href: if matches!(tag.as_str(), "a" | "Link") {
                href.clone()
            } else {
                None
            },
            form: (tag == "form" && event.as_deref() == Some("onSubmit"))
                .then(|| (handler.clone(), action.clone())),
        };
        if action.is_none() && handler.is_none() {
            if let Some(h) = &ctx.href {
                action = Some(format!("navigate:{h}"));
            } else if event.is_none() && matches!(tag.as_str(), "button" | "Button" | "input") {
                // Inherit from the closest link or form this element sits in.
                if let Some(h) = self.jsx_ctx.iter().rev().find_map(|c| c.href.as_ref()) {
                    action = Some(format!("navigate:{h}"));
                } else if type_attr.as_deref() != Some("button")
                    && (tag != "input" || type_attr.as_deref() == Some("submit"))
                    && let Some((fh, fa)) = self.jsx_ctx.iter().rev().find_map(|c| c.form.clone())
                {
                    event = Some("onSubmit".to_owned());
                    handler = fh;
                    action = match (&handler, fa) {
                        (Some(_), _) => None,
                        (None, a) => a.or_else(|| Some("submit".to_owned())),
                    };
                }
            }
        }
        let interactive = matches!(
            tag.as_str(),
            "button" | "a" | "form" | "input" | "select" | "textarea" | "Link" | "Button"
        );
        if event.is_none() && action.is_none() && !interactive {
            return ctx;
        }
        let label = if node.kind() == "jsx_element" {
            let t: Vec<String> = named_children(node)
                .into_iter()
                .filter(|c| c.kind() == "jsx_text")
                .map(|c| self.t(c).trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect();
            if t.is_empty() {
                label_attr
            } else {
                Some(clip(&t.join(" "), 40))
            }
        } else {
            label_attr
        };
        hints.tag = tag.clone();
        hints.text = label.clone();
        hints.input_type = type_attr.clone();
        hints.handler = handler.clone();
        hints.event = event.clone();
        hints.action = action.clone();
        hints.href = href.clone();
        hints.icons = self.icon_children(node, 0);
        hints.component = self
            .cur_fn()
            .map(|q| q.rsplit(['#', '.']).next().unwrap_or(&q).to_owned());
        let name = uiname::name(&hints);
        self.facts.ui_elements.push(UiFact {
            tag,
            name,
            label,
            event,
            handler,
            action,
            callbacks,
            line: line(node),
            column: node.start_position().column as u32,
            in_fn: self.cur_fn(),
        });
        ctx
    }

    /// `{handleAdd}` -> `handleAdd`; `{() => save(id)}` -> `save`. Calls that are only
    /// plumbing (`e.preventDefault()`, `setOpen(false)`, `router.push(..)`) never win over a
    /// real call; when nothing else is called they become the element's `action`.
    fn handler_of(&self, v: Node) -> (Option<String>, Option<String>) {
        let inner = if v.kind() == "jsx_expression" {
            match named_children(v).into_iter().next() {
                Some(n) => n,
                None => return (None, None),
            }
        } else {
            v
        };
        match inner.kind() {
            "identifier" | "member_expression" => {
                let name = clip(self.t(inner), 60);
                match self.classify(&name) {
                    Callee::State => (None, Some(format!("state:{name}"))),
                    Callee::Prop => (
                        None,
                        Some(format!("prop:{}", name.trim_start_matches("props."))),
                    ),
                    _ => (Some(name), None),
                }
            }
            "call_expression" => match inner.child_by_field_name("function") {
                Some(f) => self.pick_call(&[(clip(self.t(f), 60), first_arg(inner, self.src))]),
                None => (None, None),
            },
            "arrow_function" | "function_expression" => {
                let Some(body) = inner.child_by_field_name("body") else {
                    return (None, None);
                };
                let mut calls = Vec::new();
                collect_calls(body, self.src, &mut calls);
                match self.pick_call(&calls) {
                    // Logic written inline (or an intentional no-op): not a missing handler.
                    (None, None) => (None, Some("inline".to_owned())),
                    r => r,
                }
            }
            _ => (None, None),
        }
    }

    /// `onSave` is a forwarded prop unless the component defines a function of that name.
    fn classify(&self, name: &str) -> Callee {
        match classify_callee(name) {
            Callee::Prop if self.facts.functions.iter().any(|f| f.name == name) => Callee::Fn,
            c => c,
        }
    }

    fn pick_call(&self, calls: &[(String, Option<String>)]) -> (Option<String>, Option<String>) {
        let mut action = None;
        for (name, arg) in calls {
            match self.classify(name) {
                Callee::Noise => {}
                Callee::Nav => {
                    action.get_or_insert(format!("navigate:{}", arg.as_deref().unwrap_or("")));
                }
                Callee::State | Callee::Prop => {
                    action.get_or_insert(if matches!(self.classify(name), Callee::Prop) {
                        format!("prop:{}", name.trim_start_matches("props."))
                    } else {
                        format!("state:{name}")
                    });
                }
                Callee::Fn => return (Some(name.clone()), None),
            }
        }
        (None, action)
    }
}

enum Callee {
    /// `e.preventDefault()`, `console.log(..)`: says nothing about what the element does.
    Noise,
    /// `router.push("/x")`, `navigate("/x")`.
    Nav,
    /// A React state setter: `setOpen`, `dispatch`.
    State,
    /// A callback prop forwarded as-is: `onClose`, `props.onSave`.
    Prop,
    Fn,
}

fn classify_callee(name: &str) -> Callee {
    let last = name.rsplit('.').next().unwrap_or(name);
    if matches!(
        last,
        "preventDefault"
            | "stopPropagation"
            | "stopImmediatePropagation"
            | "log"
            | "warn"
            | "error"
            | "focus"
            | "blur"
            | "select"
            | "click"
            | "reset"
            | "persist"
    ) {
        return Callee::Noise;
    }
    if matches!(
        name,
        "router.push"
            | "router.replace"
            | "router.back"
            | "navigate"
            | "window.open"
            | "window.location.assign"
            | "history.push"
            | "redirect"
    ) {
        return Callee::Nav;
    }
    let is_cap = |s: &str, p: &str| {
        s.len() > p.len()
            && s.starts_with(p)
            && s[p.len()..].starts_with(|c: char| c.is_ascii_uppercase())
    };
    if !name.contains('.') && (is_cap(name, "set") || name == "dispatch") {
        return Callee::State;
    }
    if is_cap(last, "on") && (!name.contains('.') || name.starts_with("props.")) {
        return Callee::Prop;
    }
    Callee::Fn
}

fn first_arg(call: Node, src: &[u8]) -> Option<String> {
    let args = call.child_by_field_name("arguments")?;
    let a = named_children(args).into_iter().next()?;
    Some(clip(text(a, src).trim_matches(['"', '\'', '`']), 60))
}

/// Every call in a handler body, in source order, with its first argument.
fn collect_calls(n: Node, src: &[u8], out: &mut Vec<(String, Option<String>)>) {
    if n.kind() == "call_expression"
        && let Some(f) = n.child_by_field_name("function")
    {
        // `a(..).then(..)` is reached again through its inner call; skip the chain text.
        let callee = text(f, src);
        if !callee.contains('(') {
            out.push((clip(callee, 60), first_arg(n, src)));
        }
    }
    for c in named_children(n) {
        collect_calls(c, src, out);
    }
}

/// A command or channel name: `ai_status`, `get-user`, `app:quit`. Not a URL or a sentence.
fn is_ipc_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 64
        && n.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.'))
}

/// A path that reads as a call into the project's own HTTP API.
fn is_api_path(url: &str) -> bool {
    ["/api/", "/v1/", "/v2/", "/graphql"]
        .iter()
        .any(|p| url.starts_with(p))
}

/// First quoted string inside an expression like `cn("btn-send", x && "y")`.
fn first_string_lit(expr: &str) -> Option<String> {
    let i = expr.find(['"', '\'', '`'])?;
    let q = expr[i..].chars().next()?;
    let rest = &expr[i + 1..];
    let j = rest.find(q)?;
    let s = &rest[..j];
    (!s.is_empty() && !s.contains("${")).then(|| s.to_owned())
}
