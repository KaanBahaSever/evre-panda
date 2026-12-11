//! GIFs from a search provider (ADR-144, architecture.md §8.2 "GIFs"):
//! KLIPY today, behind our server. A [`Gif`] is both a search result and
//! what a GIF message carries ([`Message::gif`](crate::Message::gif)).
//!
//! The media stay on the provider's CDN (its terms require loading them
//! from the URLs it returns, unchanged): clients load them only from
//! `https`, with no referrer, in the GIF panel the viewer opened, and in
//! messages only under the external-media rule ("Dış görselleri göster",
//! or a click), like an embed's image (ADR-138). The server copies every
//! URL from the provider's answer and never accepts one from a client.

use serde::{Deserialize, Serialize};

/// The provider name of KLIPY (`Gif::provider`).
pub const PROVIDER_KLIPY: &str = "klipy";

/// One GIF.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gif {
    /// The provider ([`PROVIDER_KLIPY`]).
    pub provider: String,
    /// The provider's ID of the GIF (KLIPY's slug): what a send names.
    pub id: String,
    /// Its title, when the provider has one (alt text, tooltip).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// A page about the GIF on the provider's site: the plain-link
    /// fallback a GIF message's `content` holds, and "open on KLIPY".
    pub url: String,
    /// A small looping clip for the picker's grid (KLIPY's `sm`, MP4 when
    /// it has one).
    pub preview: GifMedia,
    /// The clip a message shows inline and enlarged (KLIPY's `hd`, else
    /// `md`; MP4 when it has one).
    pub full: GifMedia,
    /// A still frame (JPEG): shown with reduced motion, and as the poster
    /// until the clip plays. Left out when the provider has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub still: Option<GifMedia>,
    /// A tiny blurred preview as a `data:image/jpeg;base64,` URI (at most
    /// [`MAX_GIF_BLUR_BYTES`]): painted in the box until the clip loaded;
    /// it loads nothing from the network.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur: Option<String>,
    /// The name to credit, as the provider's terms ask ("KLIPY"): clients
    /// show "KLIPY" on GIF messages and "Powered by KLIPY" in the panel.
    #[serde(default)]
    pub attribution: String,
}

/// Longest [`Gif::blur`] kept, in bytes; a longer one is dropped.
pub const MAX_GIF_BLUR_BYTES: usize = 4096;

/// One file of a [`Gif`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GifMedia {
    /// The file on the provider's CDN (`https`).
    pub url: String,
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// Bytes, when the provider says (0 otherwise).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub size: u64,
    /// `video/mp4`, `video/webm`, `image/webp`, `image/gif` or
    /// `image/jpeg`: a client shows a `video/*` as a muted looping video,
    /// anything else as an image.
    pub content_type: String,
}

impl GifMedia {
    /// Whether it is a video (played muted and looping) rather than an
    /// image.
    #[must_use]
    pub fn is_video(&self) -> bool {
        self.content_type.starts_with("video/")
    }
}

// serde's `skip_serializing_if` passes a reference.
const fn is_zero(value: &u64) -> bool {
    *value == 0
}
