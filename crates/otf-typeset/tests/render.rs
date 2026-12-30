//! `render_image` and `render_scenes` from JSON to encoded images: formats,
//! scale, background, images, limits and errors.
// Written with Tailwind classes; `style`-only trees are tested in every build.
#![cfg(feature = "tailwind")]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_pixels::{EncodeOptions, Format, Image, ImageDescriptor, PixelFormat};
use otf_typeset::{
    Base, Color, ColorScheme, ErrorCode, ImageFormat, ImageOptions, Limit, PageOptions, Resources,
    SvgOptions, Tree, render_image, render_scenes, render_svg,
};

const FONT: &[u8] = include_bytes!("fonts/Cantarell-VF.otf");

fn resources() -> Resources {
    let mut r = Resources::new();
    r.add_font(FONT).unwrap();
    r
}

fn tree(json: &str) -> Tree {
    Tree::from_json(json.as_bytes()).unwrap()
}

fn rgba(tree: &Tree, r: &Resources, options: ImageOptions) -> Vec<u8> {
    render_image(tree, r, &options.format(ImageFormat::Rgba)).unwrap()
}

fn pixel(data: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [data[i], data[i + 1], data[i + 2], data[i + 3]]
}

fn png(w: u32, h: u32, color: [u8; 4]) -> Vec<u8> {
    let px: Vec<u8> = (0..w * h).flat_map(|_| color).collect();
    Image::from_raw(ImageDescriptor::new(w, h, PixelFormat::Rgba8).unwrap(), px)
        .unwrap()
        .output(Format::Png, EncodeOptions::default())
        .bytes()
        .unwrap()
}

const BOXES: &str = r#"{"type": "div", "className": "h-full bg-white p-2", "children": [
    {"type": "div", "className": "h-4 w-4 bg-[#ff0000]"}]}"#;

#[test]
fn boxes_paint_where_layout_put_them() {
    let data = rgba(
        &tree(BOXES),
        &resources(),
        ImageOptions::new((20.0, 20.0)).base(Base::Tailwind),
    );
    assert_eq!(data.len(), 20 * 20 * 4);
    // `p-2` is 8 px; the 16 px box runs off the page's edge.
    assert_eq!(pixel(&data, 20, 5, 5), [255, 255, 255, 255]);
    assert_eq!(pixel(&data, 20, 10, 10), [255, 0, 0, 255]);
    assert_eq!(pixel(&data, 20, 19, 19), [255, 0, 0, 255]);
    assert_eq!(pixel(&data, 20, 10, 5), [255, 255, 255, 255]);
}

#[test]
fn scale_multiplies_the_pixels() {
    let data = rgba(
        &tree(BOXES),
        &resources(),
        ImageOptions::new((20.0, 20.0))
            .base(Base::Tailwind)
            .scale(2.0),
    );
    assert_eq!(data.len(), 40 * 40 * 4);
    // The red box starts at 16 device pixels now.
    assert_eq!(pixel(&data, 40, 20, 20), [255, 0, 0, 255]);
    assert_eq!(pixel(&data, 40, 12, 12), [255, 255, 255, 255]);
    // A fractional size rounds up.
    let data = rgba(
        &tree(BOXES),
        &resources(),
        ImageOptions::new((10.5, 10.0)).base(Base::Tailwind),
    );
    assert_eq!(data.len(), 11 * 10 * 4);
}

