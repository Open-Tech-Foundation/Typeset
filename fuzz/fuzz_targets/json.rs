//! Read hostile JSON as a tree. Every outcome is an error or a tree, without
//! panicking or overflowing the stack, under the default limits and under
//! small ones; and a tree that reads is a tree that checks. Small trees are
//! then laid out and painted: what the reader lets in, the rest must take.
#![no_main]

use libfuzzer_sys::{fuzz_mutator, fuzz_target};
use otf_typeset::{Limits, PageOptions, Resources, Tree, render_scenes};
use otf_typeset_fuzz::{Share, Stage, mutate};

static SHARE: Share = Share::new();

thread_local! {
    static RESOURCES: Resources = Resources::new();
}

// Half the inputs are cut and spliced as bytes: the reader is what this
// target is for.
fuzz_mutator!(|data: &mut [u8], size: usize, max_size: usize, seed: u32| {
    mutate(data, size, max_size, seed, 2, |json| {
        Tree::from_json(json).is_ok()
    })
});

fuzz_target!(|data: &[u8]| {
    SHARE.input();
    let small = Limits::new()
        .max_depth(16)
        .max_nodes(64)
        .max_json_values(1024)
        .max_text_bytes(512);
    if let Err(error) = Tree::from_json(data) {
        let _ = error.to_string();
    } else {
        SHARE.reached(Stage::Read);
    }
    for limits in [Limits::default(), small.clone()] {
        match Tree::from_json_with_limits(data, &limits) {
            Ok(tree) => {
                let root = tree.into_root();
                assert!(Tree::with_limits(root, &limits).is_ok());
            }
            Err(error) => {
                let _ = error.to_string();
            }
        }
    }
    let Ok(tree) = Tree::from_json_with_limits(data, &small) else {
        return;
    };
    RESOURCES.with(|r| {
        let options = PageOptions::new((400.0, 300.0)).max_pages(4);
        match render_scenes(&tree, r, &options) {
            Ok(_) => {
                SHARE.reached(Stage::LaidOut);
                SHARE.reached(Stage::Rendered);
            }
            // Only the layout knows how many pages there are.
            Err(e) if e.limit() == Some(otf_typeset::Limit::Pages) => {
                SHARE.reached(Stage::LaidOut);
            }
            Err(_) => {}
        }
    });
});
