//! What the fuzz targets share: a mutator that edits JSON as a tree, so that
//! most inputs get past the reader, and a count of how far inputs get.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use serde_json::{Map, Value, json};

/// How many inputs there were, how many were read, laid out and rendered, and
/// how many had an element found at a point.
/// Written to the file `OTF_FUZZ_SHARE` names, which scripts/fuzz.sh reads:
/// a target whose inputs mostly stop at the reader tests nothing behind it.
pub struct Share([AtomicU64; 5]);

/// How far an input got.
#[derive(Clone, Copy)]
pub enum Stage {
    Read = 1,
    LaidOut = 2,
    Rendered = 3,
    Hit = 4,
}

impl Share {
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Self([const { AtomicU64::new(0) }; 5])
    }

    /// Counts an input, before anything is done with it.
    pub fn input(&self) {
        let n = self.0[0].fetch_add(1, Relaxed);
        if n % 16 == 15 {
            static FILE: OnceLock<Option<std::ffi::OsString>> = OnceLock::new();
            if let Some(file) = FILE.get_or_init(|| std::env::var_os("OTF_FUZZ_SHARE")) {
                let [all, read, laid, rendered, hit] =
                    [0, 1, 2, 3, 4].map(|i| self.0[i].load(Relaxed));
                let _ = std::fs::write(
                    file,
                    format!("{} {read} {laid} {rendered} {hit}\n", all - 1),
                );
            }
        }
    }

    /// Counts the current input as having got to `stage`.
    pub fn reached(&self, stage: Stage) {
        self.0[stage as usize].fetch_add(1, Relaxed);
    }
}

/// A small generator: the mutation must depend on the seed alone.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n.max(1) as u64) as usize
    }

    fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len())]
    }
}

/// Edits `data` as a tree: classes, `style` properties, attributes, text and
/// whole subtrees. `good` says whether an input gets as far as the target
/// wants; one in eight is let through whatever it says, and some are cut and
/// spliced as bytes, so the error paths and the reader stay covered.
pub fn mutate(
    data: &mut [u8],
    size: usize,
    max_size: usize,
    seed: u32,
    raw_in: usize,
    good: fn(&[u8]) -> bool,
) -> usize {
    let mut rng = Rng(u64::from(seed));
    if rng.below(raw_in) == 0 {
        return libfuzzer_sys::fuzzer_mutate(data, size, max_size);
    }
    let any = rng.below(8) == 0;
    let start = serde_json::from_slice::<Value>(&data[..size])
        .ok()
        .filter(|v| v.is_object() && (any || good(&data[..size])));
    for _ in 0..6 {
        let mut tree = start.clone().unwrap_or_else(
            || json!({"type": "div", "children": [snippet(&mut rng), snippet(&mut rng)]}),
        );
        for _ in 0..=rng.below(3) {
            edit(&mut tree, &mut rng);
        }
        let Ok(bytes) = serde_json::to_vec(&tree) else {
            continue;
        };
        if bytes.len() <= max_size.min(data.len()) && (any || good(&bytes)) {
            data[..bytes.len()].copy_from_slice(&bytes);
            return bytes.len();
        }
    }
    // Nothing that works from here: something small that does.
    let bytes = serde_json::to_vec(&snippet(&mut rng)).unwrap_or_default();
    if bytes.len() <= max_size.min(data.len()) {
        data[..bytes.len()].copy_from_slice(&bytes);
        return bytes.len();
    }
    libfuzzer_sys::fuzzer_mutate(data, size, max_size)
}

