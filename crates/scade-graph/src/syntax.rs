//! Exact definitions and call sites read from tree-sitter syntax trees. It is compiled only with the `syntax` feature and replaces the line patterns in `lib.rs` for the languages that have a grammar: Rust, Python, JavaScript, TypeScript, Go, Java, C and C++. Other languages, and files a grammar cannot read, keep the line patterns.
//!
//! `parse(language, text)` returns `Parsed`: a list of `Definition` (name, kind, start and end line, parent) and `calls`, a list per line of `Call` (the name called and, when the call goes through a value or a path, the last name of that value or path). TypeScript is tried with the plain grammar first and with the TSX grammar when the first tree has errors, because the TSX grammar reads `<T>value` casts as tags.
//!
//! The walk is depth limited (400 levels) so generated or minified code cannot stall it. `definition` maps node kinds to the same kinds the line patterns report (`fn`, `struct`, `impl`, `class`, `method`, `func`, `function` and so on). Methods get the type they belong to: the enclosing definition, the receiver type of a Go method, or the scope of a C++ `Type::method`. For `impl` blocks the type name is the definition, so methods group under it. `call` and `callee` find the called name and its receiver for call expressions, Java method invocations and constructor calls; `last_name` reduces a receiver such as `self.cache` to `cache`.
//!
//! `covers(language)` tells whether a language is read from a tree in this build.

use crate::Language;
use tree_sitter::{Node, Parser};

const MAX_DEPTH: usize = 400;

pub struct Definition {
    pub name: String,
    pub kind: String,
    pub line: usize,
    pub end: usize,
    pub parent: Option<String>,
}

#[derive(Clone)]
pub struct Call {
    pub owner: Option<String>,
    pub name: String,
}

pub struct Parsed {
    pub definitions: Vec<Definition>,
    pub calls: Vec<Vec<Call>>,
}

fn grammar(language: Language) -> Option<tree_sitter::Language> {
    Some(match language {
        Language::Rust => tree_sitter_rust::LANGUAGE.into(),
        Language::Python => tree_sitter_python::LANGUAGE.into(),
        Language::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
        Language::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        Language::Go => tree_sitter_go::LANGUAGE.into(),
        Language::Java => tree_sitter_java::LANGUAGE.into(),
        Language::C => tree_sitter_c::LANGUAGE.into(),
        Language::Cpp => tree_sitter_cpp::LANGUAGE.into(),
        _ => return None,
    })
}

pub fn covers(language: Language) -> bool {
    grammar(language).is_some()
}

pub fn parse(language: Language, text: &str) -> Option<Parsed> {
    let mut parser = Parser::new();
    parser.set_language(&grammar(language)?).ok()?;
    let mut tree = parser.parse(text, None)?;
    if language == Language::TypeScript && tree.root_node().has_error() {
        let mut tsx = Parser::new();
        tsx.set_language(&tree_sitter_typescript::LANGUAGE_TSX.into()).ok()?;
        if let Some(other) = tsx.parse(text, None)
            && !other.root_node().has_error()
        {
            tree = other;
        }
    }
    let mut walk = Walk {
        language,
        src: text.as_bytes(),
        definitions: Vec::new(),
        calls: vec![Vec::new(); text.lines().count().max(1)],
    };
    walk.visit(tree.root_node(), None, 0);
    Some(Parsed { definitions: walk.definitions, calls: walk.calls })
}

struct Walk<'a> {
    language: Language,
    src: &'a [u8],
    definitions: Vec<Definition>,
    calls: Vec<Vec<Call>>,
}

