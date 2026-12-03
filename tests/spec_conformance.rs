//! Spec conformance of the renderer against the shared AST contract.
//!
//! `markplus-spec-tests` ships, for every CommonMark / GFM / extension spec
//! example, the AST `v2.0` that `markplus-core` produces (`fixtures/ast/*.jsonl`;
//! core checks it still produces them). These tests render those ASTs, so they
//! exercise the renderer on real parser output without depending on the parser:
//!
//! - **HTML** — compared with the spec's expected HTML after normalization.
//!   Ledger: `tests/spec/html_known_failures.txt`.
//! - **Typst** (`pdf` feature, `#[ignore]`d because it compiles ~860 PDFs) —
//!   every example's Typst body must compile. Ledger:
//!   `tests/spec/typst_known_failures.txt`. Run with
//!   `cargo test --release --test spec_conformance -- --ignored`.
//!
//! Ledgers may only shrink. Reasons: `bug` (renderer bug to fix), `renderer`
//! (intentional output difference), and for examples whose AST itself is off,
//! the reason core records in its own ledger. Regenerate after a deliberate
//! change with `MARKPLUS_SPEC_BLESS=1` (keeps reasons and notes).

use markplus_spec_tests::{Suite, ast_fixtures, check_suites_with};
use serde_json::Value;
use std::path::Path;

fn ledger(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/spec")
        .join(name)
}

fn blocks(ast: &Value) -> &[Value] {
    ast.as_array().map_or(&[], Vec::as_slice)
}

#[test]
fn html_output_matches_spec_known_failures_ledger() {
    let fixtures = ast_fixtures(&Suite::ALL);
    check_suites_with(&Suite::ALL, &ledger("html_known_failures.txt"), &|ex| {
        let mut out = String::new();
        markplus_render::blocks::render_html_document(blocks(&fixtures[&ex.key()]), &mut out);
        out
    });
}

#[cfg(feature = "pdf")]
#[test]
#[ignore = "compiles ~860 Typst documents; run with --ignored (release recommended)"]
fn typst_output_compiles_except_known_failures() {
    use markplus_render::{RenderEngine, SiteAsset};
    let fixtures = ast_fixtures(&Suite::ALL);
    let engine = RenderEngine::builder()
        .build_with_templates(Default::default())
        .expect("engine");
    markplus_spec_tests::check_examples(&Suite::ALL, &ledger("typst_known_failures.txt"), &|ex| {
        let asset = SiteAsset::new(None, blocks(&fixtures[&ex.key()]).to_vec());
        let body = engine.render_typst_body(&asset).expect("typst body");
        // A trailing sentinel so empty documents still have a page.
        let src = format!("{body}\n\nEND\n");
        engine.compile_pdf(&src).err().map(|e| {
            let msg: String = e.to_string().chars().take(300).collect();
            format!(
                "[{}]\n  markdown: {:?}\n  typst:    {body:?}\n  error:    {msg}",
                ex.section, ex.markdown
            )
        })
    });
}
