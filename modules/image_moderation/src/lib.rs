//! Automatic image moderation.
//!
//! The module is the switch: with the module active, `media` classifies each uploaded image with the
//! servizio `moderation/` (`NOCT_MODERATION_SERVICE_URL`, soglia in `platform_config.moderation_threshold`)
//! and marks it as sensitive; off (or without a service URL), no classification. The HTTP client is
//! in `noct_http::Moderation` and always fails "open": an unreachable service does not block an upload.

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));
