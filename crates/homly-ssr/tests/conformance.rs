use std::{fs, path::Path};

use homly_ssr::{RenderOptions, render_template};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    name: String,
    mode: Mode,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Template,
    Fragment,
}

#[test]
fn shared_fixtures_match_byte_for_byte() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/fixtures");
    let manifest = include_str!("../../../conformance/fixtures/index.json");
    let fixtures: Vec<Fixture> = serde_json::from_str(manifest).expect("fixture manifest");
    assert!(fixtures.len() >= 30);
    let mut failures = Vec::new();

    for fixture in fixtures {
        let dir = root.join(&fixture.name);
        let read = |file: &str| {
            fs::read_to_string(dir.join(file))
                .unwrap_or_else(|e| panic!("{}: {file}: {e}", fixture.name))
        };
        let options = RenderOptions {
            seed: matches!(fixture.mode, Mode::Template),
            ..RenderOptions::default()
        };
        let expected = read("expected.html");
        match render_template(&read("template.html"), &read("state.json"), options) {
            Ok(actual) if actual == expected => eprintln!("✓ {}", fixture.name),
            Ok(actual) => failures.push(format!(
                "{}\n  expected: {expected:?}\n  actual:   {actual:?}",
                fixture.name
            )),
            Err(error) => failures.push(format!("{}: {error}", fixture.name)),
        }
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