#[test]
fn the_background_shows_where_nothing_is_drawn() {
    let empty = tree(r#"{"type": "div"}"#);
    let data = rgba(
        &empty,
        &resources(),
        ImageOptions::new((4.0, 4.0)).base(Base::Tailwind),
    );
    assert_eq!(pixel(&data, 4, 0, 0), [255, 255, 255, 255]);
    let data = rgba(
        &empty,
        &resources(),
        ImageOptions::new((4.0, 4.0))
            .base(Base::Tailwind)
            .background(None),
    );
    assert_eq!(pixel(&data, 4, 0, 0)[3], 0);
    let data = rgba(
        &empty,
        &resources(),
        ImageOptions::new((4.0, 4.0))
            .base(Base::Tailwind)
            .background(Some(Color::from_srgb8(0, 0, 255, 255))),
    );
    assert_eq!(pixel(&data, 4, 2, 2), [0, 0, 255, 255]);
}

#[test]
fn every_format_encodes() {
    let t = tree(BOXES);
    let r = resources();
    let cases: [(ImageFormat, &[u8]); 4] = [
        (ImageFormat::Png, b"\x89PNG"),
        (ImageFormat::Jpeg { quality: 85 }, b"\xFF\xD8\xFF"),
        (ImageFormat::WebP { quality: 80 }, b"RIFF"),
        (ImageFormat::Avif { quality: 60 }, b""),
    ];
    for (format, magic) in cases {
        let bytes = render_image(
            &t,
            &r,
            &ImageOptions::new((20.0, 20.0))
                .base(Base::Tailwind)
                .format(format),
        )
        .unwrap();
        assert!(bytes.starts_with(magic), "{format:?}");
        // Each decodes back to the page's size.
        let image = Image::from_stream(std::io::Cursor::new(bytes)).unwrap();
        let d = image.descriptor().unwrap();
        assert_eq!((d.width, d.height), (20, 20), "{format:?}");
    }
    let options = ImageOptions::new((20.0, 20.0))
        .base(Base::Tailwind)
        .format(ImageFormat::Avif { quality: 60 });
    let bytes = render_image(&t, &r, &options).unwrap();
    assert_eq!(&bytes[4..8], b"ftyp");
}

#[test]
fn a_bad_quality_or_level_is_an_error() {
    let new = || ImageOptions::new((20.0, 20.0)).base(Base::Tailwind);
    let jpeg = ImageFormat::Jpeg { quality: 0 };
    let cases = [
        (new().format(jpeg), "quality"),
        (new().png_compression(10), "PNG compression level 10"),
        (new().png_compression(255), "PNG compression level 255"),
        // Also for a format without one.
        (
            new().format(ImageFormat::Rgba).png_compression(10),
            "PNG compression level 10",
        ),
    ];
    let (t, r) = (tree(BOXES), resources());
    for (options, message) in cases {
        let e = render_image(&t, &r, &options).unwrap_err();
        assert_eq!(e.code(), ErrorCode::Invalid);
        assert!(e.to_string().contains(message), "{e}");
        let found = otf_typeset::validate(&t, &r, &options);
        assert_eq!(found, [otf_typeset::Diagnostic::from(&e)]);
    }
}

#[test]
fn png_levels_change_the_size_and_not_the_pixels() {
    let t = tree(r#"{"type": "div", "className": "h-full bg-radial from-red-500 to-blue-500"}"#);
    let r = resources();
    let new = || ImageOptions::new((400.0, 400.0)).base(Base::Tailwind);
    let pixels = |bytes: &[u8]| {
        let image = Image::from_stream(std::io::Cursor::new(bytes.to_vec())).unwrap();
        image
            .output(
                otf_pixels::Format::Raw,
                otf_pixels::EncodeOptions::default(),
            )
            .bytes()
            .unwrap()
    };
    let default = render_image(&t, &r, &new()).unwrap();
    let expected = pixels(&default);
    let sizes: Vec<usize> = (0..=9)
        .map(|level| {
            let bytes = render_image(&t, &r, &new().png_compression(level)).unwrap();
            assert!(pixels(&bytes) == expected, "level {level}");
            bytes.len()
        })
        .collect();
    // Stored: all the pixels are there.
    assert!(sizes[0] > 400 * 400, "{sizes:?}");
    assert!(sizes[1] < sizes[0], "{sizes:?}");
    assert!(sizes[9] < sizes[1], "{sizes:?}");
    // The default is level 7.
    assert_eq!(default.len(), sizes[7]);
}

#[test]
fn images_by_key_and_by_bytes() {
    let mut r = resources();
    r.add_image("red", png(4, 2, [255, 0, 0, 255]));
    let t = tree(
        r#"{"type": "div", "className": "flex", "children": [
        {"type": "img", "src": "red", "className": "w-[8px]"},
        {"type": "img", "src": "red", "className": "h-[2px]"}]}"#,
    );
    let data = rgba(&t, &r, ImageOptions::new((20.0, 20.0)).base(Base::Tailwind));
    // 4 × 2 scaled to 8 × 4, then the same image at its own ratio.
    assert_eq!(pixel(&data, 20, 2, 2), [255, 0, 0, 255]);
    assert_eq!(pixel(&data, 20, 2, 6), [255, 255, 255, 255]);
    assert_eq!(pixel(&data, 20, 10, 1), [255, 0, 0, 255]);
    let scenes =
        render_scenes(&t, &r, &PageOptions::new((20.0, 20.0)).base(Base::Tailwind)).unwrap();
    assert_eq!(scenes[0].images.len(), 2);
    assert_eq!(scenes[0].images[0].width, 4);
    // Bytes in the tree, from Rust.
    use otf_treeframe_nodes::{Image as ImageNode, ImageSource, Node};
    let node = Node::Image(ImageNode::new(ImageSource::Bytes(png(
        2,
        2,
        [0, 0, 255, 255],
    ))));
    let t = Tree::new(node).unwrap();
    let data = rgba(
        &t,
        &resources(),
        ImageOptions::new((2.0, 2.0)).base(Base::Tailwind),
    );
    assert_eq!(pixel(&data, 2, 1, 1), [0, 0, 255, 255]);
}

#[test]
fn image_errors_name_the_image() {
    let t = tree(r#"{"type": "div", "children": [{"type": "img", "src": "nope"}]}"#);
    let e = render_image(
        &t,
        &resources(),
        &ImageOptions::new((20.0, 20.0)).base(Base::Tailwind),
    )
    .unwrap_err();
    assert_eq!(e.code(), ErrorCode::Invalid);
    assert!(e.to_string().contains("\"nope\""), "{e}");
    let mut r = resources();
    r.add_image("junk", b"not an image".to_vec());
    let t = tree(r#"{"type": "img", "src": "junk"}"#);
    let e = render_image(
        &t,
        &r,
        &ImageOptions::new((20.0, 20.0)).base(Base::Tailwind),
    )
    .unwrap_err();
    assert_eq!(e.code(), ErrorCode::Invalid);
    assert!(e.to_string().contains("\"junk\""), "{e}");
}

#[test]
fn limits_stop_large_images_and_outputs() {
    let mut r = resources();
    r.add_image("big", png(100, 100, [0, 0, 0, 255]));
    let t = tree(r#"{"type": "img", "src": "big"}"#);
    let mut options = ImageOptions::new((20.0, 20.0)).base(Base::Tailwind);
    options.page.max_image_pixels = 9_999;
    let e = render_image(&t, &r, &options).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Limit);
    assert_eq!(e.limit(), Some(Limit::ImagePixels));
    assert!(e.to_string().contains("max_image_pixels"), "{e}");
    let mut options = ImageOptions::new((100.0, 100.0))
        .base(Base::Tailwind)
        .scale(2.0);
    options.max_output_pixels = 39_999;
    let e = render_image(&tree(BOXES), &resources(), &options).unwrap_err();
    assert_eq!(e.limit(), Some(Limit::OutputPixels));
    for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let options = ImageOptions::new((20.0, 20.0))
            .base(Base::Tailwind)
            .scale(bad);
        let e = render_image(&tree(BOXES), &resources(), &options).unwrap_err();
        assert_eq!(e.code(), ErrorCode::Invalid, "scale {bad}");
        let e = render_image(
            &tree(BOXES),
            &resources(),
            &ImageOptions::new((bad, 20.0)).base(Base::Tailwind),
        )
        .unwrap_err();
        assert_eq!(e.code(), ErrorCode::Invalid, "width {bad}");
    }
}

#[test]
fn text_without_fonts_is_an_error_without_the_bundled_ones() {
    let t = tree(r##"{"type": "p", "children": [{"type": "#text", "text": "Hi"}]}"##);
    let mut r = Resources::new();
    r.fonts.set_bundled(false);
    assert!(!r.fonts.bundled());
    let e = render_image(
        &t,
        &r,
        &ImageOptions::new((20.0, 20.0)).base(Base::Tailwind),
    )
    .unwrap_err();
    assert_eq!(e.code(), ErrorCode::Invalid);
    assert!(e.to_string().contains("no fonts"), "{e}");
    #[cfg(not(feature = "bundled-fonts"))]
    {
        // Without the feature there is nothing to turn on.
        r.fonts.set_bundled(true);
        assert!(!r.fonts.bundled());
        assert!(
            render_image(
                &t,
                &Resources::new(),
                &ImageOptions::new((20.0, 20.0)).base(Base::Tailwind)
            )
            .is_err()
        );
    }
}

/// Text in `class` on a 120 × 30 page, as RGBA.
#[cfg(feature = "bundled-fonts")]
fn words(r: &Resources, class: &str, text: &str) -> Vec<u8> {
    let json = format!(
        r##"{{"type": "p", "className": "h-full bg-white text-black text-xl {class}",
        "children": [{{"type": "#text", "text": "{text}"}}]}}"##
    );
    rgba(
        &tree(&json),
        r,
        ImageOptions::new((120.0, 30.0)).base(Base::Tailwind),
    )
}

