//! Macros of `prism-bridge`: `#[derive(IntoElement)]` for components and
//! `#[test]` for tests that run with a headless app.

extern crate proc_macro;
use proc_macro::{Delimiter, TokenStream, TokenTree};

/// `#[derive(IntoElement)]` on a `RenderOnce` type: it becomes an element
/// through `Component`.
#[proc_macro_derive(IntoElement)]
pub fn derive_into_element(input: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    // The name follows `struct` or `enum`; generics, if any, follow it.
    let mut name = None;
    let mut generics = String::new();
    let mut i = 0;
    while i < tokens.len() {
        if let TokenTree::Ident(id) = &tokens[i] {
            let s = id.to_string();
            if s == "struct" || s == "enum" {
                if let Some(TokenTree::Ident(n)) = tokens.get(i + 1) {
                    name = Some(n.to_string());
                    // `<...>` right after the name.
                    if let Some(TokenTree::Punct(p)) = tokens.get(i + 2) {
                        if p.as_char() == '<' {
                            let mut depth = 0;
                            for t in &tokens[i + 2..] {
                                let text = t.to_string();
                                if let TokenTree::Punct(p) = t {
                                    if p.as_char() == '<' {
                                        depth += 1;
                                    } else if p.as_char() == '>' {
                                        depth -= 1;
                                    }
                                }
                                generics.push_str(&text);
                                generics.push(' ');
                                if depth == 0 {
                                    break;
                                }
                            }
                        }
                    }
                }
                break;
            }
        }
        i += 1;
    }
    let name = name.expect("IntoElement: a struct or enum");
    // Generic parameters without their bounds, for the type.
    let params = strip_bounds(&generics);
    let code = format!(
        "impl {generics} ::prism_bridge::IntoElement for {name} {params} {{
            type Element = ::prism_bridge::Component<Self>;
            fn into_element(self) -> Self::Element {{
                ::prism_bridge::Component::new(self)
            }}
        }}"
    );
    code.parse().expect("generated code")
}

fn strip_bounds(generics: &str) -> String {
    if generics.is_empty() {
        return String::new();
    }
    let inner = generics
        .trim()
        .trim_start_matches('<')
        .trim_end_matches('>');
    let mut params = Vec::new();
    let mut depth = 0;
    let mut current = String::new();
    for c in inner.chars() {
        match c {
            '<' => {
                depth += 1;
                current.push(c);
            }
            '>' => {
                depth -= 1;
                current.push(c);
            }
            ',' if depth == 0 => {
                params.push(std::mem::take(&mut current));
            }
            _ => current.push(c),
        }
    }
    if !current.trim().is_empty() {
        params.push(current);
    }
    let names: Vec<String> = params
        .iter()
        .map(|p| p.split(':').next().unwrap_or("").trim().to_string())
        .filter(|p| !p.is_empty())
        .collect();
    format!("<{}>", names.join(", "))
}

/// `#[prism_bridge::test]`: a test given a `&mut TestAppContext`. These tests
/// drive the interface through a headless app; they are ignored by default
/// (`cargo test -- --ignored` runs them) because the frames of elements
/// come from PrismSDK's native layout, which a headless app does not run.
#[proc_macro_attribute]
pub fn test(_args: TokenStream, item: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = item.into_iter().collect();
    // fn name ( params ) body
    let fn_pos = tokens
        .iter()
        .position(|t| matches!(t, TokenTree::Ident(i) if i.to_string() == "fn"))
        .expect("#[test] on a function");
    let name = tokens[fn_pos + 1].to_string();
    let params = tokens[fn_pos + 2..]
        .iter()
        .find_map(|t| match t {
            TokenTree::Group(g) if g.delimiter() == Delimiter::Parenthesis => {
                Some(g.stream().to_string())
            }
            _ => None,
        })
        .unwrap_or_default();
    let takes_cx = !params.trim().is_empty();
    let inner: TokenStream = tokens.iter().cloned().collect();
    let inner = inner.to_string();
    let call = if takes_cx {
        format!(
            "let mut cx = ::prism_bridge::TestAppContext::new(); {name}(&mut cx); drop(cx); ::prism_bridge::test::teardown();"
        )
    } else {
        format!("{name}();")
    };
    let code = format!(
        "#[::core::prelude::v1::test]
        #[ignore = \"drives the interface headlessly: element frames need PrismSDK's native layout (cargo test -- --ignored)\"]
        fn {name}() {{
            {inner}
            {call}
        }}"
    );
    code.parse().expect("generated code")
}
