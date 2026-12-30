//! Typeset's side of `tsr bench` (bench/run.mjs): renders one tree over and
//! over, and prints the times and the output's size as JSON.
//!
//! `bench <tree.json> <png|pdf> <seconds> <out> <font>...`

use std::error::Error;
use std::time::{Duration, Instant};

use otf_typeset::{ImageOptions, PdfOptions, Resources, Tree, render_image, render_pdf};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let mut next = || args.next().ok_or("missing argument");
    let (json, format, seconds, out) = (next()?, next()?, next()?, next()?);
    let json = std::fs::read(json)?;
    let budget = Duration::from_secs_f64(seconds.parse()?);
    let mut resources = Resources::new();
    for font in args {
        resources.add_font(std::fs::read(font)?)?;
    }
    // Reading the JSON counts: the JavaScript libraries are given objects.
    let render = || -> Result<Vec<u8>, otf_typeset::Error> {
        let tree = Tree::from_json(&json)?;
        if format == "png" {
            render_image(&tree, &resources, &ImageOptions::new((1200.0, 630.0)))
        } else {
            render_pdf(&tree, &resources, &PdfOptions::a4())
        }
    };
    // As bench/engine.mjs measures: a warm-up, then at least three renders.
    let start = Instant::now();
    let mut output = render()?;
    while start.elapsed() < budget / 4 {
        output = render()?;
    }
    let mut times = Vec::new();
    let start = Instant::now();
    while times.len() < 3 || start.elapsed() < budget {
        let one = Instant::now();
        output = render()?;
        times.push(one.elapsed().as_secs_f64() * 1000.0);
    }
    std::fs::write(out, &output)?;
    println!("{{\"times\": {times:?}, \"bytes\": {}}}", output.len());
    Ok(())
}