#[cfg(feature = "bundled-fonts")]
fn inked(data: &[u8]) -> usize {
    data.chunks(4).filter(|p| p[0] < 128).count()
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn the_bundled_font_sets_text_when_no_font_was_added() {
    let r = Resources::new();
    assert!(r.fonts.bundled() && r.fonts.is_empty());
    let data = words(&r, "", "Hi ₹ ✓");
    assert!(inked(&data) > 50, "{}", inked(&data));
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn added_fonts_always_win_over_the_bundled_ones() {
    let mut strict = resources();
    strict.fonts.set_bundled(false);
    let with = resources();
    // Even a font-family naming Noto Sans first gets the added font.
    for class in ["", "font-['Noto_Sans',sans-serif]", "font-mono"] {
        assert_eq!(
            words(&with, class, "Hello"),
            words(&strict, class, "Hello"),
            "{class}"
        );
    }
    // And the bundled fonts' private names cannot be written.
    let json = r##"{"type": "p", "className": "h-full bg-white text-black text-xl",
        "style": {"fontFamily": "\u0000bundled Noto Sans"},
        "children": [{"type": "#text", "text": "Hello"}]}"##;
    if let Ok(t) = Tree::from_json(json.as_bytes()) {
        let options = ImageOptions::new((120.0, 30.0)).base(Base::Tailwind);
        assert_eq!(rgba(&t, &with, options.clone()), rgba(&t, &strict, options));
    }
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn the_bundled_fonts_cover_what_added_fonts_do_not() {
    let mut strict = resources();
    strict.fonts.set_bundled(false);
    let with = resources();
    // The test font has no check mark or rupee sign: the bundled fonts
    // draw them, after the added font.
    let (a, b) = (words(&with, "", "✓₹"), words(&strict, "", "✓₹"));
    assert_ne!(a, b);
    assert!(inked(&a) > 20, "{}", inked(&a));
}

#[test]
fn what_cannot_be_drawn_is_an_error_not_dropped() {
    let t = tree(
        r#"{"type": "div", "children": [{"type": "div", "className": "mask-[url(none.png)] h-4"}]}"#,
    );
    let e = render_image(
        &t,
        &resources(),
        &ImageOptions::new((20.0, 20.0)).base(Base::Tailwind),
    )
    .unwrap_err();
    assert_eq!(e.code(), ErrorCode::Invalid);
    assert!(
        e.to_string()
            .contains("image \"none.png\": no image has this key at div > div[1]"),
        "{e}"
    );
}

/// The pixel at the middle of a 20 px square page.
fn middle(json: &str) -> [u8; 4] {
    let data = rgba(
        &tree(json),
        &resources(),
        ImageOptions::new((20.0, 20.0)).base(Base::Tailwind),
    );
    pixel(&data, 20, 10, 10)
}

#[test]
fn a_blend_stops_at_its_stacking_context() {
    let page = |class: &str, inner: &str| {
        format!(
            r##"{{"type": "div", "className": "h-full bg-[#ff8000]", "children": [
                {{"type": "div", "className": "h-full {class}", "children": [
                    {{"type": "div", "className": "h-full bg-[#808080] mix-blend-multiply {inner}"}}]}}]}}"##
        )
    };
    let blended = [128, 64, 0, 255];
    let alone = [128, 128, 128, 255];
    assert_eq!(middle(&page("", "")), blended);
    // Clips let it through, one or many, the context's own included.
    assert_eq!(middle(&page("overflow-hidden", "")), blended);
    assert_eq!(
        middle(&page("overflow-hidden rounded-sm", "overflow-hidden")),
        blended
    );
    let clipped = page("", "").replacen("bg-[#ff8000]", "bg-[#ff8000] overflow-hidden", 1);
    assert_eq!(middle(&clipped), blended);
    // Everything that makes a stacking context stops it.
    for class in [
        "isolate",
        "relative z-0",
        "rotate-0 translate-x-[0.001px]",
        "opacity-99",
        "drop-shadow-[0_0_0_#fff]",
        "mask-[linear-gradient(#000,#000)]",
    ] {
        let [r, g, b, _] = middle(&page(class, ""));
        for v in [r, g, b] {
            assert!(v.abs_diff(alone[0]) <= 3, "{class}: {r} {g} {b}");
        }
    }
}

