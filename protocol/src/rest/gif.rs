//! GIF search through our server (ADR-144, architecture.md §8.2 "GIFs").
//! Clients never talk to the provider (KLIPY) themselves for search: the
//! server calls it with the key from its configuration, so neither the key
//! nor the searcher's address reaches the provider through search.
//!
//! - `GET /v1/gifs` → [`GifStatus`]: whether this server offers GIFs and
//!   through which provider (always `200`).
//! - `GET /v1/gifs/trending` [`GifQuery`] (`locale`, `cursor`, `limit`) →
//!   [`GifPage`]: what is popular now.
//! - `GET /v1/gifs/search` [`GifQuery`] (`q` required, `locale`, `cursor`,
//!   `limit`) → [`GifPage`].
//! - `GET /v1/gifs/categories` [`GifQuery`] (`locale`) → [`GifCategory`]
//!   list: a category's `query` is searched like any term.
//! - Sending: `POST /v1/channels/{c}/messages` with
//!   [`CreateMessageRequest::gif`](super::CreateMessageRequest::gif) =
//!   [`SendGif`]; the stored message carries the server-resolved
//!   [`Gif`](crate::model::Gif) in `Message.gif`.
//!
//! People only (bots get `403`). Errors: `GifsUnavailable` (503, the
//! server has no provider configured), `RateLimited` (429 with
//! `retryAfterMs`, the caller's per-minute limit), `GifsBudget` (429, the
//! server's daily budget or the provider's own limit), `GifsFailed` (502,
//! the provider failed or timed out), `400` on `q`, `locale`, `cursor` or
//! `limit`.

use serde::{Deserialize, Serialize};

/// Longest search term, in characters.
pub const MAX_GIF_QUERY_CHARS: usize = 100;

/// Results per page unless `limit` says otherwise.
pub const DEFAULT_GIF_PAGE: u32 = 24;

/// Fewest results a page may ask for (KLIPY's search minimum).
pub const MIN_GIF_PAGE: u32 = 8;

/// Most results a page may ask for (KLIPY's maximum).
pub const MAX_GIF_PAGE: u32 = 50;

/// `GET /v1/gifs`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GifStatus {
    /// Whether GIF search works on this server; without it clients hide
    /// or explain the GIF tab.
    pub available: bool,
    /// The provider ([`PROVIDER_KLIPY`](crate::model::PROVIDER_KLIPY)),
    /// when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
}

/// The query of the `GET /v1/gifs/*` routes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GifQuery {
    /// The search term (search only), 1 to [`MAX_GIF_QUERY_CHARS`]
    /// characters after trimming. Any language: the provider localises by
    /// the term itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    /// The person's app language and, optionally, region: `tr`, `tr-TR`,
    /// `en_US`. Steers trending, categories and search ranking.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// The next page's cursor from a previous [`GifPage::next`]; left out
    /// for the first page. Opaque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    /// Results per page, [`MIN_GIF_PAGE`] to [`MAX_GIF_PAGE`] (default
    /// [`DEFAULT_GIF_PAGE`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// A page of GIFs, in the provider's order (its terms ask that results are
/// not reordered).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GifPage {
    /// The GIFs.
    #[serde(default)]
    pub gifs: Vec<crate::model::Gif>,
    /// The cursor of the next page; `None` at the end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

/// One category of `GET /v1/gifs/categories`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GifCategory {
    /// What to show, in the requested language when the provider has it.
    pub name: String,
    /// What to search for when it is picked.
    pub query: String,
    /// A small preview image on the provider's CDN (`https`), when it has
    /// one; loaded like any GIF of the panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_url: Option<String>,
}

/// A GIF to send ([`CreateMessageRequest::gif`](super::CreateMessageRequest::gif)):
/// the server looks it up at the provider and stores what the provider
/// says, never media URLs from the client.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendGif {
    /// [`Gif::provider`](crate::model::Gif::provider) of the search result.
    pub provider: String,
    /// [`Gif::id`](crate::model::Gif::id) of the search result.
    pub id: String,
    /// The search term that found it (left out for trending): passed on
    /// with the provider's share event, as its terms ask.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}

/// Whether `id` has the shape of a provider's GIF ID (KLIPY's slugs:
/// letters, digits, `-` and `_`, 1 to 128 characters).
#[must_use]
pub fn is_gif_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Gif, GifMedia};

    #[test]
    fn gif_ids() {
        assert!(is_gif_id("hello-hi-662"));
        assert!(is_gif_id("A_b-9"));
        assert!(!is_gif_id(""));
        assert!(!is_gif_id("a/b"));
        assert!(!is_gif_id("a b"));
        assert!(!is_gif_id("ğ"));
        assert!(!is_gif_id(&"a".repeat(129)));
    }

    #[test]
    fn wire_shapes() {
        let page = GifPage {
            gifs: vec![Gif {
                provider: "klipy".into(),
                id: "hello-hi-662".into(),
                title: "Hello".into(),
                url: "https://klipy.com/gifs/hello-hi-662".into(),
                preview: GifMedia {
                    url: "https://static.klipy.com/a.mp4".into(),
                    width: 320,
                    height: 320,
                    size: 49_565,
                    content_type: "video/mp4".into(),
                },
                full: GifMedia::default(),
                still: None,
                blur: None,
                attribution: "KLIPY".into(),
            }],
            next: Some("2".into()),
        };
        let json = serde_json::to_value(&page).unwrap();
        assert_eq!(json["gifs"][0]["preview"]["contentType"], "video/mp4");
        assert_eq!(json["gifs"][0]["attribution"], "KLIPY");
        assert!(json["gifs"][0].get("still").is_none());
        assert_eq!(json["next"], "2");
        assert_eq!(serde_json::from_value::<GifPage>(json).unwrap(), page);
        // Lenient: an empty object is an empty last page, unknown fields
        // are ignored.
        let empty: GifPage = serde_json::from_str(r#"{"future":1}"#).unwrap();
        assert!(empty.gifs.is_empty() && empty.next.is_none());
        let status: GifStatus = serde_json::from_str(r#"{"available":false}"#).unwrap();
        assert!(!status.available && status.provider.is_none());
        let send: SendGif = serde_json::from_str(r#"{"provider":"klipy","id":"x"}"#).unwrap();
        assert_eq!(send.query, None);
    }
}
