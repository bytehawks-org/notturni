//! Reads the multipart upload, checks the real type of the image and the storage keys.

use crate::metadata;
use bytes::Bytes;
use futures::stream;
use noct_core::ApiError;
use uuid::Uuid;

pub const MAX_MEDIA_BYTES: usize = 25 * 1024 * 1024;
pub const MAX_FAVICON_BYTES: usize = 512 * 1024;

/// Types allowed for the post media and for the cover.
pub const MEDIA_TYPES: &[(&str, &str)] =
    &[("image/png", "png"), ("image/jpeg", "jpg"), ("image/webp", "webp"), ("image/gif", "gif")];
/// Types allowed for the favicon (no GIF).
pub const FAVICON_TYPES: &[(&str, &str)] = &[("image/png", "png"), ("image/jpeg", "jpg"), ("image/webp", "webp")];

pub struct Upload {
    pub filename: String,
    pub content_type: String,
    pub data: Bytes,
}

/// The `file` field of a `multipart/form-data`.
pub async fn read_file(content_type: Option<&str>, body: Bytes) -> Result<Upload, ApiError> {
    let mut mp = multipart(content_type, body)?;
    while let Some(field) = mp.next_field().await.map_err(invalid)? {
        if field.name() == Some("file") {
            return file_field(field).await;
        }
    }
    Err(missing_file())
}

/// Like [`read_file`], plus the optional `flag` field (`true`/`false`, default `false`),
/// in any order relative to `file`. With several `file` fields, the first one counts.
pub async fn read_flagged_file(
    content_type: Option<&str>,
    body: Bytes,
    flag: &str,
) -> Result<(Upload, bool), ApiError> {
    let mut mp = multipart(content_type, body)?;
    let (mut file, mut set) = (None, false);
    while let Some(field) = mp.next_field().await.map_err(invalid)? {
        match field.name() {
            Some("file") if file.is_none() => file = Some(file_field(field).await?),
            Some(name) if name == flag => {
                set = match &field.bytes().await.map_err(invalid)?[..] {
                    b"true" => true,
                    b"false" => false,
                    _ => return Err(ApiError::bad_request(noct_core::tr!("media.flag_invalid", flag = flag))),
                };
            }
            _ => {}
        }
    }
    Ok((file.ok_or_else(missing_file)?, set))
}

/// Content image upload: [`read_flagged_file`] with `keep_original`.
pub async fn read_content_file(content_type: Option<&str>, body: Bytes) -> Result<(Upload, bool), ApiError> {
    read_flagged_file(content_type, body, "keep_original").await
}

/// Upload of an identity image (avatar, favicon, portal images), with the multipart field
/// `keep_metadata`. Validate the file first, then call [`Upload::cleaned`].
pub async fn read_identity_file(content_type: Option<&str>, body: Bytes) -> Result<(Upload, bool), ApiError> {
    read_flagged_file(content_type, body, "keep_metadata").await
}

impl Upload {
    /// Removes private metadata (see [`crate::metadata`]) unless `keep_metadata`.
    pub fn cleaned(mut self, keep_metadata: bool) -> Upload {
        if !keep_metadata && let Some(clean) = metadata::strip(&self.data) {
            self.data = Bytes::from(clean);
        }
        self
    }
}

fn multipart(content_type: Option<&str>, body: Bytes) -> Result<multer::Multipart<'static>, ApiError> {
    let boundary = content_type
        .and_then(|ct| multer::parse_boundary(ct).ok())
        .ok_or_else(|| ApiError::unprocessable(noct_core::tr!("media.multipart_expected")))?;
    Ok(multer::Multipart::new(stream::once(async move { Ok::<_, std::convert::Infallible>(body) }), boundary))
}

fn invalid(e: multer::Error) -> ApiError {
    ApiError::unprocessable(noct_core::tr!("media.upload_invalid", error = e))
}

fn missing_file() -> ApiError {
    ApiError::unprocessable(noct_core::tr!("media.file_field_missing"))
}

async fn file_field(field: multer::Field<'static>) -> Result<Upload, ApiError> {
    let filename = field.file_name().unwrap_or("image").chars().take(255).collect();
    let content_type = field.content_type().map(|m| m.essence_str().to_string()).unwrap_or_default();
    let data = field.bytes().await.map_err(invalid)?;
    Ok(Upload { filename, content_type, data })
}

/// Real type from the file header (the declared `Content-Type` is not trusted).
pub fn sniff(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Some("image/webp")
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        Some("image/gif")
    } else {
        None
    }
}

