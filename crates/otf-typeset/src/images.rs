//! Decoding `img` sources through Pixels.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;

use otf_pixels::{ChannelOrder, Format, Image, Orientation};
use otf_typeset_tree::{Error, ImageSource, Limit, Node, Tree};

use crate::{DecodedImage, Resources};

/// Decodes every `img` in `tree`, by its index among the tree's elements in
/// document order. Each key decodes once however often it is used.
pub(crate) fn decode(
    tree: &Tree,
    resources: &Resources,
    max_pixels: u64,
) -> Result<HashMap<usize, DecodedImage>, Error> {
    let mut out = HashMap::new();
    let mut by_key: HashMap<&str, DecodedImage> = HashMap::new();
    let mut total: u64 = 0;
    let mut index = 0usize;
    // Pre-order, as styles and layout count elements.
    let mut stack: Vec<&Node> = vec![tree.root()];
    while let Some(node) = stack.pop() {
        match node {
            Node::Text(_) => continue,
            Node::Element(element) => stack.extend(element.children.iter().rev()),
            Node::Image(image) => {
                let decoded = match &image.src {
                    ImageSource::Key(key) => match by_key.get(key.as_str()) {
                        Some(d) => d.clone(),
                        None => {
                            let data = resources.image(key).ok_or_else(|| {
                                Error::invalid(format!("image \"{key}\": no image has this key"))
                            })?;
                            let d = decode_one(data, &mut total, max_pixels)
                                .map_err(|e| prefix(e, &format!("image \"{key}\"")))?;
                            by_key.insert(key.as_str(), d.clone());
                            d
                        }
                    },
                    ImageSource::Bytes(bytes) => {
                        decode_one(bytes, &mut total, max_pixels).map_err(|e| prefix(e, "image"))?
                    }
                };
                out.insert(index, decoded);
            }
            Node::Vector(_) => {}
        }
        index += 1;
    }
    Ok(out)
}

fn prefix(e: Error, what: &str) -> Error {
    if e.code() == otf_typeset_tree::ErrorCode::Limit {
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
    let premul = image
        .to_linear_premultiplied(ChannelOrder::Rgba)
        .map_err(|e| Error::invalid(e.to_string()))?;
    // Rows packed tight, as the renderer's views take them.
    let row = premul.width as usize * 4;
    let pixels: Arc<[u8]> = if premul.stride == row {
        premul.pixels.into()
    } else {
        premul
            .pixels
            .chunks(premul.stride.max(1))
            .flat_map(|r| r.iter().take(row).copied())
            .collect::<Vec<u8>>()
            .into()
    };
    Ok(DecodedImage {
        width: premul.width,
        height: premul.height,
        pixels,
        file: as_stored.then(|| Arc::from(data)),
        source: Arc::from(data),
    })
}