#[test]
fn an_inline_element_fades_and_blends_as_one() {
    let span = |class: &str| {
        middle(&format!(
            r##"{{"type": "div", "className": "h-full bg-white text-[40px]/[20px]", "children": [
                {{"type": "span", "className": "bg-black text-black {class}", "children": [
                    {{"type": "#text", "text": "HHH"}}]}}]}}"##
        ))
    };
    assert_eq!(span(""), [0, 0, 0, 255]);
    // Text and background fade together: no darker where they overlap.
    assert_eq!(span("opacity-50"), [128, 128, 128, 255]);
    assert_eq!(span("opacity-0"), [255, 255, 255, 255]);
    // Atomic inlines fade with the element they are in.
    let atom = r##"{"type": "p", "className": "bg-white leading-[0]", "children": [
        {"type": "span", "className": "opacity-50", "children": [
            {"type": "span", "className": "inline-block h-5 w-5 bg-black"}]}]}"##;
    assert_eq!(middle(atom), [128, 128, 128, 255]);
}

#[test]
fn a_backgrounds_blend_stays_in_its_box() {
    let json = r##"{"type": "div", "className": "h-full bg-[#ff0000]", "children": [
        {"type": "div", "className": "h-full bg-[#00ff00] bg-blend-screen",
         "style": {"backgroundImage": "linear-gradient(#0000ff, #0000ff)"}}]}"##;
    assert_eq!(middle(json), [0, 255, 255, 255]);
}

#[test]
fn mask_images_are_checked_like_img() {
    let t = tree(
        r##"{"type": "div", "className": "h-full bg-black mask-[url(half.png)] mask-size-[100%]"}"##,
    );
    let mut r = Resources::new();
    r.add_image("half.png", png(4, 4, [255, 255, 255, 128]));
    let options = || ImageOptions::new((20.0, 20.0)).base(Base::Tailwind);
    let data = rgba(&t, &r, options());
    assert_eq!(pixel(&data, 20, 10, 10)[3], 255, "over a white page");
    assert!(pixel(&data, 20, 10, 10)[0].abs_diff(127) <= 1);
    // One that does not decode is an error too.
    r.add_image("half.png", b"not a picture".to_vec());
    let e = render_image(&t, &r, &options()).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Invalid);
    assert!(e.to_string().contains("half.png"), "{e}");
    // It counts towards the pixel limit.
    r.add_image("half.png", png(4, 4, [0, 0, 0, 255]));
    let mut small = options();
    small.page.max_image_pixels = 15;
    let e = render_image(&t, &r, &small).unwrap_err();
    assert_eq!(e.code(), ErrorCode::Limit);
}

#[test]
fn text_draws_in_its_colour() {
    let t = tree(
        r##"{"type": "div", "className": "h-full bg-black p-1 text-[48px] leading-none text-[#00ff00]",
        "children": [{"type": "#text", "text": "HHH"}]}"##,
    );
    let data = rgba(
        &t,
        &resources(),
        ImageOptions::new((120.0, 60.0)).base(Base::Tailwind),
    );
    let green = (0..120)
        .flat_map(|x| (0..60).map(move |y| (x, y)))
        .filter(|&(x, y)| {
            let [r, g, b, _] = pixel(&data, 120, x, y);
            g > 200 && r < 60 && b < 60
        })
        .count();
    assert!(green > 100, "{green} green pixels");
    // Scenes carry the faces their runs use.
    let scenes = render_scenes(
        &t,
        &resources(),
        &PageOptions::new((120.0, 60.0)).base(Base::Tailwind),
    )
    .unwrap();
    assert_eq!(scenes[0].fonts.len(), 1);
}

#[test]
fn the_same_input_renders_the_same_bytes() {
    let a = render_image(
        &tree(BOXES),
        &resources(),
        &ImageOptions::new((20.0, 20.0)).base(Base::Tailwind),
    )
    .unwrap();
    let b = render_image(
        &tree(BOXES),
        &resources(),
        &ImageOptions::new((20.0, 20.0)).base(Base::Tailwind),
    )
    .unwrap();
    assert_eq!(a, b);
}

#[test]
fn inline_box_backgrounds_cover_padding_not_margin() {
    // An empty <span class="ml-4 px-4 bg-…">: 16 px of margin, then a
    // 32 px red border box (the two paddings), then the page again.
    let json = r#"{"type": "p", "className": "h-full bg-white leading-6", "children": [
        {"type": "span", "className": "ml-4 px-4 bg-[#ff0000]"}]}"#;
    let data = rgba(
        &tree(json),
        &resources(),
        ImageOptions::new((60.0, 24.0)).base(Base::Tailwind),
    );
    assert_eq!(pixel(&data, 60, 8, 12), [255, 255, 255, 255], "margin");
    assert_eq!(pixel(&data, 60, 20, 12), [255, 0, 0, 255], "left padding");
    assert_eq!(pixel(&data, 60, 44, 12), [255, 0, 0, 255], "right padding");
    assert_eq!(
        pixel(&data, 60, 52, 12),
        [255, 255, 255, 255],
        "after the box"
    );
}

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

/// The colour at the centre of a 20 × 20 page.
fn centre(json: &str) -> [u8; 4] {
    let data = rgba(
        &tree(json),
        &resources(),
        ImageOptions::new((20.0, 20.0)).base(Base::Tailwind),
    );
    pixel(&data, 20, 10, 10)
}

fn abs(class: &str, color: &str) -> String {
    format!(r#"{{"type": "div", "className": "absolute inset-0 {class} bg-[{color}]"}}"#)
}

#[test]
fn z_index_orders_overlapping_siblings() {
    let page = |a: &str, b: &str| {
        format!(
            r#"{{"type": "div", "className": "relative h-full", "children": [{}, {}]}}"#,
            abs(a, "#ff0000"),
            abs(b, "#0000ff")
        )
    };
    assert_eq!(centre(&page("", "")), BLUE, "document order");
    assert_eq!(centre(&page("z-10", "")), RED, "z-10 rises");
    assert_eq!(centre(&page("", "-z-10")), RED, "negative sinks");
    assert_eq!(centre(&page("z-20", "z-10")), RED);
}

#[test]
fn z_index_lifts_a_box_out_of_a_parent_without_its_own_context() {
    // The badge's parent is positioned with no z-index, so the badge stacks
    // in the page's context, above the later sibling card.
    let json = format!(
        r#"{{"type": "div", "className": "relative h-full", "children": [
            {{"type": "div", "className": "relative h-full", "children": [{}]}},
            {}]}}"#,
        abs("z-10", "#ff0000"),
        abs("", "#0000ff")
    );
    assert_eq!(centre(&json), RED);
    // With `z-0` the parent is a context: the badge stays inside it,
    // under the later card.
    let contained = json.replacen(
        r#""relative h-full", "children": [{"type": "div", "className": "absolute"#,
        r#""relative z-0 h-full", "children": [{"type": "div", "className": "absolute"#,
        1,
    );
    assert_ne!(contained, json);
    assert_eq!(centre(&contained), BLUE);
}

