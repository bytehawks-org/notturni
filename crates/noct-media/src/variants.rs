//! Varianti responsive delle immagini di contenuto, generate all'upload.
//!
//! Dall'originale (PNG/JPEG/WEBP, mai le GIF: potrebbero essere animate) si ricavano versioni WebP
//! al 100% (limitato a [`MAX_BASE_WIDTH`]), 75%, 50% e 25% della larghezza, scartando quelle sotto
//! [`MIN_VARIANT_WIDTH`].
//!
//! Se il lato lungo dell'originale supera [`RESIZE_MAX_SIDE`], si salva una versione ridotta nello
//! stesso formato (senza metadati), salvo richiesta di conservare l'originale. Le immagini animate
//! (WebP, APNG) non si ricodificano mai e non hanno varianti. Le varianti si ricavano dal file che si salva.
//!
//! Il frontend non interroga nessun elenco: le dimensioni stanno nel nome dell'originale
//! (`{uuid}-{W}x{H}.{ext}`) e le larghezze delle varianti si ricalcolano con [`variant_widths`]
//! (stessa regola in `frontend/src/lib/responsive-image.ts`: vanno tenute allineate). Una variante è
//! `{uuid}-{W}x{H}-{w}.webp`. Le immagini senza dimensioni nel nome (precedenti a questa funzione,
//! GIF) non hanno varianti e si servono così come sono.

use crate::edit::Edit;
use image::{
    DynamicImage, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Limits,
    codecs::{jpeg::JpegEncoder, png},
    imageops::FilterType,
};
use std::io::Cursor;

pub const MAX_BASE_WIDTH: u32 = 2560;
pub const MIN_VARIANT_WIDTH: u32 = 320;
/// Qualità lossy WebP (0-100) delle varianti generate all'upload. 72 riduce il peso rispetto a 80 con
/// un calo visivo accettabile per il web. Vale solo per i nuovi upload: le varianti esistenti restano.
pub const WEBP_QUALITY: f32 = 72.0;
/// Oltre questa area una piccola immagine compressa può occupare gigabyte da decodificata.
pub const MAX_PIXELS: u64 = 60_000_000;
/// Lato lungo massimo (dopo l'orientamento EXIF) di un'immagine salvata senza `keep_original`.
pub const RESIZE_MAX_SIDE: u32 = 2500;
const RESIZED_JPEG_QUALITY: u8 = 88;
const RESIZED_WEBP_QUALITY: f32 = 90.0;

