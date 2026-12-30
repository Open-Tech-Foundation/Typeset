//! The generated reference in `docs/` matches the engine's tables:
//! `docs/SUPPORTED.md`, `docs/supported.json` and `docs/tree.schema.json`.
//! `OTF_BLESS=1 cargo test -p otf-typeset --test reference` (`tsr
//! reference`) writes them anew.
// Written with Tailwind classes; `style`-only trees are tested in every build.
#![cfg(feature = "tailwind")]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};

use otf_typeset::reference::supported;

fn docs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs")
}

fn files() -> Vec<(&'static str, String)> {
    let s = supported();
    vec![
        ("SUPPORTED.md", s.to_markdown()),
        ("supported.json", s.to_json()),
        (
            "tree.schema.json",
            otf_treeframe_nodes::json_schema(&otf_typeset::fields()),
        ),
    ]
}

/// Which of `files` differ from what is on disk under `dir`.
fn stale(dir: &Path, files: &[(&'static str, String)]) -> Vec<&'static str> {
    files
        .iter()
        .filter(|(name, text)| std::fs::read_to_string(dir.join(name)).ok().as_ref() != Some(text))
        .map(|(name, _)| *name)
        .collect()
}

#[test]
fn reference_is_current() {
    let files = files();
    if std::env::var_os("OTF_BLESS").is_some() {
        for (name, text) in &files {
            std::fs::write(docs().join(name), text).unwrap();
        }
    }
    let stale = stale(&docs(), &files);
    assert!(
        stale.is_empty(),
        "out of date in docs/: {stale:?}; run `tsr reference` and commit the result"
    );
}

/// The check fails when a table changes: a reference with one more gap, or
/// one less class, no longer matches the files.
#[test]
fn the_check_fails_when_a_table_changes() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("reference-check");
    std::fs::create_dir_all(&dir).unwrap();
    let files = files();
    for (name, text) in &files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    assert_eq!(stale(&dir, &files), Vec::<&str>::new());
    // A table changes: the variants lose one, a gap's hint changes.
    let mut changed = supported();
    changed.variants = &changed.variants[1..];
    let markdown = changed.to_markdown();
    let json = changed.to_json();
    assert_ne!(markdown, files[0].1);
    assert_ne!(json, files[1].1);
    let edited = vec![("SUPPORTED.md", markdown), ("supported.json", json)];
    assert_eq!(stale(&dir, &edited), ["SUPPORTED.md", "supported.json"]);
    let mut changed = supported();
    changed.gaps[0].hint = "Something else.";
    assert_ne!(changed.to_markdown(), files[0].1);
}

/// The tree and `style` come first, Tailwind after, as an add-on.
#[test]
fn css_comes_before_tailwind() {
    let text = supported().to_markdown();
    let at = |heading: &str| text.find(&format!("\n## {heading}\n")).unwrap();
    assert!(at("Container tags") < at("Base styles"));
    assert!(at("Base styles") < at("Style properties"));
    assert!(at("Style properties") < at("Tailwind classes"));
    at("Colour scheme");
    assert!(text.contains("`dark:`") && text.contains("`color_scheme`"));
    assert!(at("Tailwind classes") < at("Variants"));
    assert!(at("Variants") < at("Classes"));
}

#[test]
fn the_json_reads_back() {
    let s = supported();
    let value: serde_json::Value = serde_json::from_str(&s.to_json()).unwrap();
    assert_eq!(value["tailwind"], s.tailwind.unwrap());
    assert_eq!(value["tags"].as_array().unwrap().len(), s.tags.len());
    assert_eq!(value["variants"][0], "sm");
    let groups = value["classes"].as_array().unwrap();
    assert_eq!(groups.len(), s.groups.len());
    let roots: Vec<&str> = groups
        .iter()
        .flat_map(|g| g["utilities"].as_array().unwrap())
        .map(|u| u["root"].as_str().unwrap())
        .collect();
    assert!(roots.contains(&"p") && roots.contains(&"bg"), "{roots:?}");
    assert_eq!(value["pageSizes"][1]["keyword"], "A4");
    assert_eq!(value["pageSizes"][1]["width"], 210);
    assert!(
        value["limits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["name"] == "max_depth" && l["default"] == 128)
    );
    let gaps = value["gaps"].as_array().unwrap();
    assert!(gaps.iter().all(|g| !g["hint"].as_str().unwrap().is_empty()));
    let schema: serde_json::Value =
        serde_json::from_str(&otf_treeframe_nodes::json_schema(&otf_typeset::fields())).unwrap();
    assert_eq!(schema["$ref"], "#/$defs/node");
}

/// What the reference lists is what the engine does: every family's sample
/// class and every listed standalone class is accepted; every gap's
/// literal class is refused, with that gap's hint.
#[test]
fn listed_classes_work_and_gaps_are_refused() {
    let s = supported();
    for group in &s.groups {
        for u in &group.utilities {
            for k in &u.keywords {
                let class = format!("{}-{k}", u.root);
                assert!(s.class_is_supported(&class), "{class}");
            }
            if u.bare {
                assert!(s.class_is_supported(u.root), "{}", u.root);
            }
        }
        for c in &group.classes {
            assert!(s.class_is_supported(c), "{c}");
        }
    }
    for gap in &s.gaps {
        if gap.kind != otf_treeframe_nodes::gaps::GapKind::Class {
            continue;
        }
        for pattern in gap.patterns.iter().filter(|p| !p.contains('*')) {
            assert!(
                !s.class_is_supported(pattern),
                "{pattern} is listed as a gap"
            );
            assert_eq!(
                s.class_hint(pattern).as_deref(),
                Some(gap.hint),
                "{pattern}"
            );
        }
    }
    for v in s.variants {
        assert!(s.class_is_supported(&format!("{v}:p-4")), "{v}");
    }
}