#[test]
fn negative_z_index_goes_behind_the_nearest_context() {
    // The parent is no context: the child paints under the parent's own
    // background, in the page's context.
    let behind = format!(
        r#"{{"type": "div", "className": "relative h-full bg-[#0000ff]", "children": [{}]}}"#,
        abs("-z-10", "#ff0000")
    );
    assert_eq!(centre(&behind), BLUE);
    // A parent with `z-0` is a context: the child is above its background.
    let above = behind.replace("relative h-full", "relative z-0 h-full");
    assert_eq!(centre(&above), RED);
}

#[test]
fn z_index_applies_to_flex_items() {
    // Two static flex items overlap through a negative margin; z-10 on the
    // first puts it on top, as z-index applies to flex items.
    let page = |z: &str| {
        format!(
            r#"{{"type": "div", "className": "flex h-full", "children": [
                {{"type": "div", "className": "w-full shrink-0 {z} bg-[#ff0000]"}},
                {{"type": "div", "className": "-ml-[20px] w-full shrink-0 bg-[#0000ff]"}}]}}"#
        )
    };
    assert_eq!(centre(&page("")), BLUE);
    assert_eq!(centre(&page("z-10")), RED);
}

#[test]
fn a_lifted_box_keeps_its_containing_blocks_clip() {
    // `relative overflow-hidden` is the absolute child's containing block:
    // the child, lifted into the page's context by z-10, still clips to it.
    let page = |clipper: &str| {
        format!(
            r#"{{"type": "div", "className": "relative h-full bg-white", "children": [
                {{"type": "div", "className": "{clipper} h-2 overflow-hidden", "children": [
                    {{"type": "div", "className": "absolute inset-0 z-10 h-20 bg-[#ff0000]"}}]}}]}}"#
        )
    };
    let data = rgba(
        &tree(&page("relative")),
        &resources(),
        ImageOptions::new((20.0, 20.0)).base(Base::Tailwind),
    );
    assert_eq!(pixel(&data, 20, 10, 4), RED, "inside the clip");
    assert_eq!(pixel(&data, 20, 10, 15), WHITE, "outside it");
    // A static overflow-hidden box is not the containing block, so (as in
    // CSS) it does not clip the absolute child, which fills the page.
    let data = rgba(
        &tree(&page("static")),
        &resources(),
        ImageOptions::new((20.0, 20.0)).base(Base::Tailwind),
    );
    assert_eq!(pixel(&data, 20, 10, 15), RED);
}

const BLACK: [u8; 4] = [0, 0, 0, 255];

#[test]
fn double_borders_draw_their_outer_and_inner_thirds() {
    // border-9: 3 px line, 3 px gap, 3 px line.
    let json = r#"{"type": "div", "className": "h-full bg-white border-[9px] border-double border-black"}"#;
    let data = rgba(
        &tree(json),
        &resources(),
        ImageOptions::new((40.0, 40.0)).base(Base::Tailwind),
    );
    assert_eq!(pixel(&data, 40, 1, 20), BLACK, "outer line");
    assert_eq!(pixel(&data, 40, 4, 20), WHITE, "gap");
    assert_eq!(pixel(&data, 40, 7, 20), BLACK, "inner line");
    assert_eq!(pixel(&data, 40, 20, 4), WHITE, "gap on the top too");
    // A solid side beside double ones stays solid across its width.
    let mixed = r#"{"type": "div", "className": "h-full bg-white border-[9px] border-double border-black", "style": {"borderLeftStyle": "solid"}}"#;
    let data = rgba(
        &tree(mixed),
        &resources(),
        ImageOptions::new((40.0, 40.0)).base(Base::Tailwind),
    );
    assert_eq!(pixel(&data, 40, 4, 20), BLACK, "solid left side");
    assert_eq!(pixel(&data, 40, 20, 4), WHITE, "double top side");
    // Under 3 px, double draws solid, as in Chrome.
    let thin =
        r#"{"type": "div", "className": "h-full bg-white border-2 border-double border-black"}"#;
    let data = rgba(
        &tree(thin),
        &resources(),
        ImageOptions::new((40.0, 40.0)).base(Base::Tailwind),
    );
    assert_eq!(pixel(&data, 40, 1, 20), BLACK);
}

/// Underlined text "Hxxxx" on white at 40 px; the classes go on the <p>.
fn underlined(classes: &str) -> Vec<u8> {
    let json = format!(
        r##"{{"type": "p", "className": "h-full bg-white p-2 text-[40px] leading-none underline {classes}",
            "children": [{{"type": "#text", "text": "Hxxxx"}}]}}"##
    );
    rgba(
        &tree(&json),
        &resources(),
        ImageOptions::new((160.0, 64.0)).base(Base::Tailwind),
    )
}

fn count(data: &[u8], color: [u8; 4]) -> usize {
    data.as_chunks::<4>()
        .0
        .iter()
        .filter(|p| **p == color)
        .count()
}

/// The runs of rows holding `color` in column `x`.
fn bands(data: &[u8], width: u32, x: u32, color: [u8; 4]) -> usize {
    let height = data.len() as u32 / 4 / width;
    let mut bands = 0;
    let mut inside = false;
    for y in 0..height {
        let on = pixel(data, width, x, y) == color;
        if on && !inside {
            bands += 1;
        }
        inside = on;
    }
    bands
}

