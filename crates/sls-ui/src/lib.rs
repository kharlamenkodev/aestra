//! Compile-time-embedded Aestra UI assets for the shared server.

/// One served asset: bytes and its content type.
#[derive(Debug, Clone, Copy)]
pub struct Asset {
    /// The committed file contents embedded at compile time.
    pub bytes: &'static [u8],
    /// The media type announced for these bytes.
    pub content_type: &'static str,
}

/// Serves the embedded UI by exact URL path.
pub trait AssetSource {
    /// The app shell served at the web root.
    fn entry(&self) -> Asset;
    /// One hashed build asset, absent when no committed file matches the path.
    fn asset(&self, path: &str) -> Option<Asset>;
}

/// The committed `dist/` build embedded at compile time.
pub struct StaticAssets;

include!("assets_generated.rs");

impl AssetSource for StaticAssets {
    fn entry(&self) -> Asset {
        Asset {
            bytes: include_bytes!("../dist/index.html"),
            content_type: "text/html; charset=utf-8",
        }
    }

    fn asset(&self, path: &str) -> Option<Asset> {
        lookup(path)
    }
}

#[cfg(test)]
mod tests {
    use super::{AssetSource, StaticAssets};

    #[test]
    fn serves_the_entry_page_as_html() {
        assert_eq!(
            (
                StaticAssets.entry().content_type,
                StaticAssets.entry().bytes.is_empty(),
            ),
            ("text/html; charset=utf-8", false),
            "the entry page must be embedded with an HTML media type"
        );
    }

    #[test]
    fn finds_a_hashed_asset_with_its_content_type() {
        assert_eq!(
            [
                "/assets/index-C6vdPRGT.css",
                "/assets/index-DNqerpXm.js",
                "/index.html",
            ]
            .map(|path| StaticAssets.asset(path).map(|asset| asset.content_type)),
            [
                Some("text/css; charset=utf-8"),
                Some("application/javascript"),
                Some("text/html; charset=utf-8"),
            ],
            "every committed build file must resolve to its media type"
        );
    }

    #[test]
    fn finds_the_embedded_brand_artwork_with_image_content_types() {
        assert_eq!(
            [
                "/aestra-logo-dark.svg",
                "/aestra-favicon.svg",
                "/aestra-favicon.ico",
            ]
            .map(|path| StaticAssets.asset(path).map(|asset| asset.content_type)),
            [
                Some("image/svg+xml"),
                Some("image/svg+xml"),
                Some("image/x-icon"),
            ],
            "the embedded logo and favicons must resolve to their image media types"
        );
    }

    #[test]
    fn rejects_an_unknown_asset_path() {
        assert_eq!(
            StaticAssets
                .asset("/../Cargo.toml")
                .map(|asset| asset.content_type),
            None,
            "a traversal path must never resolve to an embedded asset"
        );
    }
}
