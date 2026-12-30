//! Decoding `img` sources through Pixels.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;

use otf_pixels::{EncodeOptions, Format, Image, ImageDescriptor, Orientation, PixelFormat};
use otf_treeframe_nodes::{ImageSource, Node, NodePath, Segment};

use crate::{Error, Limit, Tree};

use crate::{DecodedImage, Resources};

/// The images a tree uses, decoded.
#[derive(Default)]
pub(crate) struct Decoded {
    /// `img` elements' by their index in document order, then those styles name.
    pub images: HashMap<usize, DecodedImage>,
    /// The number of each image a mask names, by key.
    pub named: HashMap<String, usize>,
}

impl Decoded {
    /// The size layout asks for, of an `img` or a mask's image.
    pub(crate) fn size(&self, node: usize, source: &ImageSource) -> Option<(f32, f32)> {
        let image = self.images.get(&node).or_else(|| match source {
            ImageSource::Key(key) => self.images.get(self.named.get(key)?),
            ImageSource::Bytes(_) => None,
        })?;
        Some((image.width as f32, image.height as f32))
    }
}

/// Decodes every `img` in `tree`, by its index among the tree's elements in
/// document order, and every image a mask in `styles` names. Each key decodes once however often it is used. Errors
/// name the element; with `problems`, each is kept there and decoding goes on,
/// until the pixel limit stops it.
pub(crate) fn decode(
    tree: &Tree,
    styles: &[otf_treeframe_style::ComputedStyle],
    resources: &Resources,
    options: &crate::PageOptions,
    mut problems: Option<&mut Vec<Error>>,
) -> Result<Decoded, Error> {
    let max_pixels = options.max_image_pixels;
    let mut out = Decoded::default();
    let mut masks: Vec<(String, DecodedImage)> = Vec::new();
    let mut by_key: HashMap<String, DecodedImage> = HashMap::new();
    let mut total: u64 = 0;
    let mut index = 0usize;
    // Pre-order, as styles and layout count elements, with each node's path.
    struct Frame<'t> {
        children: &'t [Node],
        next: usize,
        counts: HashMap<&'t str, usize>,
    }
    let root = tree.root();
    let mut path = NodePath::new();
    path.push(Segment::root(root.name()).with_id(root.id()));
    let mut stack: Vec<Frame<'_>> = Vec::new();
    let mut node = Some(root);
    loop {
        if let Some(current) = node.take() {
            options.go_on()?;
            if !matches!(current, Node::Text(_)) {
                let named = styles
                    .get(index)
                    .into_iter()
                    .flat_map(|s| s.background_image.iter().chain(&s.mask_image));
                for image in named {
                    let otf_treeframe_style::LayerImage::Url(key) = image else {
                        continue;
                    };
                    if masks.iter().any(|(k, _)| k == key) {
                        continue;
                    }
                    match keyed(key, resources, &mut by_key, &mut total, max_pixels) {
                        Ok(decoded) => masks.push((key.clone(), decoded)),
                        Err(e) => {
                            let e = e.at(&path);
                            let stop = e.code() == otf_treeframe_nodes::ErrorCode::Limit;
                            match problems.as_deref_mut() {
                                Some(problems) => problems.push(e),
                                None => return Err(e),
                            }
                            if stop {
                                return Ok(out);
                            }
                        }
                    }
                }
            }
            match current {
                Node::Text(_) => {}
                Node::Element(element) => {
                    index += 1;
                    stack.push(Frame {
                        children: &element.children,
                        next: 0,
                        counts: HashMap::new(),
                    });
                    // Its children push their own segments.
                }
                Node::Image(image) => {
                    let result = match &image.src {
                        ImageSource::Key(key) => {
                            keyed(key, resources, &mut by_key, &mut total, max_pixels)
                        }
                        ImageSource::Bytes(bytes) => decode_one(bytes, &mut total, max_pixels)
                            .map_err(|e| prefix(e, "image")),
                    };
                    match result {
                        Ok(decoded) => {
                            out.images.insert(index, decoded);
                        }
                        Err(e) => {
                            let e = e.at(&path);
                            let stop = e.code() == otf_treeframe_nodes::ErrorCode::Limit;
                            match problems.as_deref_mut() {
                                Some(problems) => {
                                    problems.push(e);
                                    if stop {
                                        return Ok(out);
                                    }
                                }
                                None => return Err(e),
                            }
                        }
                    }
                    index += 1;
                }
                Node::Vector(_) => index += 1,
            }
            if !matches!(current, Node::Element(_)) {
                path.pop();
            }
        }
        let Some(frame) = stack.last_mut() else {
            break;
        };
        let Some(child) = frame.children.get(frame.next) else {
            stack.pop();
            path.pop();
            continue;
        };
        frame.next += 1;
        let count = frame.counts.entry(child.name()).or_insert(0);
        *count += 1;
        path.push(Segment::child(child.name(), *count).with_id(child.id()));
        node = Some(child);
    }
    for (key, image) in masks {
        out.images.insert(index, image);
        out.named.insert(key, index);
        index += 1;
    }
    Ok(out)
}

