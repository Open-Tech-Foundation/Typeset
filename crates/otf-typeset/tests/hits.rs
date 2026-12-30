//! The element at a point against Chrome: `document.elementFromPoint` on a
//! grid over every golden document and one made for the purpose. The rules
//! one at a time are in otf-treeframe-paint's tests.
// Written with Tailwind classes, as the goldens are.
#![cfg(feature = "tailwind")]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_treeframe_layout::{LayoutOptions, Page, layout, node_paths};
use otf_treeframe_nodes::{Error, ImageSource};
use otf_treeframe_paint::element_at;
use otf_treeframe_style::{Media, compute};
use otf_typeset::{Base, ColorScheme, Theme, Tree};

mod documents;

use documents::*;

/// What pointers can get wrong, in one page of `style` objects.
const POINTERS: &str = r##"{"type": "div", "style": {"position": "relative", "height": 720, "fontSize": 16, "lineHeight": "24px"}, "children": [
  {"type": "div", "style": {"position": "absolute", "left": 10, "top": 10, "width": 100, "height": 60, "zIndex": 2, "backgroundColor": "tomato"}},
  {"type": "div", "style": {"position": "absolute", "left": 60, "top": 30, "width": 100, "height": 60, "zIndex": 1, "backgroundColor": "gold"}, "children": [
    {"type": "div", "style": {"position": "absolute", "left": -20, "top": 20, "width": 60, "height": 50, "zIndex": 9, "backgroundColor": "teal"}},
    {"type": "div", "style": {"position": "absolute", "left": 60, "top": 10, "width": 60, "height": 60, "zIndex": -1, "backgroundColor": "navy"}}]},
  {"type": "div", "style": {"position": "absolute", "left": 200, "top": 10, "width": 120, "height": 80, "borderRadius": 30, "border": "6px solid gray", "overflow": "hidden"}, "children": [
    {"type": "div", "style": {"marginLeft": 60, "marginTop": -10, "width": 200, "height": 200, "backgroundColor": "pink"}}]},
  {"type": "div", "style": {"position": "absolute", "left": 340, "top": 10}, "children": [
    {"type": "div", "style": {"width": 80, "height": 40, "overflow": "hidden", "backgroundColor": "silver"}, "children": [
      {"type": "div", "style": {"position": "absolute", "left": 40, "top": 20, "width": 80, "height": 60, "backgroundColor": "olive"}},
      {"type": "div", "style": {"position": "relative", "left": 10, "width": 30, "height": 90, "backgroundColor": "lime"}}]}]},
  {"type": "div", "style": {"position": "absolute", "left": 500, "top": 20, "width": 80, "height": 60, "rotate": "30deg", "backgroundColor": "coral"}, "children": [
    {"type": "div", "style": {"width": 40, "height": 30, "scale": "1.5", "rotate": "20deg", "backgroundColor": "black"}}]},
  {"type": "div", "style": {"position": "absolute", "left": 20, "top": 130, "width": 60, "height": 60, "borderRadius": "50%", "backgroundColor": "red"}},
  {"type": "div", "style": {"position": "absolute", "left": 50, "top": 130, "width": 60, "height": 60, "opacity": 0}},
  {"type": "img", "src": "avatar.png", "style": {"position": "absolute", "left": 130, "top": 130, "width": 60, "height": 60, "objectFit": "contain", "borderRadius": 20}},
  {"type": "svg", "viewBox": "0 0 10 10", "style": {"position": "absolute", "left": 210, "top": 130, "width": 60, "height": 60}, "children": [
    {"type": "circle", "cx": 5, "cy": 5, "r": 2}]},
  {"type": "div", "style": {"position": "absolute", "left": 290, "top": 130, "width": 60, "height": 20, "whiteSpace": "nowrap"}, "children": [
    {"type": "#text", "text": "Text that leaves its box"}]},
  {"type": "p", "style": {"position": "absolute", "left": 20, "top": 210, "width": 260, "margin": 0}, "children": [
    {"type": "#text", "text": "Words with a "},
    {"type": "a", "href": "https://example.org", "style": {"padding": "4px 10px", "backgroundColor": "yellow", "borderRadius": 12}, "children": [
      {"type": "#text", "text": "link that is padded and "}, {"type": "b", "children": [{"type": "#text", "text": "wraps"}]}]},
    {"type": "#text", "text": " then "},
    {"type": "span", "style": {"padding": "0 12px"}, "children": [{"type": "#text", "text": "a bare span"}]},
    {"type": "#text", "text": ", x"}, {"type": "span", "style": {"fontSize": 12, "verticalAlign": "super"}, "children": [{"type": "#text", "text": "two"}]},
    {"type": "#text", "text": " and "},
    {"type": "span", "style": {"opacity": 0.5}, "children": [{"type": "#text", "text": "faded "},
      {"type": "span", "style": {"display": "inline-block", "width": 40, "height": 20, "backgroundColor": "blue"}}]}]},
  {"type": "ul", "style": {"position": "absolute", "left": 300, "top": 210, "width": 120, "margin": 0}, "children": [
    {"type": "li", "children": [{"type": "#text", "text": "One"}]},
    {"type": "li", "children": [{"type": "#text", "text": "Two"}]}]},
  {"type": "div", "style": {"position": "absolute", "left": 450, "top": 210, "width": 170, "display": "flex", "gap": 10, "padding": 10, "backgroundColor": "lavender"}, "children": [
    {"type": "#text", "text": "Loose"},
    {"type": "div", "style": {"zIndex": 1, "marginRight": -20, "width": 50, "height": 40, "backgroundColor": "plum"}},
    {"type": "div", "style": {"flexGrow": 1, "backgroundColor": "peru"}}]},
  {"type": "table", "style": {"position": "absolute", "left": 20, "top": 360, "borderSpacing": 8, "border": "2px solid black"}, "children": [
    {"type": "caption", "children": [{"type": "#text", "text": "Apart"}]},
    {"type": "tbody", "children": [
      {"type": "tr", "children": [
        {"type": "td", "rowSpan": 2, "style": {"width": 60, "height": 70}, "children": [{"type": "#text", "text": "Tall"}]},
        {"type": "td", "style": {"width": 60}, "children": [{"type": "#text", "text": "A"}]}]},
      {"type": "tr", "style": {"backgroundColor": "beige"}, "children": [
        {"type": "td", "children": [{"type": "#text", "text": "B"}]}]}]}]},
  {"type": "table", "style": {"position": "absolute", "left": 250, "top": 360, "borderCollapse": "collapse"}, "children": [
    {"type": "tr", "children": [
      {"type": "td", "style": {"width": 60, "height": 40, "border": "6px solid gray"}, "children": [{"type": "#text", "text": "C"}]},
      {"type": "td", "style": {"width": 60, "border": "6px solid gray"}, "children": [{"type": "span", "children": [{"type": "#text", "text": "D"}]}]}]}]},
  {"type": "div", "style": {"position": "absolute", "left": 450, "top": 360, "width": 150, "height": 100, "display": "grid", "gridTemplateColumns": "repeat(2, minmax(0, 1fr))", "gap": 10, "scale": "-1 1"}, "children": [
    {"type": "div", "style": {"backgroundColor": "tan"}},
    {"type": "div", "style": {"borderRadius": "0 40px 0 0", "backgroundColor": "tan"}, "children": [
      {"type": "div", "style": {"height": 20, "marginTop": -10}}]}]}
]}"##;

