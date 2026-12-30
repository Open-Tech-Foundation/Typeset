// Where Chrome puts a table's cells, for crates/otf-typeset/tests/
// tables.rs: the cases below, or with --random N as many random ones (a
// wider net to run by hand).
//
//   node scripts/chrome/tables.mjs [--random N [seed]] <out.json>
//
// A case is written short: the table's options, then its rows. Cells are
// apart by spaces, and a cell's parts by commas: `c2` and `r2` for colspan and
// rowspan, `w60` and `w50%` for its width, `n40` and `x90` for min and max
// width, `b4` for a border, `bl4` for one on the left, `p5` for padding, and
// `t20+30` for content: boxes 20 and 30 px wide that may wrap.
//
// Needs Chrome or Chromium (CHROME says where).
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const CASES = [
  // Spanning cells give their columns what they lack.
  ["spare", "w300", "t20 t40 t60"],
  ["between", "w100", "t30+30 t20+60 t10"],
  ["narrow", "w40", "t30+30 t20+60 t10"],
  ["colspan", "w300", "c2,t90 t40", "t20 t40 t10"],
  ["colspan auto", "", "c2,t90 t40", "t20 t40 t10"],
  ["colspan wraps", "w160", "c2,t50+50 t40+40", "t20 t30+10 t10"],
  ["colspan over empty", "w200", "c2,t90 t40", "t0 t0 t10"],
  ["two colspans", "w300", "c2,t120 t20", "t20 c2,t150", "t10 t20 t30"],
  ["colspan of a fixed column", "w300", "c2,t150 t40", "t20,w40 t30 t10"],
  ["colspan of fixed columns", "w300", "c2,t150 t40", "t20,w40 t30,w80 t10"],
  ["colspan with a width", "w300", "c2,w150,t9 t40", "t20 t30 t10"],
  ["colspan of a dropped column", "w200", "t40 c2,w50,t20"],
  ["colspan with a percentage", "w300", "c2,w50%,t9 t40", "t20 t40 t10"],
  // Widths of cells.
  ["fixed", "w300", "w50,t20 t40 t20"],
  ["all fixed", "w300", "w50,t20 w100,t20"],
  ["fixed shrinks", "w100", "w80,t20 w80,t20+20"],
  ["fixed under its content", "w300", "w10,t40 t40"],
  ["fixed in one row", "w300", "w50,t20 t40", "t90 t10"],
  ["percent", "w300", "w50%,t20 t40 t20"],
  ["percent and fixed", "w300", "w50%,t20 w60,t40 t20"],
  ["percent auto", "", "w50%,t20 t40"],
  ["all percent", "w300", "w20%,t20 w30%,t40"],
  ["percent over 100", "w300", "w80%,t20 w60%,t40 t10"],
  ["percent squeezed", "w100", "w90%,t20 t40 t10"],
  ["min and max", "w200", "n80,t20 x40,t30+30 t10"],
  ["padding", "w300", "p5,w50,t20 p2,t40 c1,t10"],
  // Collapsed borders: half in each cell, whatever its neighbours have.
  ["lines", "collapse", "b1,t20 b1,t40", "b1,t30 b1,t10"],
  ["lines in a width", "collapse w200", "b1,t20 b1,t40", "b1,t30 b1,t10"],
  ["wide lines", "collapse", "b6,t20 b6,t40"],
  ["table line", "collapse b6", "b1,t20 b1,t40", "b1,t30 b1,t10"],
  ["one wide cell", "collapse", "b1,t20 b1,t40 b1,t9", "b1,t30 b4,t10 b1,t9", "b1,t5 b1,t6 b1,t7"],
  // With no border on the right at all, Chrome 159 takes the next row's left
  // one for it, so these have one.
  ["uneven left", "collapse", "bl8,t20 br2,t40", "bl2,t30 br2,t10"],
  ["uneven right", "collapse", "t20 br8,t40", "t30 br2,t10"],
  ["uneven rows", "collapse", "bb1,t20 bb5,t40", "bt3,t30 t10"],
  ["lines and spans", "collapse w240", "b1,r2,t20 b1,c2,t40", "b1,t30 b4,t10", "b2,t9 b1,t9 b1,t9"],
  ["lines and widths", "collapse w240", "b2,p3,w50,t20 b2,t40"],
  ["lines right to left", "collapse rtl w200", "bl6,t20 b1,t40", "b1,t30 br4,t10"],
  ["spacing", "s5 b2 w200", "b1,t20 b3,t40", "c2,t100"],
];

