// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Compiles the desktop editor's own `.slint` tree into the binary - the
//! same compilation the desktop window's build.rs performs
//! (src/crates/concat/build.rs), over the same files, so what the browser
//! shows is the GUI the desktop shows: no fork of the tree, no subset.
//!
//! The one difference from the desktop's build script is what is next to
//! the manifest: this crate adds the glue a browser needs where a desk
//! has the engine (see src/), and nothing here changes a byte of the UI.

fn main() {
    // The same deep-stack thread the desktop's build.rs spawns: the Slint
    // compiler recurses over the tree, and the tree has outgrown the
    // megabyte a main thread gets on Windows. Half a gigabyte is
    // reserved, not committed. (Build scripts run on the host, where
    // threads exist, whatever the target is.)
    let compile = std::thread::Builder::new()
        .name("slint".into())
        .stack_size(512 << 20)
        .spawn(|| {
            let config = slint_build::CompilerConfiguration::new()
                .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles);
            slint_build::compile_with_config("../src/crates/concat/ui/app.slint", config)
        })
        .expect("could not start the Slint compiler thread");
    compile
        .join()
        .expect("the Slint compiler thread panicked")
        .expect("failed to compile the desktop ui/app.slint");
}
