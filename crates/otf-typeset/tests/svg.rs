//! `render_svg`: what the document holds, and how images and IDs are
//! written. The golden documents as SVG are checked in tests/golden.rs and
//! by `scripts/svg-check.sh`.
// Written with Tailwind classes; `style`-only trees are tested in every build.
#![cfg(feature = "tailwind")]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_pixels::{EncodeOptions, Format, Image, ImageDescriptor, PixelFormat};
use otf_typeset::{Base, ErrorCode, Resources, SvgOptions, Tree, render_scenes, render_svg};

const FONT: &[u8] = include_bytes!("fonts/Cantarell-VF.otf");

fn resources() -> Resources {
    let mut r = Resources::new();
    r.add_font(FONT).unwrap();
    r.fonts.set_generic("sans-serif", &["Cantarell"]);
    r
}

fn svg(json: &str, resources: &Resources, options: &SvgOptions) -> String {
    render_svg(
        &Tree::from_json(json.as_bytes()).unwrap(),
        resources,
        options,
    )
    .unwrap()
}

/// A 6 × 4 picture, encoded as `format`, with `exif` kept when given.
fn picture(format: Format, exif: Option<Vec<u8>>) -> Vec<u8> {
    let px: Vec<u8> = (0..6 * 4)
        .flat_map(|i| [(i * 10) as u8, 100, 200, 255])
        .collect();
    let descriptor = ImageDescriptor::new(6, 4, PixelFormat::Rgba8).unwrap();
    let image = Image::from_raw(descriptor, px).unwrap().with_exif(exif);
    let options = match format {
        Format::Jpeg => EncodeOptions::with_quality(90)
            .unwrap()
            .with_keep_metadata(true),
        _ => EncodeOptions::default(),
    };
    image.output(format, options).bytes().unwrap()
}

/// EXIF (big-endian TIFF) with one tag: orientation `value`.
fn orientation(value: u16) -> Vec<u8> {
    let mut e = b"MM\0*\0\0\0\x08".to_vec();
    e.extend_from_slice(&1u16.to_be_bytes());
    e.extend_from_slice(&0x0112u16.to_be_bytes());
    e.extend_from_slice(&3u16.to_be_bytes());
    e.extend_from_slice(&1u32.to_be_bytes());
    e.extend_from_slice(&value.to_be_bytes());
    e.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
    e
}