#[test]
fn decorations_take_their_colour_thickness_and_style() {
    // Black text with a red underline; without decoration-color the
    // underline is the text's colour.
    assert_eq!(count(&underlined(""), RED), 0);
    let red = underlined("decoration-[#ff0000] decoration-4");
    assert!(count(&red, RED) > 100, "{}", count(&red, RED));
    // Thickness 0 draws nothing.
    assert_eq!(
        count(&underlined("decoration-[#ff0000] decoration-0"), RED),
        0
    );
    // Thicker is more red.
    let thin = count(&underlined("decoration-[#ff0000] decoration-2"), RED);
    let thick = count(&red, RED);
    assert!(thick > thin, "{thick} vs {thin}");
    // Double: two bands down one column past the "H".
    let double = underlined("decoration-[#ff0000] decoration-4 decoration-double");
    assert_eq!(bands(&double, 160, 60, RED), 2);
    assert_eq!(bands(&red, 160, 60, RED), 1);
    // Dashed: gaps along the line; wavy and dotted draw too.
    let dashed = underlined("decoration-[#ff0000] decoration-4 decoration-dashed");
    assert!(count(&dashed, RED) < count(&red, RED));
    for style in ["decoration-wavy", "decoration-dotted"] {
        let data = underlined(&format!("decoration-[#ff0000] decoration-4 {style}"));
        assert!(count(&data, RED) > 0, "{style}");
    }
}

#[test]
fn right_to_left_documents_start_on_the_right() {
    // A short line in a wide page: its ink is all on one side.
    let ink = |dir: &str| {
        let json = format!(
            r##"{{"type": "div", "dir": "{dir}", "className": "h-full bg-white p-2 text-black",
                "children": [{{"type": "p", "children": [{{"type": "#text", "text": "Hi"}}]}},
                             {{"type": "div", "className": "w-8 h-2 bg-[#ff0000]"}}]}}"##
        );
        let data = rgba(
            &tree(&json),
            &resources(),
            ImageOptions::new((200.0, 60.0)).base(Base::Tailwind),
        );
        let dark =
            |x0: u32, x1: u32| (x0..x1).any(|x| (0..30).any(|y| pixel(&data, 200, x, y)[0] < 128));
        let red = |x: u32| pixel(&data, 200, x, 36) == RED;
        (dark(0, 100), dark(100, 200), red(20), red(180))
    };
    assert_eq!(ink("ltr"), (true, false, true, false));
    assert_eq!(ink("rtl"), (false, true, false, true));
}

/// A 100 × 50 box with `class`, as RGBA.
fn radial(class: &str) -> Vec<u8> {
    let json = format!(
        r#"{{"type": "div", "className": "h-full bg-white", "children": [
        {{"type": "div", "className": "h-[50px] w-[100px] {class}"}}]}}"#
    );
    rgba(
        &tree(&json),
        &resources(),
        ImageOptions::new((100.0, 50.0)).base(Base::Tailwind),
    )
}

fn near(a: [u8; 4], b: [u8; 4], tolerance: u8) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= tolerance)
}

#[test]
fn radial_gradients_spread_from_the_centre_to_the_farthest_corner() {
    let data = radial("bg-radial from-[#f00] to-[#00f]");
    let at = |x, y| pixel(&data, 100, x, y);
    // Pixel centres sit half a pixel off the gradient's centre.
    assert!(near(at(50, 25), RED, 16), "{:?}", at(50, 25));
    // The farthest corner is where the ending shape passes: blue.
    assert!(near(at(0, 0), BLUE, 12), "{:?}", at(0, 0));
    assert!(near(at(99, 49), BLUE, 12), "{:?}", at(99, 49));
    // An ellipse twice as wide as tall, like the box: half way out along
    // either axis is the same colour.
    assert!(
        near(at(50 + 35, 25), at(50, 25 + 18), 10),
        "{:?} {:?}",
        at(85, 25),
        at(50, 43)
    );
    // Not a circle: 18 px out sideways is nearer red than 18 px down.
    assert!(at(50 + 18, 25)[0] > at(50, 25 + 18)[0] + 20);
}

#[test]
fn radial_gradients_take_shape_size_and_position() {
    // A 20 px circle at the top left: blue beyond it.
    let data = radial("bg-radial-[circle_20px_at_left_top] from-[#f00] to-[#00f]");
    let at = |x, y| pixel(&data, 100, x, y);
    assert!(near(at(0, 0), RED, 12), "{:?}", at(0, 0));
    assert!(near(at(30, 30), BLUE, 0), "{:?}", at(30, 30));
    assert!(near(at(99, 49), BLUE, 0));
    // Edge offsets: the centre 10 px from the right and the bottom.
    let data =
        radial("bg-radial-[circle_closest-side_at_right_10px_bottom_10px] from-[#f00] to-[#00f]");
    let at = |x, y| pixel(&data, 100, x, y);
    assert!(near(at(90, 40), RED, 24), "{:?}", at(90, 40));
    assert!(near(at(70, 40), BLUE, 0), "{:?}", at(70, 40));
}

#[test]
fn radial_gradients_blend_in_oklab_unless_asked_or_all_srgb() {
    let mid = |class: &str| pixel(&radial(class), 100, 50 + 35, 25);
    let oklab = mid("bg-radial from-[#f00] to-[#00f] bg-radial/oklab");
    let srgb = mid("bg-radial/srgb from-[#f00] to-[#00f]");
    // Hex colours only: sRGB by default (CSS Color 4 §13.3).
    assert_eq!(mid("bg-radial-[at_center] from-[#f00] to-[#00f]"), srgb);
    assert_ne!(oklab, srgb);
    // Oklab keeps the middle of red to blue brighter than sRGB's.
    let sum = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    assert!(sum(oklab) > sum(srgb), "{oklab:?} {srgb:?}");
    // A theme colour is oklch(): Oklab.
    assert_ne!(
        mid("bg-radial-[at_center] from-red-500 to-[#00f]"),
        mid("bg-radial/srgb from-red-500 to-[#00f]")
    );
}

