//! T2's check: every class in the Tailwind fixture gives the CSS Tailwind
//! generates for it, and sorts where Tailwind sorts it. The fixture comes from
//! `scripts/tailwind/generate.mjs`; see `tsr tailwind`.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::cascade::{Op, resolve_ops};
use crate::properties::{Declaration, parse_declaration};
use crate::theme::Theme;
use crate::utilities::{self, Target, Utility};

const FIXTURE: &str = include_str!("../tests/fixtures/tailwind.json");

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

/// Debug output with every number rounded, so 14.000001 and 14 agree.
fn rounded(declaration: &Declaration) -> String {
    let text = format!("{declaration:?}");
    let mut out = String::new();
    let mut number = String::new();
    let flush = |number: &mut String, out: &mut String| {
        if !number.is_empty() {
            match number.parse::<f64>() {
                Ok(n) => {
                    let r = (n * 1000.0).round() / 1000.0;
                    out.push_str(&format!("{}", if r == 0.0 { 0.0 } else { r }));
                }
                Err(_) => out.push_str(number),
            }
            number.clear();
        }
    };
    for c in text.chars() {
        let continues = c.is_ascii_digit()
            || (c == '.' && !number.is_empty())
            || (c == '-' && (number.is_empty() || number.ends_with('e')))
            || (c == 'e' && number.bytes().any(|b| b.is_ascii_digit()));
        if continues {
            number.push(c);
        } else {
            flush(&mut number, &mut out);
            out.push(c);
        }
    }
    flush(&mut number, &mut out);
    out
}

/// The element's ops, its children's, and each class parsed.
type ClassOps = (Vec<Op>, Vec<Op>, Vec<(String, Utility)>);

type Longhands = BTreeMap<&'static str, String>;

fn expected(css: &Value) -> Result<Longhands, String> {
    let mut map = Longhands::new();
    for (name, value) in css.as_object().ok_or("not an object")? {
        let value = value.as_str().ok_or("not a string")?;
        for declaration in
            parse_declaration(name, value).map_err(|e| format!("{name}: {value}: {e}"))?
        {
            map.insert(declaration.property().css_name(), rounded(&declaration));
        }
    }
    Ok(map)
}

fn actual(ops: &[Op]) -> Longhands {
    resolve_ops(ops, false)
        .iter()
        .map(|d| (d.property().css_name(), rounded(d)))
        .collect()
}

/// The ops the classes give the element and its children, with every
/// variant applying.
fn ops(classes: &[&str], theme: &Theme) -> Result<ClassOps, String> {
    let mut parsed = Vec::new();
    for class in classes {
        let utility = utilities::parse(class, theme).map_err(|e| e.to_string())?;
        parsed.push(((*class).to_owned(), utility));
    }
    let mut sorted: Vec<_> = parsed.iter().collect();
    sorted.sort_by(|a, b| utilities::compare((&a.0, &a.1.sort), (&b.0, &b.1.sort)));
    let (mut own, mut children) = (Vec::new(), Vec::new());
    for (_, utility) in sorted {
        for (target, effect) in &utility.effects {
            let op = Op::Effect(effect.clone());
            match target {
                Target::Element => own.push(op),
                Target::Children => children.push(op),
            }
        }
    }
    Ok((own, children, parsed))
}

#[test]
fn every_class_matches_tailwind() {
    let fixture = fixture();
    let theme = Theme::new();
    assert_eq!(
        fixture["tailwindcss"].as_str(),
        Some(crate::TAILWIND_VERSION)
    );
    let entries = fixture["entries"].as_array().unwrap();
    assert!(entries.len() > 7000, "{}", entries.len());
    let mut failures = Vec::new();
    let mut compared = 0;
    for entry in entries {
        let classes_text = entry["classes"].as_str().unwrap();
        let classes: Vec<&str> = classes_text.split(' ').collect();
        let (own, children, parsed) = match ops(&classes, &theme) {
            Ok(result) => result,
            Err(e) => {
                failures.push(format!("{classes_text}: {e}"));
                continue;
            }
        };
        for (target, got) in [("self", actual(&own)), ("children", actual(&children))] {
            match expected(&entry[target]) {
                Ok(want) if want == got => compared += want.len(),
                Ok(want) => failures.push(format!(
                    "{classes_text} ({target}):\n  want {want:?}\n  got  {got:?}"
                )),
                Err(e) => failures.push(format!("{classes_text} ({target}): fixture: {e}")),
            }
        }
        for (class, utility) in &parsed {
            let want = &entry["sort"][class.as_str()];
            let order: Vec<&str> = want["order"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect();
            let count = want["count"].as_u64().unwrap();
            let variants: Vec<&str> = want["variants"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect();
            let bits = variants.iter().fold(0u64, |bits, v| {
                let bit = crate::generated::VARIANT_ORDER
                    .iter()
                    .find(|(n, _)| n == v)
                    .map_or(63, |(_, b)| *b);
                bits | 1 << bit
            });
            let got = &utility.sort;
            if got.names() != order || u64::from(got.count) != count || got.variants != bits {
                failures.push(format!(
                    "{class} sort: want {order:?} #{count} {variants:?}, got {:?} #{} {:#b}",
                    got.names(),
                    got.count,
                    got.variants
                ));
            }
        }
    }
    assert!(compared > 12_000, "only {compared} declarations compared");
    let shown: Vec<_> = failures.iter().take(60).collect();
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        shown
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn unsupported_classes_fail_loudly() {
    let fixture = fixture();
    let theme = Theme::new();
    let unsupported = fixture["unsupported"].as_array().unwrap();
    assert!(unsupported.len() > 40);
    for class in unsupported {
        let class = class.as_str().unwrap();
        match utilities::parse(class, &theme) {
            Ok(_) => panic!("{class} parsed"),
            Err(e) => {
                assert_eq!(
                    e.code(),
                    otf_typeset_tree::ErrorCode::Unsupported,
                    "{class}: {e}"
                );
                assert!(
                    e.message().contains(class) || e.message().contains("variant"),
                    "{class}: {e}"
                );
                // Every refused Tailwind class is a known gap, with a hint.
                assert_eq!(e.subject(), Some(class), "{class}");
                assert!(e.hint().is_some(), "{class} has no hint: {e}");
            }
        }
    }
}

/// No gap covers a class that works: the reference would list it as
/// refused. Checked against every class the fixture compares.
#[test]
fn gaps_cover_no_supported_class() {
    use otf_typeset_tree::gaps::GapKind;
    let fixture = fixture();
    let mut wrong = Vec::new();
    for entry in fixture["entries"].as_array().unwrap() {
        for class in entry["classes"].as_str().unwrap().split(' ') {
            let utility = class.rsplit(':').next().unwrap_or(class);
            for gap in crate::gaps::GAPS
                .iter()
                .filter(|g| g.kind == GapKind::Class)
            {
                if gap.covers(utility) {
                    wrong.push(format!("{class}: {:?}", gap.patterns));
                }
            }
        }
    }
    wrong.sort();
    wrong.dedup();
    assert!(
        wrong.is_empty(),
        "{} supported classes in gaps:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn rounding() {
    assert_eq!(rounded(&Declaration::Opacity(0.500_000_1)), "Opacity(0.5)");
    assert_eq!(rounded(&Declaration::Rotate(-0.000_01)), "Rotate(0)");
}