/// The image `key` names, decoded once.
fn keyed(
    key: &str,
    resources: &Resources,
    by_key: &mut HashMap<String, DecodedImage>,
    total: &mut u64,
    max_pixels: u64,
) -> Result<DecodedImage, Error> {
    if let Some(d) = by_key.get(key) {
        return Ok(d.clone());
    }
    let data = resources.image(key).ok_or_else(|| {
        Error::invalid(format!("image \"{key}\": no image has this key")).with_subject(key)
    })?;
    let decoded =
        decode_one(data, total, max_pixels).map_err(|e| prefix(e, &format!("image \"{key}\"")))?;
    by_key.insert(key.to_owned(), decoded.clone());
    Ok(decoded)
}

fn prefix(e: Error, what: &str) -> Error {
    if e.code() == otf_treeframe_nodes::ErrorCode::Limit {
        e
    } else {
        Error::new(e.code(), format!("{what}: {}", e.message()))
    }
}

fn decode_one(data: &[u8], total: &mut u64, max_pixels: u64) -> Result<DecodedImage, Error> {
    let image = Image::from_stream(Cursor::new(data.to_vec()))
        .map_err(|e| Error::invalid(e.to_string()))?;
    let as_stored = image.source_metadata().is_some_and(|m| {
        matches!(m.format, Format::Png | Format::Jpeg) && m.orientation == Orientation::Normal
    });
    let descriptor = image
        .descriptor()
        .map_err(|e| Error::invalid(e.to_string()))?;
    let pixels = u64::from(descriptor.width) * u64::from(descriptor.height);
    *total = total.saturating_add(pixels);
    if *total > max_pixels {
        return Err(Error::limit_exceeded(
            Limit::ImagePixels,
            usize::try_from(max_pixels).unwrap_or(usize::MAX),
        ));
    }
    let image = image
        .first_frame()
        .to_srgb()
        .to_pixel_format(PixelFormat::Rgba8);
    let (width, height) = image
        .descriptor()
        .map(|d| (d.width, d.height))
        .map_err(|e| Error::invalid(e.to_string()))?;
    let mut pixels = image
        .output(Format::Raw, EncodeOptions::default())
        .bytes()
        .map_err(|e| Error::invalid(e.to_string()))?;
    premultiply(&mut pixels);
    Ok(DecodedImage {
        width,
        height,
        pixels: pixels.into(),
        file: as_stored.then(|| Arc::from(data)),
        source: Arc::from(data),
    })
}

/// Multiplies straight RGBA8 by its alpha, in encoded values: the form an
/// sRGB scene's images and 8-bit targets take (2D-Engine D-100), and not
/// the linear-light one Pixels converts to.
fn premultiply(rgba: &mut [u8]) {
    for [r, g, b, a] in rgba.as_chunks_mut::<4>().0 {
        let alpha = u32::from(*a);
        for v in [r, g, b] {
            *v = ((u32::from(*v) * alpha + 127) / 255) as u8;
        }
    }
}

/// An image from pixels an sRGB scene rendered to, or [`premultiply`] made:
/// packed RGBA8 rows, given straight alpha again.
pub(crate) fn from_premultiplied(
    width: u32,
    height: u32,
    pixels: &[u8],
) -> otf_pixels::Result<Image> {
    let mut straight = pixels.to_vec();
    for [r, g, b, a] in straight.as_chunks_mut::<4>().0 {
        let alpha = u32::from(*a);
        for v in [r, g, b] {
            *v = (u32::from(*v) * 255 + alpha / 2)
                .checked_div(alpha)
                .map_or(0, |v| v.min(255) as u8);
        }
    }
    Image::from_raw(
        ImageDescriptor::new(width, height, PixelFormat::Rgba8)?,
        straight,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpha_multiplies_encoded_values_and_divides_back() {
        let mut p = vec![
            255, 255, 255, 128, 200, 100, 0, 255, 90, 90, 90, 0, 255, 0, 255, 51,
        ];
        premultiply(&mut p);
        assert_eq!(
            p,
            [
                128, 128, 128, 128, 200, 100, 0, 255, 0, 0, 0, 0, 51, 0, 51, 51
            ]
        );
        let straight = from_premultiplied(4, 1, &p)
            .unwrap()
            .output(Format::Raw, EncodeOptions::default())
            .bytes()
            .unwrap();
        assert_eq!(
            straight,
            [
                255, 255, 255, 128, 200, 100, 0, 255, 0, 0, 0, 0, 255, 0, 255, 51
            ]
        );
    }
}
