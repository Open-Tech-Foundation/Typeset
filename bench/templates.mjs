// The templates, once each, for every library: boxes and text with `style`
// objects, using only what all of them lay out (flex rows and columns).

const box = (style, ...children) => ({ style, children });
const text = (style, value) => ({ style, text: value });
const money = (cents) => `$${(cents / 100).toFixed(2)}`;

function card() {
  return box(
    { display: "flex", flexDirection: "column", justifyContent: "space-between", boxSizing: "border-box", width: 1200, height: 630, padding: 64, backgroundColor: "#4f46e5", color: "#ffffff" },
    text({ fontSize: 28 }, "opentechf.org"),
    box(
      { display: "flex", flexDirection: "column" },
      text({ fontSize: 72, fontWeight: 700, lineHeight: 1.1 }, "Documents and images from one tree"),
      text({ fontSize: 32, marginTop: 24, color: "#c7d2fe" }, "Laid out like the web, without a browser."),
    ),
    box(
      { display: "flex", flexDirection: "row" },
      ...["PDF", "SVG", "PNG"].map((t) =>
        text({ fontSize: 24, marginRight: 16, paddingTop: 8, paddingBottom: 8, paddingLeft: 20, paddingRight: 20, borderRadius: 20, backgroundColor: "#6366f1" }, t)),
    ),
  );
}

const COLUMNS = [90, 300, 100, 100];

function row(cells, style) {
  return box(
    { display: "flex", flexDirection: "row", paddingTop: 6, paddingBottom: 6, borderBottomWidth: 1, borderBottomStyle: "solid", borderBottomColor: "#e2e8f0", ...style },
    ...cells.map((cell, i) => text({ width: COLUMNS[i], fontSize: 12, textAlign: i > 1 ? "right" : "left" }, cell)),
  );
}

function table(title, rows) {
  return box(
    { padding: 48, color: "#0f172a" },
    text({ fontSize: 28, fontWeight: 700, marginBottom: 16 }, title),
    row(["Date", "Description", "Amount", "Balance"], { fontWeight: 700, backgroundColor: "#f1f5f9" }),
    ...Array.from({ length: rows }, (_, i) =>
      row([
        `2026-${String(1 + (i % 12)).padStart(2, "0")}-${String(1 + (i % 28)).padStart(2, "0")}`,
        `Card payment, reference ${100000 + i * 37}`,
        money(500 + ((i * 7919) % 90000)),
        money(100000 + ((i * 104729) % 900000)),
      ])),
  );
}

export const templates = {
  card: { name: "Social card, 1200 × 630", format: "png", tree: card() },
  invoice: { name: "Invoice, 1 page", format: "pdf", tree: table("Invoice 2026-001", 20) },
  statement: { name: "Statement, 1,200 rows", format: "pdf", tree: table("Statement of account", 1200) },
};

/// The tree as Typeset's JSON.
export function toTypeset(node) {
  const children = "text" in node ? [{ type: "#text", text: node.text }] : node.children.map(toTypeset);
  return { type: "div", style: node.style, children };
}

/// The tree as React-like elements of `div`s.
export function toElements(node) {
  const children = "text" in node ? node.text : node.children.map(toElements);
  return { type: "div", key: null, props: { style: node.style, children } };
}