/// Every class docs/supported.json lists, with a few values for each that
/// takes one.
fn classes() -> Vec<String> {
    let reference: Value = serde_json::from_str(include_str!("../../docs/supported.json"))
        .expect("the generated reference is JSON");
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let strings = |v: &Value| -> Vec<String> {
        let items = list(v).into_iter();
        items
            .filter_map(|s| s.as_str().map(str::to_owned))
            .collect()
    };
    let mut out = strings(&json!(ARBITRARY));
    for group in list(&reference["classes"]) {
        out.extend(strings(&group["classes"]));
        for utility in list(&group["utilities"]) {
            let root = utility["root"].as_str().unwrap_or_default();
            if utility["bare"] == true {
                out.push(root.to_owned());
            }
            if utility["negative"] == true {
                out.extend(["1", "20"].map(|v| format!("-{root}-{v}")));
            }
            let mut values = strings(&utility["keywords"]);
            for kind in strings(&utility["kinds"]) {
                let samples: &[&str] = match kind.as_str() {
                    "spacing" => &["0", "0.5", "4", "96", "px"],
                    "integer" => &["0", "1", "7", "90"],
                    "fraction" => &["1/2", "2/3"],
                    "color" => &["red-500", "amber-200", "white", "current"],
                    "opacity" => &["red-500/50", "black/0"],
                    _ => &[],
                };
                values.extend(samples.iter().map(|s| (*s).to_owned()));
            }
            out.extend(values.into_iter().map(|v| format!("{root}-{v}")));
        }
    }
    out
}

/// Classes with arbitrary values, and ones that only do something together.
const ARBITRARY: &[&str] = &[
    "w-[calc(100%-2rem)] max-w-[min(100%,40rem)]",
    "text-[clamp(24px,5vw,48px)] leading-[calc(1em+4px)]",
    "-mt-[calc(1rem+2px)] p-[max(1rem,5%)]",
    "grid grid-cols-[minmax(0,calc(50%-1rem))_1fr] gap-[calc(1rem/2)]",
    "bg-linear-to-br from-red-500 via-amber-500/50 to-transparent",
    "bg-linear-[25deg,red_5%,yellow_60%,lime_90%,teal]",
    "bg-radial-[at_50%_75%,red_10%,blue]",
    "bg-conic from-red-500 via-amber-500 to-red-500",
    "bg-conic-[from_45deg_at_25%_top,red,blue_50%]",
    "bg-[url(a)] bg-size-[10px,cover] bg-position-[1px_2px,right]",
    "bg-linear-to-r from-red-500 to-blue-500 bg-clip-text text-transparent",
    "mask-[url(a)] mask-size-[9px]",
    "mask-t-from-50% mask-radial-from-20%",
    "shadow-[0_4px_9px_#0008] shadow-red-500/50",
    "ring-2 ring-offset-4 ring-blue-500",
    "rounded-[3px_50%] border-[7px] border-dashed",
];

/// A class or a few. They are picked by their first word, so `bg-red-50` is no
/// likelier than `caption-bottom`.
fn class(rng: &mut Rng) -> String {
    static GROUPS: OnceLock<Vec<Vec<String>>> = OnceLock::new();
    let groups = GROUPS.get_or_init(|| {
        let mut groups = std::collections::BTreeMap::<String, Vec<String>>::new();
        for class in classes() {
            let word = class.trim_start_matches('-').split(['-', ' ', '[']).next();
            let word = word.unwrap_or("").to_owned();
            groups.entry(word).or_default().push(class);
        }
        assert!(groups.len() > 50, "the reference's form changed");
        groups.into_values().collect()
    });
    if groups.is_empty() {
        return String::new();
    }
    let group = rng.below(groups.len());
    let class = rng.pick(&groups[group]).clone();
    match rng.below(12) {
        0 => format!("dark:{class}"),
        1 => format!("rtl:{class}"),
        2 => format!("sm:{class}"),
        _ => class,
    }
}