#[test]
fn radial_stops_past_the_end_grow_the_circle() {
    let style = |image: &str| {
        let json = format!(
            r#"{{"type": "div", "className": "h-full bg-white", "children": [
            {{"type": "div", "className": "h-[50px] w-[100px]", "style": {{"backgroundImage": "{image}"}}}}]}}"#
        );
        rgba(
            &tree(&json),
            &resources(),
            ImageOptions::new((100.0, 50.0)).base(Base::Tailwind),
        )
    };
    let data = style("radial-gradient(circle 10px at left top, #f00, #00f 200%)");
    // 15 px out is three quarters of the way to blue at 20 px, not blue.
    let p = pixel(&data, 100, 15, 0);
    assert!(p[0] > 40 && p[2] > 150 && p[2] < 250, "{p:?}");
    assert!(near(pixel(&data, 100, 40, 40), BLUE, 0));
    // A zero-size shape paints its last colour.
    let data = style("radial-gradient(0px 0px, #f00, #00f)");
    assert!(near(pixel(&data, 100, 50, 25), BLUE, 0));
}

/// Browsers composite in gamma-encoded sRGB: white at 60 % over black is
/// 153 (linear light would give 203).
#[test]
fn translucent_fills_composite_as_in_browsers() {
    let json = r#"{"type": "div", "className": "h-full bg-black", "children": [
        {"type": "div", "className": "h-full bg-white/60"}]}"#;
    let data = rgba(
        &tree(json),
        &resources(),
        ImageOptions::new((4.0, 4.0)).base(Base::Tailwind),
    );
    assert!(
        near(pixel(&data, 4, 1, 1), [153, 153, 153, 255], 2),
        "{:?}",
        pixel(&data, 4, 1, 1)
    );
}

/// With no background, translucent paint comes out as the straight colour
/// and alpha it was given.
#[test]
fn translucent_fills_keep_their_colour_on_transparent() {
    let json = r##"{"type": "div", "style": {"height": "100%", "backgroundColor": "#ff800080"}}"##;
    let data = rgba(
        &tree(json),
        &resources(),
        ImageOptions::new((4.0, 4.0)).background(None),
    );
    assert!(
        near(pixel(&data, 4, 1, 1), [255, 128, 0, 128], 2),
        "{:?}",
        pixel(&data, 4, 1, 1)
    );
}

#[test]
fn conic_gradients_are_drawn() {
    let json = r#"{"type": "div", "className": "h-full bg-conic from-red-500 to-blue-500"}"#;
    let data = rgba(
        &tree(json),
        &resources(),
        ImageOptions::new((10.0, 10.0)).base(Base::Tailwind),
    );
    // Red just after the top, blue just before it.
    let (after, before) = (pixel(&data, 10, 5, 0), pixel(&data, 10, 4, 0));
    assert!(
        after[0] > after[2] && before[2] > before[0],
        "{after:?} {before:?}"
    );
}

/// Images and SVG take the scheme too, and it leaves the page's own
/// background alone.
#[test]
fn dark_classes_follow_the_colour_scheme() {
    let t = tree(r#"{"type":"div","className":"h-full w-1/2 bg-white dark:bg-black"}"#);
    let options = |s| {
        ImageOptions::new((4.0, 2.0))
            .base(Base::Tailwind)
            .color_scheme(s)
    };
    let light = rgba(&t, &resources(), options(ColorScheme::Light));
    let dark = rgba(&t, &resources(), options(ColorScheme::Dark));
    assert_eq!((light[0], light[12]), (255, 255));
    assert_eq!((dark[0], dark[12]), (0, 255));
    let svg = |s| {
        let options = SvgOptions::new((4.0, 2.0))
            .base(Base::Tailwind)
            .color_scheme(s);
        render_svg(&t, &resources(), &options).unwrap()
    };
    assert_ne!(svg(ColorScheme::Light), svg(ColorScheme::Dark));
}

/// A 20 px box at (10, 10) on a white 40 px page, with `style` added.
fn shadowed(style: &str) -> Vec<u8> {
    let json = format!(
        r##"{{"type": "div", "className": "h-full p-[10px]", "children": [
            {{"type": "div", "style": {{"height": "20px", {style}}}}}]}}"##
    );
    rgba(
        &tree(&json),
        &resources(),
        ImageOptions::new((40.0, 40.0)).base(Base::Tailwind),
    )
}

