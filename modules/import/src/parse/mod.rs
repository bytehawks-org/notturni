//! Readers of the supported files. Each returns the items in the order of the file: the job
//! relies on it to resume after an interruption.

pub mod generic;
pub mod ghost;
pub mod wordpress;
pub mod xml;

use crate::model::{Format, Mapping, Options, Parsed};
use serde_json::Value;

/// Effective mapping of a format: the one sent, or the preset. `None` for WordPress and Ghost,
/// and for a generic file sent without a mapping (the preview then lists only its fields).
pub fn mapping_for(format: Format, sent: Option<&Value>) -> Result<Option<Mapping>, String> {
    if !format.is_mapped() {
        return Ok(None);
    }
    sent.filter(|v| !v.is_null()).cloned().or_else(|| format.preset()).map(|v| Mapping::from_json(&v)).transpose()
}

/// Number of records and fields of a generic file, read without a mapping.
pub fn fields(data: &[u8], format: Format, options: &Options) -> Result<(usize, Vec<String>), String> {
    generic::fields(&String::from_utf8_lossy(data), format, options)
}

/// Reads the whole file. The error is the reader's message, without content of the file.
pub fn read(data: &[u8], format: Format, mapping: Option<&Mapping>, options: &Options) -> Result<Parsed, String> {
    let text = String::from_utf8_lossy(data);
    match (format, mapping) {
        (Format::WordPress, _) => wordpress::parse(&text, options),
        (Format::Ghost, _) => ghost::parse(&text, options),
        (_, Some(m)) => generic::parse(&text, format, m, options),
        (_, None) => Err(noct_core::tr!("import.mapping_title_missing")),
    }
}
