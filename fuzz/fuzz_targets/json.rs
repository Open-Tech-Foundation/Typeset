//! Read hostile JSON as a tree. Every outcome is an error or a tree, without
//! panicking or overflowing the stack, under the default limits and under
//! small ones; and a tree that reads is a tree that checks.
#![no_main]

use libfuzzer_sys::fuzz_target;
use otf_typeset_tree::{Limits, Tree};

fuzz_target!(|data: &[u8]| {
    let small = Limits::new()
        .max_depth(8)
        .max_nodes(64)
        .max_json_values(256)
        .max_text_bytes(64);
    for limits in [Limits::default(), small] {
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
});