/// Validates the format, consistency with the declared type and size; returns the extension.
pub fn check_image(
    up: &Upload,
    allowed: &[(&str, &'static str)],
    max: usize,
    formats: &str,
    max_label: &str,
) -> Result<&'static str, ApiError> {
    let ext = |ct: &str| allowed.iter().find(|(c, _)| *c == ct).map(|(_, e)| *e);
    let declared = ext(&up.content_type);
    let real = sniff(&up.data).and_then(ext);
    match (declared, real) {
        (Some(d), Some(r)) if d == r => {}
        _ => return Err(ApiError::bad_request(noct_core::tr!("media.format_unsupported", formats = formats))),
    }
    if up.data.len() > max {
        return Err(ApiError::bad_request(noct_core::tr!("media.file_too_large", max = max_label)));
    }
    Ok(real.expect("verificato sopra"))
}

/// `{site}/userdata/{owner}/{blog}/media/{uuid}.{ext}`: the prefix per user and blog
/// makes it possible to compute and delete the space used by a blog.
///
/// With `dims` (width, height) the name becomes `{uuid}-{W}x{H}.{ext}`: it tells the frontend that the
/// responsive variants exist and which ones (see [`crate::variants`]).
pub fn media_key(site_slug: &str, owner: Uuid, blog: Uuid, ext: &str, dims: Option<(u32, u32)>) -> String {
    let id = Uuid::new_v4();
    let name = match dims {
        Some((w, h)) => format!("{id}-{w}x{h}"),
        None => id.to_string(),
    };
    format!("{site_slug}/userdata/{owner}/{blog}/media/{name}.{ext}")
}

pub fn favicon_key(blog: Uuid, ext: &str) -> String {
    format!("favicons/{blog}/{}.{ext}", Uuid::new_v4())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n0000";
    const JPG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0, 0];
    const GIF: &[u8] = b"GIF89a....";

    fn up(ct: &str, data: &[u8]) -> Upload {
        Upload { filename: "x".into(), content_type: ct.into(), data: Bytes::copy_from_slice(data) }
    }

    #[test]
    fn real_format_must_match_the_declared_one() {
        assert_eq!(sniff(PNG), Some("image/png"));
        assert_eq!(sniff(JPG), Some("image/jpeg"));
        assert_eq!(sniff(GIF), Some("image/gif"));
        assert_eq!(sniff(b"RIFF\x00\x00\x00\x00WEBPVP8 "), Some("image/webp"));
        assert_eq!(sniff(b"<svg onload=alert(1)>"), None);
        assert_eq!(sniff(b""), None);

        assert_eq!(check_image(&up("image/png", PNG), MEDIA_TYPES, 100, "PNG", "x").unwrap(), "png");
        // HTML/SVG/script disguised as an image
        assert!(check_image(&up("image/png", b"<html></html>"), MEDIA_TYPES, 100, "PNG", "x").is_err());
        // declared type different from the real one
        assert!(check_image(&up("image/jpeg", PNG), MEDIA_TYPES, 100, "PNG", "x").is_err());
        // type not allowed
        assert!(check_image(&up("image/gif", GIF), FAVICON_TYPES, 100, "PNG", "x").is_err());
        assert_eq!(check_image(&up("image/gif", GIF), MEDIA_TYPES, 100, "PNG", "x").unwrap(), "gif");
        let err = check_image(&up("image/png", PNG), MEDIA_TYPES, 4, "PNG", "4 byte").unwrap_err();
        assert!(err.detail.contains("4 byte"), "{}", err.detail);
    }

    #[test]
    fn keys_are_scoped_by_owner_and_blog() {
        let (o, b) = (Uuid::new_v4(), Uuid::new_v4());
        let k = media_key("notturni", o, b, "png", None);
        assert!(k.starts_with(&format!("notturni/userdata/{o}/{b}/media/")) && k.ends_with(".png"));
        assert!(media_key("notturni", o, b, "jpg", Some((800, 600))).ends_with("-800x600.jpg"));
        assert!(favicon_key(b, "webp").starts_with(&format!("favicons/{b}/")));
    }

    #[tokio::test]
    async fn multipart_file_field_is_extracted() {
        let body = Bytes::from(
            "--B\r\nContent-Disposition: form-data; name=\"altro\"\r\n\r\nx\r\n--B\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.png\"\r\nContent-Type: image/png\r\n\r\nDATA\r\n--B--\r\n",
        );
        let u = read_file(Some("multipart/form-data; boundary=B"), body.clone()).await.unwrap();
        assert_eq!((u.filename.as_str(), u.content_type.as_str(), &u.data[..]), ("a.png", "image/png", &b"DATA"[..]));
        assert!(read_file(Some("application/json"), body.clone()).await.is_err());
        assert!(read_file(None, body).await.is_err());
        let none = Bytes::from("--B\r\nContent-Disposition: form-data; name=\"x\"\r\n\r\nv\r\n--B--\r\n");
        let err = read_file(Some("multipart/form-data; boundary=B"), none).await.err().unwrap();
        assert!(err.detail.contains("mancante"));
        assert!(read_file(Some("multipart/form-data; boundary=B"), Bytes::from("spazzatura")).await.is_err());
    }

    #[tokio::test]
    async fn keep_original_is_read_in_any_order_and_validated() {
        let file = "--B\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.png\"\r\nContent-Type: image/png\r\n\r\nDATA\r\n";
        let flag = |v: &str| format!("--B\r\nContent-Disposition: form-data; name=\"keep_original\"\r\n\r\n{v}\r\n");
        let read = |parts: String| {
            read_content_file(Some("multipart/form-data; boundary=B"), Bytes::from(parts + "--B--\r\n"))
        };
        assert!(!read(file.to_string()).await.unwrap().1);
        for (v, expected) in [("true", true), ("false", false)] {
            for parts in [format!("{}{file}", flag(v)), format!("{file}{}", flag(v))] {
                let (up, keep) = read(parts).await.unwrap();
                assert_eq!((&up.data[..], keep), (&b"DATA"[..], expected));
            }
        }
        for v in ["", "1", "TRUE", "yes", "true "] {
            let err = read(format!("{file}{}", flag(v))).await.err().unwrap();
            assert!(err.detail.contains("keep_original"), "{v:?}: {}", err.detail);
        }
        assert!(read(flag("true")).await.err().unwrap().detail.contains("mancante"));
    }
}