const args = process.argv.slice(2);
let cases = CASES;
if (args[0] === "--random") {
  args.shift();
  const count = Number(args.shift());
  let seed = args.length > 1 ? Number(args.shift()) : 1;
  const below = (n) => {
    seed = (seed * 48271) % 2147483647;
    return seed % n;
  };
  const maybe = (n, f) => (below(n) === 0 ? f() : "");
  cases = Array.from({ length: count }, (_, i) => {
    const cols = 2 + below(3);
    const collapse = below(2) === 0;
    const table = [
      collapse ? "collapse" : ["", "s5"][below(2)],
      below(4) ? `w${60 + below(300)}` : "",
      maybe(3, () => `b${below(8)}`),
      maybe(5, () => "rtl"),
    ];
    const rows = Array.from({ length: 1 + below(3) }, () => {
      const cells = [];
      for (let c = 0; c < cols; ) {
        const span = below(4) ? 1 : 1 + below(cols - c);
        cells.push(
          [
            span > 1 ? `c${span}` : "",
            maybe(4, () => `w${[`${below(120)}`, `${1 + below(70)}%`][below(2)]}`),
            maybe(12, () => `n${below(90)}`),
            maybe(12, () => `x${1 + below(90)}`),
            maybe(2, () => `b${["", "", "l", "r", "t", "b"][below(6)]}${below(9)}`),
            maybe(4, () => `p${below(9)}`),
            `t${Array.from({ length: 1 + below(3) }, () => below(60)).join("+")}`,
          ]
            .filter(Boolean)
            .join(","),
        );
        c += span;
      }
      return cells.join(" ");
    });
    return [`random ${i}`, table.filter(Boolean).join(" "), ...rows];
  });
}
const [out] = args;

const SIDES = { l: "left", r: "right", t: "top", b: "bottom" };
const cap = (s) => s[0].toUpperCase() + s.slice(1);
/** A part as `style` properties of the tree. */
function border(part, style) {
  const [, side, width] = part.match(/^b([lrtb]?)(\d+)$/);
  const line = `${width}px solid black`;
  if (side) style[`border${cap(SIDES[side])}`] = line;
  else style.border = line;
}
function cell(text) {
  const node = { type: "td", style: {}, children: [] };
  for (const part of text.split(",")) {
    const value = part.slice(1);
    const size = value.endsWith("%") ? value : Number(value);
    if (part[0] === "c") node.colSpan = Number(value);
    else if (part[0] === "r") node.rowSpan = Number(value);
    else if (part[0] === "w") node.style.width = size;
    else if (part[0] === "n") node.style.minWidth = size;
    else if (part[0] === "x") node.style.maxWidth = size;
    else if (part[0] === "p") node.style.padding = size;
    else if (part[0] === "b") border(part, node.style);
    else if (part[0] === "t")
      node.children = value.split("+").map((width) => ({
        type: "span",
        style: { display: "inline-block", width: Number(width), height: 10 },
      }));
  }
  // The browser's own 1 px would be in every case.
  node.style.padding ??= 0;
  return node;
}
function table(options, rows) {
  const style = { borderSpacing: 0 };
  for (const part of options.split(" ").filter(Boolean)) {
    if (part === "collapse") style.borderCollapse = "collapse";
    else if (part === "rtl") style.direction = "rtl";
    else if (part[0] === "s") style.borderSpacing = Number(part.slice(1));
    else if (part[0] === "w") style.width = Number(part.slice(1));
    else border(part, style);
  }
  const { direction, ...rest } = style;
  return {
    type: "table",
    ...(direction ? { dir: direction } : {}),
    style: rest,
    children: [
      {
        type: "tbody",
        children: rows.map((row) => ({ type: "tr", children: row.split(" ").map(cell) })),
      },
    ],
  };
}

function html(node) {
  const { type, style, children = [], ...attrs } = node;
  const css = Object.entries(style ?? {})
    .map(([k, v]) => {
      const name = k.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
      return `${name}:${typeof v === "number" ? `${v}px` : v}`;
    })
    .join(";");
  const list = Object.entries(attrs).map(([k, v]) => ` ${k}="${v}"`);
  return `<${type}${list.join("")} style="${css}">${children.map(html).join("")}</${type}>`;
}

const trees = cases.map(([, options, ...rows]) => table(options, rows));
const page = `<!DOCTYPE html><style>body{margin:0;font-size:0;line-height:0;width:400px}</style>
${trees.map((t) => `<div>${html(t)}</div>`).join("\n")}
<script>
const out = [...document.querySelectorAll("table")].map((table) => {
  const at = table.getBoundingClientRect();
  const rect = (e) => {
    const r = e.getBoundingClientRect();
    return [r.x - at.x, r.y - at.y, r.width, r.height].map((v) => Math.round(v * 1000) / 1000);
  };
  // Each cell, then its first box: where its content starts.
  const cells = [...table.querySelectorAll("td")].map((td) => [rect(td), rect(td.firstChild).slice(0, 2)].flat());
  return { size: rect(table).slice(2), cells };
});
document.body.innerHTML = "<pre>";
document.body.firstChild.textContent = ["", JSON.stringify(out), ""].join("TAB" + "LES");
</script>`;

const chrome = process.env.CHROME ?? "google-chrome";
const dir = mkdtempSync(join(tmpdir(), "tables-"));
try {
  const file = join(dir, "tables.html");
  writeFileSync(file, page);
  const dom = execFileSync(
    chrome,
    ["--headless=new", "--disable-gpu", "--no-sandbox", "--window-size=1200,1300", "--dump-dom", file],
    { maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "ignore"] },
  ).toString();
  const json = dom.split("TABLES")[1];
  if (!json) throw new Error("the page's script failed");
  const found = JSON.parse(json);
  const lines = cases.map(([name, options, ...rows], i) =>
    JSON.stringify({ name, case: [options, ...rows].join(" / "), tree: trees[i], ...found[i] }),
  );
  writeFileSync(out, `[\n${lines.join(",\n")}\n]\n`);
} finally {
  rmSync(dir, { recursive: true, force: true });
}
