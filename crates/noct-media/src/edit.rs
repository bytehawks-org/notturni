//! Server-side image edits (rotate, flip, crop): request parsing and the pure pixel transform.

use image::DynamicImage;
use noct_core::JsonMap;
use serde_json::Value;

/// Tolerance for `x + width` and `y + height`: decimal fractions do not add up exactly in `f64`.
const EPSILON: f64 = 1e-9;

/// Crop area as fractions (0..1) of the image after orientation, rotation and flips.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Edit {
    /// Clockwise degrees: 0, 90, 180 or 270.
    pub rotate: u16,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
    /// `None` also for a crop that covers the whole image.
    pub crop: Option<Crop>,
}

impl Edit {
    /// Reads the operations from the raw JSON body: an absent field is a no-op, while `null` or a
    /// wrong type is an error. At least one operation must change the image.
    pub fn parse(body: &JsonMap) -> Result<Self, &'static str> {
        let rotate = match body.get("rotate") {
            None => 0,
            Some(v) => v
                .as_u64()
                .and_then(|n| u16::try_from(n).ok())
                .filter(|n| matches!(n, 0 | 90 | 180 | 270))
                .ok_or("`rotate` deve essere 0, 90, 180 o 270.")?,
        };
        let edit = Self {
            rotate,
            flip_horizontal: flag(body, "flip_horizontal").ok_or("`flip_horizontal` deve essere `true` o `false`.")?,
            flip_vertical: flag(body, "flip_vertical").ok_or("`flip_vertical` deve essere `true` o `false`.")?,
            crop: match body.get("crop") {
                None => None,
                Some(v) => Some(parse_crop(v)?).filter(|c| *c != Crop { x: 0.0, y: 0.0, width: 1.0, height: 1.0 }),
            },
        };
        if edit == Self::default() {
            return Err("Indicare almeno una modifica (rotazione, ribaltamento o ritaglio).");
        }
        Ok(edit)
    }

    /// Applies rotation, flips and crop, in this order, to an already EXIF-oriented image.
    /// `None` if the crop is smaller than one pixel.
    pub fn apply(&self, img: DynamicImage) -> Option<DynamicImage> {
        let mut img = match self.rotate {
            90 => img.rotate90(),
            180 => img.rotate180(),
            270 => img.rotate270(),
            _ => img,
        };
        if self.flip_horizontal {
            img = img.fliph();
        }
        if self.flip_vertical {
            img = img.flipv();
        }
        let Some(c) = self.crop else { return Some(img) };
        let (x, width) = span(c.x, c.width, img.width())?;
        let (y, height) = span(c.y, c.height, img.height())?;
        Some(img.crop_imm(x, y, width, height))
    }
}

/// Optional boolean field: absent is `false`; `None` for any non-boolean value.
pub fn flag(body: &JsonMap, name: &str) -> Option<bool> {
    body.get(name).map_or(Some(false), Value::as_bool)
}

fn parse_crop(value: &Value) -> Result<Crop, &'static str> {
    let number = |name: &str| {
        value
            .get(name)
            .and_then(Value::as_f64)
            .filter(|n| n.is_finite())
            .ok_or("`crop` richiede i numeri x, y, width e height.")
    };
    let c = Crop { x: number("x")?, y: number("y")?, width: number("width")?, height: number("height")? };
    let inside = |start: f64, len: f64| start >= 0.0 && len > 0.0 && start + len <= 1.0 + EPSILON;
    if !inside(c.x, c.width) || !inside(c.y, c.height) {
        return Err("Il ritaglio deve stare dentro l'immagine (frazioni da 0 a 1).");
    }
    Ok(c)
}

