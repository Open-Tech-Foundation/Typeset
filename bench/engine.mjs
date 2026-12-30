// Renders one template with one JavaScript library over and over, and prints
// the times and the output's size as JSON. Run by run.mjs, one process each.
//
// node engine.mjs <engine> <template> <seconds> <out>
import { readFileSync, writeFileSync } from "node:fs";
import { templates, toElements } from "./templates.mjs";

const [engine, template, seconds, out] = process.argv.slice(2);
const { tree } = templates[template];
const weights = [400, 700];
const file = (w) => new URL(`./node_modules/@fontsource/noto-sans/files/noto-sans-latin-${w}-normal.woff`, import.meta.url);
const fonts = weights.map((weight) => ({ name: "Noto Sans", weight, style: "normal", data: readFileSync(file(weight)) }));

// Each gives a function from nothing to the encoded file. Loading fonts and
// converting the template happen once, outside the times.
const engines = {
  async satori() {
    const { default: satori } = await import("satori");
    const { Resvg } = await import("@resvg/resvg-js");
    const element = toElements(tree);
    return async () => {
      const svg = await satori(element, { width: 1200, height: 630, fonts });
      // The text is outlines by now: no font to look for.
      return new Resvg(svg, { font: { loadSystemFonts: false } }).render().asPng();
    };
  },
  async takumi() {
    const { Renderer } = await import("@takumi-rs/core");
    const { fromJsx } = await import("@takumi-rs/helpers/jsx");
    const renderer = new Renderer();
    for (const font of fonts) await renderer.registerFont(font);
    const { node } = await fromJsx(toElements(tree));
    return () => renderer.render(node, { width: 1200, height: 630, format: "png" });
  },
  async "takumi-pdf"() {
    const { render } = await import("takumi-pdf");
    const element = toElements(tree);
    return () => render(element, { size: "a4", margin: 0, fonts });
  },
  async "react-pdf"() {
    const { createElement: h } = await import("react");
    const { Document, Font, Page, Text, View, renderToBuffer } = await import("@react-pdf/renderer");
    Font.register({ family: "Noto Sans", fonts: weights.map((w) => ({ src: file(w).pathname, fontWeight: w })) });
    const convert = (node, key) =>
      "text" in node
        ? h(Text, { key, style: node.style }, node.text)
        : h(View, { key, style: node.style }, node.children.map(convert));
    // Its lengths are points: a page of A4's CSS px keeps the layout the same.
    const size = [(210 / 25.4) * 96, (297 / 25.4) * 96];
    return () => renderToBuffer(h(Document, null, h(Page, { size, style: { fontFamily: "Noto Sans" } }, convert(tree, 0))));
  },
};

const render = await engines[engine]();
const budget = Number(seconds) * 1000;
let start = performance.now();
let output = await render();
while (performance.now() - start < budget / 4) output = await render();
const times = [];
start = performance.now();
while (times.length < 3 || performance.now() - start < budget) {
  const one = performance.now();
  output = await render();
  times.push(performance.now() - one);
}
writeFileSync(out, output);
console.log(JSON.stringify({ times, bytes: output.length }));