impl Walk<'_> {
    fn text(&self, node: Node) -> String {
        node.utf8_text(self.src).unwrap_or_default().to_string()
    }

    fn field(&self, node: Node, name: &str) -> Option<String> {
        node.child_by_field_name(name).map(|n| self.text(n))
    }

    fn visit(&mut self, node: Node, parent: Option<String>, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        let mut inner = parent.clone();
        if let Some((kind, name, owner)) = self.definition(node)
            && !name.is_empty()
        {
            self.definitions.push(Definition {
                name: name.clone(),
                kind: kind.to_string(),
                line: node.start_position().row + 1,
                end: node.end_position().row + 1,
                parent: owner.or(parent),
            });
            inner = Some(name);
        }
        if let Some(call) = self.call(node) {
            let row = node.start_position().row;
            if let Some(line) = self.calls.get_mut(row) {
                line.push(call);
            }
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.visit(child, inner.clone(), depth + 1);
        }
    }

    fn definition(&self, node: Node) -> Option<(&'static str, String, Option<String>)> {
        let named = |kind: &'static str| self.field(node, "name").map(|name| (kind, name, None));
        match (self.language, node.kind()) {
            (Language::Rust, "function_item" | "function_signature_item") => named("fn"),
            (Language::Rust, "struct_item") => named("struct"),
            (Language::Rust, "enum_item") => named("enum"),
            (Language::Rust, "union_item") => named("union"),
            (Language::Rust, "trait_item") => named("trait"),
            (Language::Rust, "mod_item") => named("mod"),
            (Language::Rust, "type_item") => named("type"),
            (Language::Rust, "const_item") => named("const"),
            (Language::Rust, "static_item") => named("static"),
            (Language::Rust, "macro_definition") => named("macro"),
            (Language::Rust, "impl_item") => {
                node.child_by_field_name("type").and_then(|t| self.type_name(t)).map(|name| ("impl", name, None))
            }
            (Language::Python, "function_definition") => named("def"),
            (Language::Python, "class_definition") => named("class"),
            (Language::JavaScript | Language::TypeScript, kind) => match kind {
                "function_declaration" | "generator_function_declaration" | "function_signature" => named("function"),
                "class_declaration" | "abstract_class_declaration" | "class" => named("class"),
                "method_definition" | "method_signature" | "abstract_method_signature" => named("method"),
                "interface_declaration" => named("interface"),
                "enum_declaration" => named("enum"),
                "type_alias_declaration" => named("type"),
                "internal_module" | "module" => named("namespace"),
                "variable_declarator" => {
                    let value = node.child_by_field_name("value")?;
                    matches!(value.kind(), "arrow_function" | "function_expression" | "function" | "generator_function")
                        .then(|| named("function"))?
                }
                _ => None,
            },
            (Language::Go, "function_declaration") => named("func"),
            (Language::Go, "method_declaration") => {
                let receiver = node.child_by_field_name("receiver").and_then(|r| self.first_of(r, "type_identifier"));
                self.field(node, "name").map(|name| ("func", name, receiver))
            }
            (Language::Go, "type_spec") => {
                let kind = match node.child_by_field_name("type").map(|t| t.kind()) {
                    Some("struct_type") => "struct",
                    Some("interface_type") => "interface",
                    _ => "type",
                };
                named(kind)
            }
            (Language::Java, kind) => match kind {
                "class_declaration" => named("class"),
                "interface_declaration" => named("interface"),
                "enum_declaration" => named("enum"),
                "record_declaration" => named("record"),
                "method_declaration" | "constructor_declaration" => named("method"),
                _ => None,
            },
            (Language::C | Language::Cpp, kind) => match kind {
                "function_definition" => {
                    let declarator = self.function_name(node.child_by_field_name("declarator")?)?;
                    let (owner, name) = self.split_qualified(declarator);
                    Some(("function", name, owner))
                }
                "struct_specifier" | "class_specifier" | "union_specifier" | "enum_specifier"
                    if node.child_by_field_name("body").is_some() =>
                {
                    let kind = match kind {
                        "struct_specifier" => "struct",
                        "class_specifier" => "class",
                        "union_specifier" => "union",
                        _ => "enum",
                    };
                    named(kind)
                }
                "namespace_definition" => named("namespace"),
                _ => None,
            },
            _ => None,
        }
    }

    fn function_name<'t>(&self, mut node: Node<'t>) -> Option<Node<'t>> {
        for _ in 0..16 {
            match node.kind() {
                "function_declarator"
                | "pointer_declarator"
                | "reference_declarator"
                | "parenthesized_declarator"
                | "attributed_declarator" => {
                    node = node.child_by_field_name("declarator").or_else(|| node.named_child(0))?;
                }
                _ => return Some(node),
            }
        }
        None
    }

    fn split_qualified(&self, node: Node) -> (Option<String>, String) {
        if node.kind() == "qualified_identifier" {
            let owner = node.child_by_field_name("scope").map(|s| self.last_segment(&self.text(s)));
            let name = node.child_by_field_name("name").map(|n| self.split_qualified(n).1).unwrap_or_default();
            return (owner, name);
        }
        (None, self.text(node))
    }

    fn last_segment(&self, text: &str) -> String {
        let bare = text.split('<').next().unwrap_or(text);
        bare.rsplit("::").next().unwrap_or(bare).trim().to_string()
    }

    fn type_name(&self, node: Node) -> Option<String> {
        match node.kind() {
            "generic_type" => node.child_by_field_name("type").and_then(|t| self.type_name(t)),
            "scoped_type_identifier" => self.field(node, "name"),
            "type_identifier" | "primitive_type" => Some(self.text(node)),
            "reference_type" | "pointer_type" => node.child_by_field_name("type").and_then(|t| self.type_name(t)),
            _ => Some(self.last_segment(&self.text(node))),
        }
    }

    fn first_of(&self, node: Node, kind: &str) -> Option<String> {
        if node.kind() == kind {
            return Some(self.text(node));
        }
        let mut cursor = node.walk();
        let children: Vec<Node> = node.named_children(&mut cursor).collect();
        children.into_iter().find_map(|c| self.first_of(c, kind))
    }

    fn call(&self, node: Node) -> Option<Call> {
        match node.kind() {
            "call_expression" | "call" => self.callee(node.child_by_field_name("function")?),
            "method_invocation" => Some(Call {
                owner: node.child_by_field_name("object").and_then(|o| self.last_name(o)),
                name: self.field(node, "name")?,
            }),
            "new_expression" => self.callee(node.child_by_field_name("constructor")?),
            "object_creation_expression" => {
                node.child_by_field_name("type").and_then(|t| self.type_name(t)).map(|name| Call { owner: None, name })
            }
            _ => None,
        }
    }

    fn callee(&self, function: Node) -> Option<Call> {
        match function.kind() {
            "generic_function" | "template_function" => {
                self.callee(function.child_by_field_name("function").or_else(|| function.child_by_field_name("name"))?)
            }
            kind if is_name(kind) => Some(Call { owner: None, name: self.text(function) }),
            _ => {
                let name =
                    ["field", "property", "attribute", "name"].iter().find_map(|f| function.child_by_field_name(f))?;
                let owner = ["value", "object", "operand", "argument", "path", "scope"]
                    .iter()
                    .find_map(|f| function.child_by_field_name(f))
                    .and_then(|o| self.last_name(o));
                let name = if name.kind() == "template_function" { self.field(name, "name")? } else { self.text(name) };
                Some(Call { owner, name })
            }
        }
    }

    fn last_name(&self, node: Node) -> Option<String> {
        match node.kind() {
            kind if is_name(kind) || matches!(kind, "self" | "this" | "super" | "crate") => Some(self.text(node)),
            "generic_type" => node.child_by_field_name("type").and_then(|t| self.last_name(t)),
            _ => ["field", "property", "attribute", "name"]
                .iter()
                .find_map(|f| node.child_by_field_name(f))
                .filter(|n| is_name(n.kind()))
                .map(|n| self.text(n)),
        }
    }
}

fn is_name(kind: &str) -> bool {
    matches!(
        kind,
        "identifier"
            | "type_identifier"
            | "field_identifier"
            | "property_identifier"
            | "namespace_identifier"
            | "private_property_identifier"
            | "shorthand_property_identifier"
    )
}