/// Pixel start and length of a fractional interval over `side` pixels. Both edges are rounded, so
/// adjacent crops neither overlap nor leave gaps.
fn span(start: f64, len: f64, side: u32) -> Option<(u32, u32)> {
    // the float to integer cast saturates; `min` keeps the edge inside the image
    let pixel = |fraction: f64| ((fraction * f64::from(side)).round() as u32).min(side);
    let first = pixel(start);
    let length = pixel(start + len).checked_sub(first)?;
    (length > 0).then_some((first, length))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{GrayImage, Luma};
    use serde_json::json;

    /// 3x2 image with pixels `[1 2 3] / [4 5 6]`.
    fn numbered() -> DynamicImage {
        DynamicImage::ImageLuma8(GrayImage::from_fn(3, 2, |x, y| Luma([(y * 3 + x + 1) as u8])))
    }

    fn rows(body: Value) -> Vec<Vec<u8>> {
        let img = Edit::parse(body.as_object().unwrap()).unwrap().apply(numbered()).unwrap().to_luma8();
        img.rows().map(|row| row.map(|p| p.0[0]).collect()).collect()
    }

    #[test]
    fn each_operation_moves_the_pixels_as_expected() {
        assert_eq!(rows(json!({"rotate": 90})), [[4, 1], [5, 2], [6, 3]]);
        assert_eq!(rows(json!({"rotate": 180})), [[6, 5, 4], [3, 2, 1]]);
        assert_eq!(rows(json!({"rotate": 270})), [[3, 6], [2, 5], [1, 4]]);
        assert_eq!(rows(json!({"flip_horizontal": true})), [[3, 2, 1], [6, 5, 4]]);
        assert_eq!(rows(json!({"flip_vertical": true})), [[4, 5, 6], [1, 2, 3]]);
        let third = 1.0 / 3.0;
        assert_eq!(rows(json!({"crop": {"x": third, "y": 0.5, "width": 2.0 * third, "height": 0.5}})), [[5, 6]]);
    }

    #[test]
    fn the_order_is_rotate_then_flip_then_crop() {
        // rotate 90 gives [4 1] / [5 2] / [6 3]; flipping first would give a different result
        assert_eq!(rows(json!({"rotate": 90, "flip_horizontal": true})), [[1, 4], [2, 5], [3, 6]]);
        let crop = json!({"x": 0, "y": 0, "width": 0.5, "height": 1.0 / 3.0});
        assert_eq!(rows(json!({"rotate": 90, "flip_horizontal": true, "crop": crop})), [[1]]);
        assert_eq!(rows(json!({"rotate": 90, "flip_vertical": true, "crop": crop})), [[6]]);
    }

    #[test]
    fn a_crop_smaller_than_one_pixel_is_refused() {
        let edit = Edit { crop: Some(Crop { x: 0.0, y: 0.0, width: 0.1, height: 1.0 }), ..Edit::default() };
        assert!(edit.apply(numbered()).is_none());
    }

    #[test]
    fn invalid_or_ineffective_operations_are_refused() {
        let crop = |x: Value, w: Value| json!({"crop": {"x": x, "y": 0, "width": w, "height": 1}});
        for body in [
            json!({}),
            json!({"rotate": 0, "flip_horizontal": false}),
            crop(json!(0), json!(1)),
            json!({"rotate": 45}),
            json!({"rotate": -90}),
            json!({"rotate": 90.0}),
            json!({"rotate": "90"}),
            json!({"rotate": null}),
            json!({"rotate": 65626}),
            json!({"flip_horizontal": 1}),
            json!({"rotate": 90, "flip_vertical": "true"}),
            json!({"rotate": 90, "crop": null}),
            json!({"crop": [0, 0, 1, 1]}),
            json!({"crop": {"x": 0, "y": 0, "width": 0.5}}),
            crop(json!("0"), json!(0.5)),
            crop(json!(-0.1), json!(0.5)),
            crop(json!(0.6), json!(0.5)),
            crop(json!(0), json!(0)),
            crop(json!(0), json!(-0.5)),
            crop(json!(0), json!(1e300)),
        ] {
            assert!(Edit::parse(body.as_object().unwrap()).is_err(), "{body}");
        }
        // decimal fractions that add up to 1 are inside the bounds
        assert!(Edit::parse(crop(json!(0.7), json!(0.3)).as_object().unwrap()).is_ok());
    }
}