/// Larghezze (px) delle varianti WebP di un originale largo `width`, dalla più grande.
pub fn variant_widths(width: u32) -> Vec<u32> {
    let base = width.min(MAX_BASE_WIDTH);
    let mut out = vec![base];
    for (num, den) in [(3u64, 4u64), (1, 2), (1, 4)] {
        let w = (u64::from(base) * num / den) as u32;
        if w >= MIN_VARIANT_WIDTH && !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

pub struct Variant {
    pub width: u32,
    pub data: Vec<u8>,
}

pub struct Prepared {
    /// Dimensioni del file da salvare.
    pub width: u32,
    pub height: u32,
    /// File ridotto da salvare al posto dell'originale; `None`: i byte restano invariati.
    pub resized: Option<Vec<u8>>,
    pub variants: Vec<Variant>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PrepareError {
    /// L'immagine dichiara un'area oltre [`MAX_PIXELS`].
    TooLarge,
}

fn encode_webp(img: &DynamicImage, quality: f32) -> Option<Vec<u8>> {
    // `encode_simple`: `encode` va in panic se libwebp rifiuta l'immagine (lato oltre 16383 px)
    let encoded = if img.color().has_alpha() {
        let rgba = img.to_rgba8();
        webp::Encoder::from_rgba(&rgba, rgba.width(), rgba.height()).encode_simple(false, quality).ok()?.to_vec()
    } else {
        let rgb = img.to_rgb8();
        webp::Encoder::from_rgb(&rgb, rgb.width(), rgb.height()).encode_simple(false, quality).ok()?.to_vec()
    };
    (!encoded.is_empty()).then_some(encoded)
}

/// `true` per un WebP animato o un APNG: ricodificarli perderebbe l'animazione.
fn is_animated(data: &[u8]) -> bool {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        // chunk: lunghezza (BE), tipo, dati, CRC; `acTL` precede sempre il primo `IDAT`
        let mut rest = &data[8..];
        while let Some((head, tail)) = rest.split_first_chunk::<8>() {
            match &head[4..] {
                b"acTL" => return true,
                b"IDAT" => return false,
                _ => {}
            }
            let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
            let Some(next) = tail.get(len.saturating_add(4)..) else { return false };
            rest = next;
        }
    } else if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        // chunk: tipo, lunghezza (LE), dati allineati a 2 byte
        let mut rest = &data[12..];
        while let Some((head, tail)) = rest.split_first_chunk::<8>() {
            match &head[..4] {
                b"ANIM" | b"ANMF" => return true,
                b"VP8X" if tail.first().is_some_and(|flags| flags & 0x02 != 0) => return true,
                _ => {}
            }
            let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
            let Some(next) = tail.get(len.saturating_add(len & 1)..) else { return false };
            rest = next;
        }
    }
    false
}

/// Nuove dimensioni con il lato lungo pari a [`RESIZE_MAX_SIDE`]; `None` se non serve ridurre.
fn resized_dims(width: u32, height: u32) -> Option<(u32, u32)> {
    let long = width.max(height);
    if long <= RESIZE_MAX_SIDE {
        return None;
    }
    let scale = |side: u32| {
        let scaled = (u64::from(side) * u64::from(RESIZE_MAX_SIDE) + u64::from(long) / 2) / u64::from(long);
        (scaled as u32).max(1)
    };
    Some((scale(width), scale(height)))
}

/// Codifica il file ridotto nel formato di partenza. Nessun metadato (EXIF, GPS). Il profilo ICC
/// resta per PNG e JPEG, se descrive lo stesso spazio colore dei pixel scritti (un profilo CMYK su
/// pixel RGB falserebbe i colori); il WebP lossy lo perde.
fn encode_resized(img: &DynamicImage, format: ImageFormat, icc: Option<Vec<u8>>) -> Option<Vec<u8>> {
    let gray = !img.color().has_color();
    // byte 16..20 dell'intestazione ICC: spazio colore dei dati
    let space: &[u8] = if gray { b"GRAY" } else { b"RGB " };
    let icc = icc.filter(|p| p.get(16..20) == Some(space));
    let mut out = Vec::new();
    match format {
        ImageFormat::Jpeg => {
            let mut encoder = JpegEncoder::new_with_quality(&mut out, RESIZED_JPEG_QUALITY);
            if let Some(p) = icc {
                encoder.set_icc_profile(p).ok()?;
            }
            // JPEG: solo 8 bit, senza trasparenza
            let flat =
                if gray { DynamicImage::ImageLuma8(img.to_luma8()) } else { DynamicImage::ImageRgb8(img.to_rgb8()) };
            flat.write_with_encoder(encoder).ok()?;
        }
        ImageFormat::Png => {
            let mut encoder =
                png::PngEncoder::new_with_quality(&mut out, png::CompressionType::Default, png::FilterType::Adaptive);
            if let Some(p) = icc {
                encoder.set_icc_profile(p).ok()?;
            }
            img.write_with_encoder(encoder).ok()?;
        }
        ImageFormat::WebP => return encode_webp(img, RESIZED_WEBP_QUALITY),
        _ => return None,
    }
    Some(out)
}

struct Decoded {
    img: DynamicImage,
    format: ImageFormat,
    icc: Option<Vec<u8>>,
}

enum Source {
    Still(Decoded),
    Animated,
    Undecodable,
}

/// Decodifica un'immagine fissa applicando l'orientamento EXIF, come fa il browser con l'originale.
fn decode(data: &[u8]) -> Result<Source, PrepareError> {
    let open = || ImageReader::new(Cursor::new(data)).with_guessed_format().ok();
    let (w0, h0) = match open().and_then(|r| r.into_dimensions().ok()) {
        Some(d) => d,
        None => return Ok(Source::Undecodable),
    };
    if u64::from(w0) * u64::from(h0) > MAX_PIXELS {
        return Err(PrepareError::TooLarge);
    }
    // le varianti conterrebbero un solo fotogramma: un'animazione resta com'è, senza varianti
    if is_animated(data) {
        return Ok(Source::Animated);
    }
    let Some(mut reader) = open() else { return Ok(Source::Undecodable) };
    let Some(format) = reader.format() else { return Ok(Source::Undecodable) };
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_PIXELS * 8);
    reader.limits(limits);
    let Ok(mut decoder) = reader.into_decoder() else { return Ok(Source::Undecodable) };
    let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let icc = decoder.icc_profile().ok().flatten();
    let Ok(mut img) = DynamicImage::from_decoder(decoder) else { return Ok(Source::Undecodable) };
    img.apply_orientation(orientation);

    if img.width() == 0 || img.height() == 0 {
        return Ok(Source::Undecodable);
    }
    Ok(Source::Still(Decoded { img, format, icc }))
}