#[test]
fn shadows_paint_first_on_top_and_only_outside_the_box() {
    // The blue one is wider, and under the red; the box itself is empty.
    let data = shadowed(r##""boxShadow": "0 0 0 2px #f00, 0 0 0 4px #00f""##);
    assert_eq!(pixel(&data, 40, 20, 20), WHITE);
    assert_eq!(pixel(&data, 40, 9, 20), RED);
    assert_eq!(pixel(&data, 40, 7, 20), BLUE);
    assert_eq!(pixel(&data, 40, 5, 20), WHITE);
    // The other way round, the wide one covers the narrow one.
    let data = shadowed(r##""boxShadow": "0 0 0 4px #00f, 0 0 0 2px #f00""##);
    assert_eq!(pixel(&data, 40, 9, 20), BLUE);
    // An offset one shows beside a see-through box, not through it.
    let data = shadowed(r##""boxShadow": "6px 0 0 #f00", "backgroundColor": "#00f0""##);
    assert_eq!(pixel(&data, 40, 32, 20), RED);
    assert_eq!(pixel(&data, 40, 28, 20), WHITE);
    assert_eq!(pixel(&data, 40, 8, 20), WHITE);
}

#[test]
fn shadows_blur_and_follow_the_corners() {
    let data = shadowed(r##""boxShadow": "0 0 8px #000", "backgroundColor": "#fff""##);
    let at = |x| pixel(&data, 40, x, 20)[0];
    assert!(
        at(9) < at(6) && at(6) < at(3),
        "{} {} {}",
        at(9),
        at(6),
        at(3)
    );
    assert_eq!(pixel(&data, 40, 20, 20), WHITE);
    // A round box's ring is round: its corner stays empty.
    let data = shadowed(r##""boxShadow": "0 0 0 3px #f00", "borderRadius": "10px""##);
    assert_eq!(pixel(&data, 40, 8, 20), RED);
    assert_eq!(pixel(&data, 40, 8, 8), WHITE);
    // `currentcolor` when no colour is given, and `em` of the box's own font.
    let data = shadowed(r##""boxShadow": "0 0 0 0.5em", "color": "#00f", "fontSize": "8px""##);
    assert_eq!(pixel(&data, 40, 7, 20), BLUE);
    assert_eq!(pixel(&data, 40, 5, 20), WHITE);
}

#[test]
fn inset_shadows_sit_between_the_background_and_the_border() {
    let data = shadowed(
        r##""boxShadow": "inset 0 0 0 3px #f00", "border": "2px solid #0f0", "backgroundColor": "#00f""##,
    );
    assert_eq!(pixel(&data, 40, 9, 20), WHITE);
    assert_eq!(pixel(&data, 40, 11, 20), [0, 255, 0, 255]);
    assert_eq!(pixel(&data, 40, 13, 20), RED);
    assert_eq!(pixel(&data, 40, 17, 20), BLUE);
    // An offset one falls from one side only.
    let data = shadowed(r##""boxShadow": "inset 4px 0 0 #f00", "backgroundColor": "#00f""##);
    assert_eq!(pixel(&data, 40, 12, 20), RED);
    assert_eq!(pixel(&data, 40, 27, 20), BLUE);
    // So wide that it covers the box.
    let data = shadowed(r##""boxShadow": "inset 0 0 0 30px #f00""##);
    assert_eq!(pixel(&data, 40, 20, 20), RED);
    assert_eq!(pixel(&data, 40, 9, 20), WHITE);
}

#[test]
fn a_style_shadow_replaces_the_classes() {
    let ringed = |style: &str| {
        let json = format!(
            r##"{{"type": "div", "className": "h-full p-[10px]", "children": [
                {{"type": "div", "className": "h-[20px] ring-2 ring-[#f00] inset-ring-2", "style": {{{style}}}}}]}}"##
        );
        rgba(
            &tree(&json),
            &resources(),
            ImageOptions::new((40.0, 40.0)).base(Base::Tailwind),
        )
    };
    assert_eq!(pixel(&ringed(""), 40, 9, 20), RED);
    let data = ringed(r##""boxShadow": "0 0 0 1px #00f""##);
    assert_eq!(pixel(&data, 40, 9, 20), BLUE);
    assert_eq!(pixel(&data, 40, 8, 20), WHITE);
    assert_eq!(pixel(&data, 40, 11, 20), WHITE);
    assert_eq!(pixel(&ringed(r##""boxShadow": "none""##), 40, 9, 20), WHITE);
}

/// As in Chrome: a span's shadow stops where its line broke, and goes on at
/// the start of the next.
#[test]
fn a_shadow_is_sliced_where_a_line_breaks() {
    let json = r##"{"type": "div", "className": "h-full bg-white p-[20px] text-[16px]/[40px] text-white", "children": [
        {"type": "span", "style": {"boxShadow": "0 0 0 4px #f00"}, "children": [
            {"type": "#text", "text": "mmmmmm mmmmmm"}]}]}"##;
    let data = rgba(
        &tree(json),
        &resources(),
        ImageOptions::new((130.0, 120.0)).base(Base::Tailwind),
    );
    // Line 1 starts at x = 20 with the ring's left side; line 2 is cut there.
    assert_eq!(pixel(&data, 130, 17, 40), RED);
    assert_eq!(pixel(&data, 130, 17, 80), WHITE);
    // The ring's top edge runs along both.
    let reds = |y0: u32, y1: u32| (y0..y1).any(|y| pixel(&data, 130, 40, y) == RED);
    assert!(reds(20, 40) && reds(60, 80));
}

/// `to bottom right` in a box that is not square: the halfway colour runs
/// through the other two corners (CSS Images 3 §3.1.1's "magic corners").
#[test]
fn a_corner_gradient_is_halfway_at_the_other_corners() {
    for (corner, start) in [
        ("bottom right", (0, 0)),
        ("bottom left", (199, 0)),
        ("top right", (0, 49)),
        ("top left", (199, 49)),
    ] {
        let json = format!(
            r##"{{"type": "div", "className": "h-full", "style": {{"backgroundImage": "linear-gradient(to {corner}, #000, #fff)"}}}}"##
        );
        let data = rgba(
            &tree(&json),
            &resources(),
            ImageOptions::new((200.0, 50.0)).base(Base::Tailwind),
        );
        let at = |x: u32, y: u32| i32::from(pixel(&data, 200, x, y)[0]);
        let (x, y) = start;
        assert!(at(x, y) < 4 && at(199 - x, 49 - y) > 251, "{corner}");
        for (x, y) in [(199 - x, y), (x, 49 - y)] {
            assert!((at(x, y) - 128).abs() < 5, "{corner}: {}", at(x, y));
        }
    }
}

#[test]
fn web_fonts_are_unpacked() {
    let woff = &include_bytes!("fonts/noto-sans-latin-400-normal.woff")[..];
    let woff2 = &include_bytes!("fonts/noto-sans-latin-400-normal.woff2")[..];
    let tree = Tree::from_json(
        br##"{"type": "p", "children": [{"type": "#text", "text": "Web fonts"}]}"##,
    )
    .unwrap();
    let options = ImageOptions::new((200.0, 60.0));
    let [a, b] = [woff, woff2].map(|font| {
        let mut r = Resources::new();
        r.fonts.set_bundled(false);
        assert_eq!(r.add_font(font).unwrap(), 1);
        render_image(&tree, &r, &options).unwrap()
    });
    assert!(a == b, "one font, two packings, two images");
    for font in [woff, woff2] {
        let e = Resources::new()
            .add_font(&font[..font.len() / 2])
            .unwrap_err();
        assert_eq!(e.code(), ErrorCode::Invalid);
    }
}