fn all() -> Vec<(&'static str, String, f32, f32, Look)> {
    let mut all = cases();
    let own = (Base::Browser, ColorScheme::Light);
    all.push(("pointers", POINTERS.to_owned(), 640.0, 720.0, own));
    all
}

fn lay(json: &str, width: f32, height: f32, look: Look) -> (Tree, Page) {
    let tree = Tree::from_json(json.as_bytes()).unwrap();
    let mut media = Media::new(width, height);
    media.color_scheme = look.1;
    let styles = compute(&tree, &Theme::new(), look.0, media).unwrap();
    let resources = resources();
    let size = |_: usize, src: &ImageSource| match src {
        ImageSource::Key(k) if k == "avatar.png" => Ok((96.0, 64.0)),
        ImageSource::Key(k) if k == "stamp.png" => Ok((48.0, 48.0)),
        _ => Err(Error::invalid("no such image")),
    };
    let mut options = LayoutOptions::new(width, height);
    options.image_size = &size;
    let page = layout(&tree, &styles, &resources.fonts, &options).unwrap();
    (tree, page)
}

/// Writes each document as JSON for `scripts/chrome/render.mjs --hits`.
#[test]
fn hit_documents() {
    const DIR: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/hit-documents");
    let _ = std::fs::remove_dir_all(DIR);
    std::fs::create_dir_all(DIR).unwrap();
    let images = html_images();
    for (name, json, width, height, look) in all() {
        let document = html_document(&json, width, height, look, &images);
        std::fs::write(format!("{DIR}/{name}.json"), document.to_string()).unwrap();
    }
}