/// `style` properties and values for them.
const STYLES: &[(&str, &[&str])] = &[
    (
        "display",
        &["flex", "grid", "block", "inline", "inline-block", "none"],
    ),
    ("position", &["relative", "absolute", "fixed", "static"]),
    (
        "width",
        &[
            "calc(100% - 9px)",
            "min(50%, 3em + 2vw)",
            "50%",
            "0",
            "120px",
            "auto",
            "1e6px",
        ],
    ),
    (
        "height",
        &["max(9%, 1px * 7)", "50%", "0", "30px", "auto", "900px"],
    ),
    (
        "margin",
        &["calc(-1 * (3px + 5%))", "-20px", "auto", "8px 0", "50%"],
    ),
    ("padding", &["8px", "5% 1em", "0"]),
    (
        "border",
        &["3px double red", "1px dashed", "0", "40px solid #0008"],
    ),
    ("borderRadius", &["calc(90% - 9px)", "8px", "50%", "0"]),
    ("boxDecorationBreak", &["clone", "slice"]),
    (
        "fontSize",
        &["clamp(1px, 5vw + 1em, 60px)", "8px", "2em", "0", "60px"],
    ),
    ("lineHeight", &["1", "normal", "0", "40px"]),
    ("letterSpacing", &["0.1em", "-3px"]),
    (
        "textTransform",
        &["uppercase", "lowercase", "capitalize", "none"],
    ),
    ("textDecoration", &["underline wavy red", "line-through"]),
    ("textAlign", &["justify", "right", "center"]),
    ("textAlignLast", &["justify", "end", "auto"]),
    ("wordSpacing", &["1em", "-9px", "normal"]),
    (
        "whiteSpace",
        &[
            "nowrap",
            "pre-wrap",
            "pre",
            "break-spaces",
            "pre-line",
            "normal",
        ],
    ),
    ("wordBreak", &["break-all", "keep-all", "normal"]),
    ("overflowWrap", &["break-word", "normal"]),
    ("verticalAlign", &["middle", "super", "-4px"]),
    (
        "mixBlendMode",
        &["multiply", "color-dodge", "luminosity", "normal"],
    ),
    ("backgroundBlendMode", &["screen, multiply", "hue"]),
    ("isolation", &["isolate", "auto"]),
    (
        "backgroundImage",
        &[
            "linear-gradient(red, transparent)",
            "radial-gradient(circle, blue, lime 40%)",
            "url(a), linear-gradient(in oklch, red, blue)",
            "repeating-linear-gradient(9deg, red 0 3px, blue 3px 7px)",
            "repeating-radial-gradient(circle, red 2px, blue 9px)",
            "conic-gradient(from 1rad at 10% 90%, red, blue 40% 60%, lime)",
        ],
    ),
    ("backgroundSize", &["cover", "contain, 7px", "0.01px 3px"]),
    ("backgroundPosition", &["right 3px bottom", "50% -9px"]),
    (
        "backgroundRepeat",
        &["space round", "no-repeat", "repeat-x"],
    ),
    ("backgroundOrigin", &["content-box", "border-box"]),
    (
        "backgroundClip",
        &["text", "text, content-box", "padding-box"],
    ),
    ("WebkitTextFillColor", &["transparent", "#f008"]),
    (
        "maskImage",
        &[
            "linear-gradient(black, transparent)",
            "radial-gradient(black, transparent)",
            "url(a)",
            "none",
        ],
    ),
    ("maskSize", &["20px", "cover", "50% auto"]),
    ("maskRepeat", &["no-repeat", "space", "round"]),
    ("filter", &["drop-shadow(2px 2px 3px red)", "none"]),
    ("textShadow", &["1px 1px 2px black, 0 0 8px red", "none"]),
    ("boxShadow", &["0 4px 6px #0003", "inset 0 0 9px 2px blue"]),
    ("opacity", &["0.5", "0", "1"]),
    (
        "transform",
        &["rotate(20deg)", "scale(0)", "translate(50%, 9px)"],
    ),
    ("overflow", &["hidden", "visible"]),
    ("zIndex", &["3", "-1", "auto"]),
    ("captionSide", &["bottom", "top"]),
    ("borderCollapse", &["collapse", "separate"]),
    ("tableLayout", &["fixed", "auto"]),
    ("gridTemplateColumns", &["1fr 2fr", "repeat(3, 20px)"]),
    ("justifyContent", &["space-between", "center"]),
    ("alignItems", &["center", "stretch"]),
    ("flex", &["1", "0 0 30px"]),
    ("flexDirection", &["column", "row-reverse"]),
    ("flexWrap", &["wrap", "nowrap"]),
    ("breakBefore", &["page", "avoid", "left"]),
    ("breakInside", &["avoid", "auto"]),
    ("orphans", &["1", "9"]),
];