/// Varianti WebP dell'immagine che si salva; `None` se una codifica fallisce.
fn encode_variants(img: &DynamicImage) -> Option<Vec<Variant>> {
    let (width, height) = (img.width(), img.height());
    variant_widths(width)
        .into_iter()
        .map(|w| {
            let encoded = if w == width {
                encode_webp(img, WEBP_QUALITY)
            } else {
                let h = ((u64::from(height) * u64::from(w) / u64::from(width)) as u32).max(1);
                encode_webp(&img.resize_exact(w, h, FilterType::Lanczos3), WEBP_QUALITY)
            };
            encoded.map(|data| Variant { width: w, data })
        })
        .collect()
}

/// Decodifica (applicando l'orientamento EXIF), riduce l'immagine se serve e genera le varianti.
/// `Ok(None)` se il file è animato, non si decodifica o non si ricodifica: resta l'originale, senza
/// varianti.
/// Operazione pesante in CPU e memoria: da chiamare fuori dal thread del runtime.
pub fn prepare(data: &[u8], keep_original: bool) -> Result<Option<Prepared>, PrepareError> {
    let Source::Still(Decoded { mut img, format, icc }) = decode(data)? else { return Ok(None) };
    let mut resized = None;
    if !keep_original && let Some((w, h)) = resized_dims(img.width(), img.height()) {
        // la riassegnazione libera subito i pixel a piena risoluzione
        img = img.resize_exact(w, h, FilterType::Lanczos3);
        match encode_resized(&img, format, icc) {
            Some(bytes) => resized = Some(bytes),
            None => return Ok(None),
        }
    }
    let (width, height) = (img.width(), img.height());
    Ok(encode_variants(&img).map(|variants| Prepared { width, height, resized, variants }))
}

#[derive(Debug, PartialEq, Eq)]
pub enum EditError {
    TooLarge,
    Animated,
    Undecodable,
    /// The crop is smaller than one pixel.
    EmptyCrop,
    Encoding,
}

/// Applies `edit` to a still image and encodes the copy in the source format, without metadata.
/// The result always carries the main file in `resized`; it is limited to [`RESIZE_MAX_SIDE`].
/// CPU and memory heavy: call it outside the runtime thread.
pub fn render_edit(data: &[u8], edit: &Edit) -> Result<Prepared, EditError> {
    let Decoded { img, format, icc } = match decode(data) {
        Ok(Source::Still(decoded)) => decoded,
        Ok(Source::Animated) => return Err(EditError::Animated),
        Ok(Source::Undecodable) => return Err(EditError::Undecodable),
        Err(PrepareError::TooLarge) => return Err(EditError::TooLarge),
    };
    let mut img = edit.apply(img).ok_or(EditError::EmptyCrop)?;
    if let Some((w, h)) = resized_dims(img.width(), img.height()) {
        img = img.resize_exact(w, h, FilterType::Lanczos3);
    }
    let main = encode_resized(&img, format, icc).ok_or(EditError::Encoding)?;
    let variants = encode_variants(&img).ok_or(EditError::Encoding)?;
    Ok(Prepared { width: img.width(), height: img.height(), resized: Some(main), variants })
}

/// Chiave di una variante dalla chiave dell'originale `…/{uuid}-{W}x{H}.{ext}`.
pub fn variant_key(original_key: &str, width: u32) -> Option<String> {
    let (stem, _ext) = original_key.rsplit_once('.')?;
    parse_dims(stem)?;
    Some(format!("{stem}-{width}.webp"))
}

/// Tutte le chiavi delle varianti attese per un originale; vuoto se non ne ha.
pub fn variant_keys(original_key: &str) -> Vec<String> {
    let Some((stem, _)) = original_key.rsplit_once('.') else { return Vec::new() };
    let Some((w, _)) = parse_dims(stem) else { return Vec::new() };
    variant_widths(w).into_iter().filter_map(|vw| variant_key(original_key, vw)).collect()
}

