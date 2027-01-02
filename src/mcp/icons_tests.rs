use std::path::Path;

use super::{ASSETS, logo, server_info};

#[test]
fn every_icon_file_exists() {
    let icons = server_info("cortex".to_owned())
        .icons
        .expect("server icons");
    assert_eq!(icons.len(), logo().len());
    for icon in icons {
        let file = icon.src.strip_prefix(ASSETS).expect("icon in assets");
        let path = format!("{}/assets{file}", env!("CARGO_MANIFEST_DIR"));
        assert!(Path::new(&path).is_file(), "{path} is missing");
    }
}