/// Text the shaper, the breaker and the case mapping treat differently.
const TEXTS: &[&str] = &[
    "The quick brown fox jumps over the lazy dog, twice over.",
    "istanbul ISPARTA ı İ",
    "ΌΣΟΣ ΆΪ ΐ σς",
    "ijsland IJ i\u{301}j\u{301}",
    "į\u{307}\u{301} J\u{307} Ì",
    "straße ŉ ﬁ ǆ",
    "שלום world עולם 123",
    "a\u{ad}b\u{200b}c\u{a0}d\u{2028}e",
    " ",
    "supercalifragilisticexpialidocious",
    "\u{202e}\u{2067}x\u{2069}",
    "👩\u{200d}👩\u{200d}👧 e\u{301}\u{301}\u{301}",
    "a\nb\tc",
];

const ROLES: &[&str] = &[
    "button", "heading", "list", "listitem", "table", "row", "cell", "img", "none", "generic",
    "link", "region",
];

const LANGS: &[&str] = &["en", "tr", "az", "lt", "el", "nl", "he", "de-CH", "zh-Hant"];

/// A part of a document that uses one feature, whole.
fn snippet(rng: &mut Rng) -> Value {
    let t = json!({"type": "#text", "text": *rng.pick(TEXTS)});
    let u = json!({"type": "#text", "text": *rng.pick(TEXTS)});
    match rng.below(12) {
        0 => json!({"type": "p", "children": [t, {"type": "span",
            "className": "px-2 border-2 bg-amber-200 box-decoration-clone", "children": [u]}, t]}),
        1 => {
            json!({"type": "p", "style": {"textTransform": *rng.pick(&["uppercase", "capitalize", "lowercase"])},
            "children": [t, {"type": "span", "lang": *rng.pick(LANGS), "children": [u]}, t]})
        }
        2 => json!({"type": "p", "children": [t, {"type": "span",
            "dir": *rng.pick(&["rtl", "ltr"]), "children": [u]}]}),
        3 => {
            let cell = |spans: (usize, usize), c: &Value| json!({"type": "td", "colSpan": spans.0, "rowSpan": spans.1, "children": [c]});
            let mut span = || (1 + rng.below(3), 1 + rng.below(4));
            let [a, b, c, d] = [span(), span(), span(), span()];
            json!({"type": "table", "children": [
                {"type": "caption", "children": [t]},
                {"type": "thead", "children": [{"type": "tr", "children": [
                    {"type": "th", "scope": "col", "children": [u]}, cell(a, &t)]}]},
                {"type": "tbody", "children": [
                    {"type": "tr", "children": [cell(b, &t), cell(c, &u)]},
                    {"type": "tr", "children": [cell(d, &u)]},
                    {"type": "tr", "children": [{"type": "th", "scope": "row", "children": [t]}]}]}]})
        }
        4 => json!({"type": "div", "className": "relative isolate bg-red-300 p-2", "children": [
            {"type": "div", "className": format!("size-8 bg-blue-500 {}", class(rng)),
             "style": {"mixBlendMode": *rng.pick(&["multiply", "difference", "saturation"])}}]}),
        5 => {
            json!({"type": "div", "className": "size-16 bg-black mask-radial-from-40% mask-b-to-60%"})
        }
        6 => json!({"type": "div", "className": "text-shadow-md drop-shadow-lg", "children": [t]}),
        7 => json!({"type": *rng.pick(&["ul", "ol"]), "children": [
            {"type": "li", "children": [t]},
            {"type": "li", "children": [u, {"type": "ul", "children": [{"type": "li", "children": [t]}]}]}]}),
        8 => json!({"type": "svg", "viewBox": "0 0 24 24", "alt": "An icon", "children": [
            {"type": "path", "d": "M4 4h16v16z", "fill": "red"},
            {"type": "circle", "cx": 12, "cy": 12, "r": 8, "stroke": "currentColor"}]}),
        9 => json!({"type": "img", "src": "a", "alt": *rng.pick(&["", "A picture"]),
            "className": "w-10 object-cover"}),
        10 => json!({"type": "div", "role": *rng.pick(ROLES), "aria-label": *rng.pick(TEXTS),
            "aria-checked": *rng.pick(&["true", "false", "mixed"]), "children": [t,
            {"type": "span", "role": *rng.pick(ROLES), "aria-hidden": rng.below(2) == 0,
             "children": [u]}, t]}),
        11 => json!({"type": "section", "children": [{"type": "h2", "children": [t]},
            {"type": "p", "children": [{"type": "a", "href": "https://example.org",
             "children": [u]}, {"type": "PageNumber"}, {"type": "PageCount"}]}]}),
        _ => json!({"type": "div", "className": "flex gap-2 flex-wrap", "children": [
            {"type": "div", "children": [t]}, {"type": "div", "children": [u]}]}),
    }
}