/// The base64 payload of each `data:` URI, with its media type.
fn data_uris(svg: &str) -> Vec<(&str, &str)> {
    svg.split("data:")
        .skip(1)
        .filter_map(|rest| {
            let (media, rest) = rest.split_once(";base64,")?;
            let end = rest.find('"')?;
            Some((media, &rest[..end]))
        })
        .collect()
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

const IMG: &str =
    r#"{"type": "div", "children": [{"type": "img", "src": "pic", "className": "w-12 h-8"}]}"#;

#[test]
fn png_and_upright_jpeg_files_go_in_as_they_came() {
    for format in [Format::Png, Format::Jpeg] {
        let file = picture(format, None);
        let mut r = resources();
        r.add_image("pic", file.clone());
        let out = svg(
            IMG,
            &r,
            &SvgOptions::new((100.0, 50.0)).base(Base::Tailwind),
        );
        let uris = data_uris(&out);
        let media = if format == Format::Png {
            "image/png"
        } else {
            "image/jpeg"
        };
        assert_eq!(uris, [(media, base64(&file).as_str())], "{format:?}");
    }
}

#[test]
fn other_images_go_in_as_png() {
    // WebP, and a JPEG its EXIF turns: the pixels as they display.
    let turned = picture(Format::Jpeg, Some(orientation(6)));
    let mut r = resources();
    r.add_image("pic", turned.clone());
    let scenes = render_scenes(
        &Tree::from_json(IMG.as_bytes()).unwrap(),
        &r,
        &otf_typeset::PageOptions::new((100.0, 50.0)).base(Base::Tailwind),
    )
    .unwrap();
    // Turned a quarter: 4 × 6, and no file to pass through.
    let image = &scenes[0].images[0];
    assert_eq!(
        (image.width, image.height, image.file.is_some()),
        (4, 6, false)
    );
    for file in [picture(Format::WebP, None), turned] {
        let mut r = resources();
        r.add_image("pic", file.clone());
        let out = svg(
            IMG,
            &r,
            &SvgOptions::new((100.0, 50.0)).base(Base::Tailwind),
        );
        let uris = data_uris(&out);
        assert_eq!(uris.len(), 1);
        assert_eq!(uris[0].0, "image/png");
        assert_ne!(uris[0].1, base64(&file));
    }
}

#[test]
fn text_is_outlines_and_the_page_is_the_svg_size() {
    let out = svg(
        r##"{"type": "p", "className": "text-2xl text-slate-900", "children": [{"type": "#text", "text": "Hello"}]}"##,
        &resources(),
        &SvgOptions::new((320.0, 80.5)).base(Base::Tailwind),
    );
    assert!(out.starts_with("<?xml"), "{}", &out[..80]);
    assert!(
        out.contains(r#"width="320" height="80.5" viewBox="0 0 320 80.5""#),
        "{}",
        &out[..300]
    );
    // Glyphs as paths in the text's colour; no font, no text element.
    assert!(out.contains("<path") && !out.contains("<text") && !out.contains("font-family"));
    assert!(out.contains("#0f172b"), "slate-900");
    // No background: an empty page is an empty document.
    let empty = svg(
        r#"{"type": "div"}"#,
        &resources(),
        &SvgOptions::new((10.0, 10.0)).base(Base::Tailwind),
    );
    assert!(
        !empty.contains("<path") && !empty.contains("<rect"),
        "{empty}"
    );
}

#[test]
fn ids_take_the_prefix_and_a_bad_prefix_is_an_error() {
    let json = r#"{"type": "div", "className": "h-full rounded-xl bg-linear-to-r from-sky-500 to-emerald-400"}"#;
    let out = svg(
        json,
        &resources(),
        &SvgOptions::new((100.0, 40.0))
            .base(Base::Tailwind)
            .id_prefix("card-"),
    );
    assert!(
        out.contains(r#"id="card-g"#) || out.contains(r#"id="card-c"#),
        "{out}"
    );
    assert!(out.contains("url(#card-"), "{out}");
    let e = render_svg(
        &Tree::from_json(json.as_bytes()).unwrap(),
        &resources(),
        &SvgOptions::new((100.0, 40.0))
            .base(Base::Tailwind)
            .id_prefix("1 bad"),
    )
    .unwrap_err();
    assert_eq!(e.code(), ErrorCode::Invalid, "{e}");
    assert!(e.to_string().contains("ID prefix"), "{e}");
}

#[test]
fn a_bad_page_size_is_an_error() {
    let tree = Tree::from_json(br#"{"type": "div"}"#).unwrap();
    for (w, h) in [(0.0, 10.0), (10.0, f32::NAN), (-1.0, 5.0)] {
        let e = render_svg(
            &tree,
            &resources(),
            &SvgOptions::new((w, h)).base(Base::Tailwind),
        )
        .unwrap_err();
        assert_eq!(e.code(), ErrorCode::Invalid, "{w} × {h}: {e}");
    }
}

/// Blurred shadows are filters; rings are paths, sharp at any scale.
#[test]
fn shadows_are_filters_and_rings_are_paths() {
    let options = SvgOptions::new((100.0, 100.0)).base(Base::Tailwind);
    let blurred = svg(
        r#"{"type": "div", "className": "m-8 h-8 bg-white shadow-md"}"#,
        &resources(),
        &options,
    );
    assert_eq!(blurred.matches("<feGaussianBlur").count(), 2, "{blurred}");
    let ring = svg(
        r#"{"type": "div", "className": "m-8 h-8 bg-white ring-2 ring-sky-500"}"#,
        &resources(),
        &options,
    );
    assert!(!ring.contains("filter"), "{ring}");
}
