//! Tables against Chrome's own layout of them: where each cell and its
//! content are, for the column widths, spans and collapsed borders
//! `scripts/chrome/tables.mjs` lists and measures.
//!
//! `OTF_CHROME_TABLES=<file>` checks another file it wrote, such as many
//! random tables.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_treeframe_layout::{Fonts, Fragment, LayoutOptions, layout};
use otf_treeframe_style::{Media, compute};
use otf_typeset::{Base, Theme, Tree};

const TABLES: &str = include_str!("fixtures/chrome-tables.json");
const FONT: &[u8] = include_bytes!("fonts/Cantarell-VF.otf");

/// Chrome keeps 1/64 px, and a table adds several.
const NEAR: f32 = 0.1;

/// Every element's box, by its index, relative to the table's.
fn boxes(f: &Fragment, x: f32, y: f32, out: &mut Vec<(usize, [f32; 4])>) {
    let (x, y) = (x + f.rect.x, y + f.rect.y);
    if let Some(node) = f.node {
        out.push((node, [x, y, f.rect.width, f.rect.height]));
    }
    for child in &f.children {
        boxes(child, x, y, out);
    }
}

/// What differs in one table, if anything.
fn differs(case: &serde_json::Value) -> Option<String> {
    let json = format!(
        r#"{{"type": "div", "style": {{"fontSize": 0, "lineHeight": 0, "width": 400}}, "children": [{}]}}"#,
        case["tree"]
    );
    let tree = Tree::from_json(json.as_bytes()).unwrap();
    let media = Media::new(400.0, 1000.0);
    let styles = compute(&tree, &Theme::new(), Base::Browser, media).unwrap();
    let options = LayoutOptions::new(400.0, 1000.0);
    // Of no height, but text needs a font without the bundled ones too.
    let mut fonts = Fonts::new();
    fonts.add(FONT).unwrap();
    let page = layout(&tree, &styles, &fonts, &options).unwrap();
    let mut all = Vec::new();
    boxes(&page.root, 0.0, 0.0, &mut all);
    all.sort_by_key(|(node, _)| *node);
    let numbers = |v: &serde_json::Value| -> Vec<f32> {
        let list = v.as_array().unwrap().iter();
        list.map(|n| n.as_f64().unwrap() as f32).collect()
    };
    // The div, the table, its body, then rows of cells of boxes.
    let table = all.iter().find(|(node, _)| *node == 1).unwrap().1;
    let mut node = 3;
    let mut ours = vec![table[2..].to_vec()];
    let mut theirs = vec![numbers(&case["size"])];
    let mut cells = case["cells"].as_array().unwrap().iter();
    for row in case["tree"]["children"][0]["children"].as_array().unwrap() {
        node += 1;
        for cell in row["children"].as_array().unwrap() {
            let at = |n: usize| all.iter().find(|(node, _)| *node == n).unwrap().1;
            let (own, first) = (at(node), at(node + 1));
            let mut found = own.to_vec();
            found.extend(&first[..2]);
            for i in [0, 4] {
                found[i] -= table[0];
                found[i + 1] -= table[1];
            }
            ours.push(found);
            theirs.push(numbers(cells.next().unwrap()));
            node += 1 + cell["children"].as_array().unwrap().len();
        }
    }
    let same = ours.iter().zip(&theirs).all(|(a, b)| {
        let mut pairs = a.iter().zip(b);
        pairs.all(|(a, b)| (a - b).abs() < NEAR)
    });
    (!same).then(|| {
        format!(
            "{}: {}\n  ours   {ours:?}\n  Chrome {theirs:?}",
            case["name"], case["case"]
        )
    })
}

#[test]
fn cells_are_where_chrome_puts_them() {
    let file = std::env::var("OTF_CHROME_TABLES").map(|f| std::fs::read_to_string(f).unwrap());
    let json = file.as_deref().unwrap_or(TABLES);
    let cases: Vec<serde_json::Value> = serde_json::from_str(json).unwrap();
    let wrong: Vec<String> = cases.iter().filter_map(differs).collect();
    assert!(
        wrong.is_empty(),
        "{} of {} differ:\n{}",
        wrong.len(),
        cases.len(),
        wrong.join("\n")
    );
}