/// Compares one document; gives the points where Chrome has another element.
fn compare(
    dir: &std::path::Path,
    (name, json, width, height, look): (&str, String, f32, f32, Look),
) -> Vec<String> {
    let mut wrong = Vec::new();
    let path = dir.join(format!("{name}.json"));
    let chrome: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let step = chrome["step"].as_f64().unwrap() as f32;
    let found = chrome["found"].as_array().unwrap();
    let (tree, page) = lay(&json, width, height, look);
    let paths = node_paths(&tree);
    let at = |x: f32, y: f32| element_at(&page.styles, &page.root, &paths, x, y);
    let columns = ((width - step / 2.0) / step).ceil() as usize;
    let (mut elements, mut off) = (std::collections::BTreeSet::new(), 0);
    for (i, theirs) in found.iter().enumerate() {
        let x = step / 2.0 + (i % columns) as f32 * step;
        let y = step / 2.0 + (i / columns) as f32 * step;
        assert!(x < width && y < height, "{name}: the grid is another");
        let theirs = usize::try_from(theirs.as_i64().unwrap()).ok();
        elements.insert(theirs);
        let ours = at(x, y).map(|h| h.node);
        let near = || {
            let around = [-2.0, -1.0, 0.0, 1.0, 2.0];
            around.iter().any(|dx| {
                around
                    .iter()
                    .any(|dy| at(x + dx, y + dy).map(|h| h.node) == theirs)
            })
        };
        if ours != theirs && !near() {
            off += 1;
            let say = |n: Option<usize>| n.map_or("none".to_owned(), |n| paths[n].to_string());
            wrong.push(format!(
                "{name} ({x}, {y}): {} but Chrome has {}",
                say(ours),
                say(theirs)
            ));
        }
    }
    println!(
        "{name}: {} points, {} elements, {off} off",
        found.len(),
        elements.len()
    );
    wrong
}

/// Chrome's `elementFromPoint` against [`element_at`], when
/// `scripts/chrome-check.sh` has asked it. A point counts if the two agree
/// within two pixels of it: text is placed by another engine, and Chrome
/// rounds boxes to whole pixels here, turned ones and round corners too.
#[test]
fn chrome_finds_the_same_elements() {
    let Some(dir) = std::env::var_os("OTF_CHROME_HITS") else {
        return;
    };
    let dir = std::path::Path::new(&dir);
    let wrong: Vec<String> = std::thread::scope(|scope| {
        let threads: Vec<_> = all()
            .into_iter()
            .map(|document| scope.spawn(move || compare(dir, document)))
            .collect();
        threads
            .into_iter()
            .flat_map(|t| t.join().unwrap())
            .collect()
    });
    assert!(
        wrong.is_empty(),
        "{} off:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
