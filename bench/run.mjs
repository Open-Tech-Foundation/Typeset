// `tsr bench`: times Typeset and other libraries on the same templates,
// writes bench/results.json, and writes the README's table from it.
//
//   node run.mjs            measure, then write both
//   node run.mjs --readme   write the README's table from results.json
//   node run.mjs --check    fail if the README is not what results.json gives
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { cpus } from "node:os";
import { fileURLToPath } from "node:url";
import { templates, toTypeset } from "./templates.mjs";

const at = (p) => fileURLToPath(new URL(p, import.meta.url));
const RESULTS = at("./results.json");
const README = at("../README.md");
const OUT = at("../target/bench/");
const SECONDS = "1";
const ROUNDS = 3;
const RUNS = {
  card: ["typeset", "takumi", "satori"],
  invoice: ["typeset", "takumi-pdf", "react-pdf"],
  statement: ["typeset", "takumi-pdf", "react-pdf"],
};
const pins = JSON.parse(readFileSync(at("./package.json"), "utf8")).dependencies;
const NAMES = {
  typeset: "Typeset",
  takumi: `Takumi ${pins["@takumi-rs/core"]}`,
  "takumi-pdf": `takumi-pdf ${pins["takumi-pdf"]}`,
  satori: `Satori ${pins.satori} + resvg-js ${pins["@resvg/resvg-js"]}`,
  "react-pdf": `react-pdf ${pins["@react-pdf/renderer"]}`,
};

/// The share of the machine other programs are using.
function busy() {
  const sum = (c) => Object.values(c.times).reduce((a, b) => a + b, 0);
  const read = () => cpus().reduce(([t, i], c) => [t + sum(c), i + c.times.idle], [0, 0]);
  const [t0, i0] = read();
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 2000);
  const [t1, i1] = read();
  return 1 - (i1 - i0) / (t1 - t0);
}

function measure() {
  mkdirSync(OUT, { recursive: true });
  const fonts = [400, 700].map((w) => at(`./node_modules/@fontsource/noto-sans/files/noto-sans-latin-${w}-normal.woff`));
  const runs = [];
  for (const [template, engines] of Object.entries(RUNS)) {
    const json = `${OUT}${template}.json`;
    writeFileSync(json, JSON.stringify(toTypeset(templates[template].tree)));
    for (const engine of engines) runs.push({ template, engine, json, times: [] });
  }
  // Rounds, so that a slow moment does not fall on one library alone.
  for (let round = 0; round < ROUNDS; round += 1) {
    const load = busy();
    if (load > 0.15 && !process.env.BENCH_BUSY) {
      console.error(`Other programs are using ${Math.round(load * 100)}% of this machine: the times would be wrong, and nothing was written.`);
      process.exit(1);
    }
    for (const run of runs) {
      const { template, engine, json } = run;
      const { format } = templates[template];
      run.out = `${OUT}${template}-${engine}.${format}`;
      const [command, args] =
        engine === "typeset"
          ? [at("../target/release/examples/bench"), [json, format, SECONDS, run.out, ...fonts]]
          : [process.execPath, [at("./engine.mjs"), engine, template, SECONDS, run.out]];
      const { times, bytes } = JSON.parse(execFileSync(command, args, { encoding: "utf8", maxBuffer: 1 << 28 }));
      run.times.push(...times);
      run.bytes = bytes;
    }
  }
  const rows = runs.map(({ template, engine, times, bytes, out }) => {
    const { name, format } = templates[template];
    times.sort((a, b) => a - b);
    const info = () => execFileSync("pdfinfo", [out], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
    const pages = format === "pdf" ? Number(/^Pages:\s+(\d+)/m.exec(info())[1]) : 1;
    const row = { template: name, engine: NAMES[engine], ms: Number(times[times.length >> 1].toPrecision(3)), renders: times.length, bytes, pages };
    console.log(JSON.stringify(row));
    return row;
  });
  if (process.env.BENCH_BUSY) {
    console.log("BENCH_BUSY is set: nothing written.");
    process.exit(0);
  }
  const version = /^version = "(.*)"/m.exec(readFileSync(at("../Cargo.toml"), "utf8"))[1];
  const machine = { cpu: cpus()[0].model.trim(), node: process.version, typeset: version, date: new Date().toISOString().slice(0, 10) };
  writeFileSync(RESULTS, `${JSON.stringify({ machine, rows }, null, 2)}\n`);
}

function block({ machine, rows }) {
  const ms = (v) => (v < 10 ? v.toFixed(2) : v < 100 ? v.toFixed(1) : Math.round(v).toLocaleString("en"));
  const lines = ["| Template | Library | Median time | Pages | File |", "| --- | --- | ---: | ---: | ---: |"];
  let last;
  for (const r of rows) {
    const name = r.engine === "Typeset" ? "**Typeset**" : r.engine;
    lines.push(`| ${r.template === last ? "" : r.template} | ${name} | ${ms(r.ms)} ms | ${r.pages} | ${Math.round(r.bytes / 1000).toLocaleString("en")} kB |`);
    last = r.template;
  }
  lines.push("", `Measured ${machine.date} on ${machine.cpu}, Node ${machine.node}.`);
  return lines.join("\n");
}

const mode = process.argv[2];
if (!mode) measure();
const before = readFileSync(README, "utf8");
const marks = /(<!-- bench:start[^>]*-->\n)[\s\S]*?(\n<!-- bench:end -->)/;
if (!marks.test(before)) throw new Error("README.md has no bench markers");
const after = before.replace(marks, (_, a, b) => a + block(JSON.parse(readFileSync(RESULTS, "utf8"))) + b);
if (mode === "--check") {
  if (after !== before) {
    console.error("README.md's speed table is not what bench/results.json gives: run `node bench/run.mjs --readme`");
    process.exit(1);
  }
  console.log("✓ README.md speed table");
} else {
  writeFileSync(README, after);
}