/// `…-{W}x{H}` → (W, H).
fn parse_dims(stem: &str) -> Option<(u32, u32)> {
    let tail = stem.rsplit('/').next()?;
    let dims = tail.rsplit_once('-')?.1;
    let (w, h) = dims.split_once('x')?;
    let (w, h) = (w.parse::<u32>().ok()?, h.parse::<u32>().ok()?);
    (w > 0 && h > 0).then_some((w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_follow_the_percentage_steps_and_drop_the_tiny_ones() {
        assert_eq!(variant_widths(2400), [2400, 1800, 1200, 600]);
        assert_eq!(variant_widths(4000), [2560, 1920, 1280, 640]);
        assert_eq!(variant_widths(800), [800, 600, 400]);
        assert_eq!(variant_widths(400), [400]);
        assert_eq!(variant_widths(100), [100]);
    }

    #[test]
    fn keys_carry_the_dimensions_of_the_original() {
        let k = "notturni/userdata/o/b/media/4f0c-2400x1600.png";
        assert_eq!(variant_key(k, 1200).as_deref(), Some("notturni/userdata/o/b/media/4f0c-2400x1600-1200.webp"));
        assert_eq!(variant_keys(k).len(), 4);
        // senza dimensioni (immagini precedenti, GIF) nessuna variante
        assert!(variant_keys("notturni/userdata/o/b/media/4f0c.png").is_empty());
        assert!(variant_key("x/4f0c-abc.png", 100).is_none());
    }

    #[test]
    fn a_small_png_gets_webp_variants_with_the_right_sizes() {
        let img = DynamicImage::new_rgb8(800, 400);
        let mut png = Vec::new();
        img.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let p = prepare(&png, false).unwrap().unwrap();
        assert_eq!((p.width, p.height), (800, 400));
        assert_eq!(p.variants.iter().map(|v| v.width).collect::<Vec<_>>(), [800, 600, 400]);
        assert!(p.variants.iter().all(|v| v.data.starts_with(b"RIFF") && &v.data[8..12] == b"WEBP"));
    }

    #[test]
    fn lower_webp_quality_gives_smaller_variants_with_the_same_size() {
        // pixel deterministici con dettaglio, generati qui: nessun file esterno
        let img = DynamicImage::ImageRgb8(image::RgbImage::from_fn(640, 480, |x, y| {
            image::Rgb([(x * 7 % 256) as u8, (y * 11 % 256) as u8, ((x ^ y) * 3 % 256) as u8])
        }));
        let old = encode_webp(&img, 80.0).unwrap();
        let new = encode_webp(&img, WEBP_QUALITY).unwrap();
        assert!(new.len() < old.len(), "old {} new {}", old.len(), new.len());
        assert_eq!(dims(&new), (640, 480));
        assert_eq!(dims(&old), (640, 480));
    }

    #[test]
    fn garbage_is_left_alone() {
        assert!(prepare(b"not an image", false).unwrap().is_none());
    }

    fn encoded(img: &DynamicImage, format: ImageFormat) -> Vec<u8> {
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), format).unwrap();
        out
    }

    fn dims(data: &[u8]) -> (u32, u32) {
        ImageReader::new(Cursor::new(data)).with_guessed_format().unwrap().into_dimensions().unwrap()
    }

    #[test]
    fn a_large_image_is_resized_in_its_own_format() {
        let img = DynamicImage::new_rgb8(3000, 300);
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
            let data = encoded(&img, format);
            let p = prepare(&data, false).unwrap().unwrap();
            assert_eq!((p.width, p.height), (2500, 250), "{format:?}");
            let main = p.resized.expect("ridotta");
            assert_eq!(image::guess_format(&main).unwrap(), format);
            assert_eq!(dims(&main), (2500, 250));
            assert_eq!(p.variants.iter().map(|v| v.width).collect::<Vec<_>>(), [2500, 1875, 1250, 625]);

            let kept = prepare(&data, true).unwrap().unwrap();
            assert_eq!((kept.width, kept.height, kept.resized.is_none()), (3000, 300, true));
        }
    }

    #[test]
    fn up_to_the_limit_the_bytes_are_left_alone() {
        for (w, h) in [(2500, 100), (100, 2500), (800, 400)] {
            let p = prepare(&encoded(&DynamicImage::new_rgb8(w, h), ImageFormat::Png), false).unwrap().unwrap();
            assert_eq!((p.width, p.height, p.resized.is_none()), (w, h, true));
        }
    }

    #[test]
    fn a_portrait_image_is_limited_on_its_height() {
        let data = encoded(&DynamicImage::new_rgba8(200, 5000), ImageFormat::Png);
        let p = prepare(&data, false).unwrap().unwrap();
        assert_eq!((p.width, p.height), (100, 2500));
        assert_eq!(dims(&p.resized.unwrap()), (100, 2500));
        assert_eq!(resized_dims(100_000, 1), Some((2500, 1)));
    }

    #[test]
    fn exif_rotation_is_applied_and_metadata_is_dropped() {
        let jpeg = encoded(&DynamicImage::new_rgb8(3000, 600), ImageFormat::Jpeg);
        // APP1 EXIF con il solo tag Orientation = 6 (rotazione di 90 gradi)
        let mut data = jpeg[..2].to_vec();
        data.extend_from_slice(b"\xFF\xE1\x00\x22Exif\0\0II*\0\x08\0\0\0\x01\0");
        data.extend_from_slice(b"\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0");
        data.extend_from_slice(&jpeg[2..]);
        let p = prepare(&data, false).unwrap().unwrap();
        assert_eq!((p.width, p.height), (500, 2500));
        let main = p.resized.unwrap();
        assert_eq!(dims(&main), (500, 2500));
        assert!(!main.windows(4).any(|w| w == b"Exif"));
    }

    #[test]
    fn the_icc_profile_survives_only_if_it_matches_the_pixels() {
        let img = DynamicImage::new_rgb8(10, 10);
        for format in [ImageFormat::Png, ImageFormat::Jpeg] {
            for (space, kept) in [(b"RGB ", true), (b"CMYK", false)] {
                let mut icc = vec![0u8; 128];
                icc[16..20].copy_from_slice(space);
                let out = encode_resized(&img, format, Some(icc.clone())).unwrap();
                let mut decoder =
                    ImageReader::new(Cursor::new(out)).with_guessed_format().unwrap().into_decoder().unwrap();
                assert_eq!(decoder.icc_profile().unwrap(), kept.then_some(icc), "{format:?}");
            }
        }
    }

    #[test]
    fn an_animated_png_is_never_reencoded() {
        let png = encoded(&DynamicImage::new_rgb8(3000, 100), ImageFormat::Png);
        assert!(!is_animated(&png));
        // `acTL` (2 fotogrammi) subito dopo IHDR, che termina al byte 33
        let mut apng = png[..33].to_vec();
        apng.extend_from_slice(b"\0\0\0\x08acTL\0\0\0\x02\0\0\0\0\xf3\x8d\x93\x70");
        apng.extend_from_slice(&png[33..]);
        assert!(is_animated(&apng));
        assert!(prepare(&apng, false).unwrap().is_none());
    }

    #[test]
    fn an_edit_is_limited_in_size_and_refuses_what_it_cannot_keep() {
        let edit = Edit { rotate: 90, ..Edit::default() };
        let png = encoded(&DynamicImage::new_rgb8(3000, 300), ImageFormat::Png);
        let p = render_edit(&png, &edit).unwrap();
        assert_eq!((p.width, p.height), (250, 2500));
        assert_eq!(dims(&p.resized.unwrap()), (250, 2500));
        assert_eq!(render_edit(b"not an image", &edit).err(), Some(EditError::Undecodable));
        let mut apng = png[..33].to_vec();
        apng.extend_from_slice(b"\0\0\0\x08acTL\0\0\0\x02\0\0\0\0\xf3\x8d\x93\x70");
        apng.extend_from_slice(&png[33..]);
        assert_eq!(render_edit(&apng, &edit).err(), Some(EditError::Animated));
    }

    #[test]
    fn an_animated_webp_is_never_reencoded() {
        fn chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
            let mut c = [kind, &(data.len() as u32).to_le_bytes(), data].concat();
            c.resize(c.len() + (data.len() & 1), 0);
            c
        }
        let still = encoded(&DynamicImage::new_rgb8(3000, 100), ImageFormat::WebP);
        assert!(!is_animated(&still));
        // canvas 3000x100: larghezza e altezza meno uno, 24 bit
        let size = [0xB7, 0x0B, 0, 99, 0, 0];
        let frame = [&[0u8; 6][..], &size, &[100, 0, 0, 0], &still[12..]].concat();
        let body = [
            b"WEBP".to_vec(),
            chunk(b"VP8X", &[&[0x02, 0, 0, 0][..], &size].concat()),
            chunk(b"ANIM", &[0; 6]),
            chunk(b"ANMF", &frame),
        ]
        .concat();
        let animated = chunk(b"RIFF", &body);
        assert!(is_animated(&animated));
        assert!(prepare(&animated, false).unwrap().is_none());
    }
}
