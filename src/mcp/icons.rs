//! The pictures apps show for this server and its tool.
//!
//! They are links to the files in `assets/`, so the tool list stays small.

use rmcp::model::{Icon, Implementation};

const ASSETS: &str = "https://raw.githubusercontent.com/dinglebear-ai/cortex/main/assets";

/// The server's name, version and logo.
pub(super) fn server_info(name: String) -> Implementation {
    Implementation::new(name, env!("CARGO_PKG_VERSION")).with_icons(logo())
}

/// The logo. PNG comes first, because every app has to support it. The one
/// `cortex` tool is the whole server, so it has the same picture.
pub(super) fn logo() -> Vec<Icon> {
    vec![
        Icon::new(format!("{ASSETS}/brand/icon-512.png"))
            .with_mime_type("image/png")
            .with_sizes(vec!["512x512".to_owned()]),
        Icon::new(format!("{ASSETS}/brand/icon.svg"))
            .with_mime_type("image/svg+xml")
            .with_sizes(vec!["any".to_owned()]),
    ]
}

#[cfg(test)]
#[path = "icons_tests.rs"]
mod tests;