/// Every element below `value`, itself included, by JSON pointer.
fn elements(value: &Value, at: String, out: &mut Vec<(String, bool)>) {
    let Some(kind) = value.get("type").and_then(Value::as_str) else {
        return;
    };
    // Whether any snippet may go inside it.
    let flow = matches!(
        kind,
        "div" | "section" | "article" | "td" | "th" | "li" | "main" | "aside" | "blockquote"
    );
    if let Some(children) = value.get("children").and_then(Value::as_array) {
        for (i, child) in children.iter().enumerate() {
            elements(child, format!("{at}/children/{i}"), out);
        }
    }
    out.push((at, flow));
}

/// One change somewhere in the tree.
fn edit(tree: &mut Value, rng: &mut Rng) {
    let mut all = Vec::new();
    elements(tree, String::new(), &mut all);
    if all.is_empty() {
        return;
    }
    let (at, flow) = rng.pick(&all).clone();
    let Some(Value::Object(node)) = tree.pointer_mut(&at) else {
        return;
    };
    let is_text = node.get("type") == Some(&json!("#text"));
    if is_text {
        node.insert("text".into(), json!(*rng.pick(TEXTS)));
        return;
    }
    match rng.below(10) {
        // Classes: one more, or one instead of the rest.
        0..=2 => {
            let old = node.get("className").and_then(Value::as_str).unwrap_or("");
            let new = class(rng);
            let new = if old.len() < 200 && rng.below(4) != 0 {
                format!("{old} {new}")
            } else {
                new
            };
            node.insert("className".into(), json!(new.trim()));
        }
        3 | 4 => {
            let (property, values) = *rng.pick(STYLES);
            let style = node.entry("style").or_insert_with(|| json!({}));
            if let Value::Object(style) = style {
                if style.len() > 6 {
                    *style = Map::new();
                }
                style.insert(property.into(), json!(*rng.pick(values)));
            }
        }
        5 => match node.get("type").and_then(Value::as_str) {
            Some("td" | "th") => {
                let key = *rng.pick(&["colSpan", "rowSpan"]);
                node.insert(key.into(), json!(1 + rng.below(6)));
            }
            Some("img" | "svg") => {
                node.insert("alt".into(), json!(*rng.pick(TEXTS)));
            }
            _ => {
                if rng.below(4) == 0 {
                    node.insert("role".into(), json!(*rng.pick(ROLES)));
                } else if rng.below(3) == 0 {
                    node.insert("dir".into(), json!(*rng.pick(&["rtl", "ltr", "auto"])));
                } else {
                    node.insert("lang".into(), json!(*rng.pick(LANGS)));
                }
            }
        },
        6 | 7 if flow => {
            let children = node.entry("children").or_insert_with(|| json!([]));
            if let Value::Array(children) = children {
                let i = rng.below(children.len() + 1);
                children.insert(i, snippet(rng));
            }
        }
        // Repeat, drop or swap children; these keep tables tables.
        kind => {
            if let Some(Value::Array(children)) = node.get_mut("children") {
                if children.is_empty() {
                    return;
                }
                let i = rng.below(children.len());
                match kind {
                    8 if children.len() < 40 => {
                        let copy = children[i].clone();
                        for _ in 0..=rng.below(6) {
                            children.insert(i, copy.clone());
                        }
                    }
                    9 if children.len() > 1 => {
                        children.remove(i);
                    }
                    _ => {
                        let j = rng.below(children.len());
                        children.swap(i, j);
                    }
                }
            }
        }
    }
}
