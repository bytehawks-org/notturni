use crate::ApiError;

/// Converts a sqlx error into an HTTP response. `conflicts` maps the name of a
/// violated unique constraint to the `(status, message)` declared in the manifest.
pub fn map_db_error(err: sqlx::Error, conflicts: &[(&str, u16, &str)]) -> ApiError {
    if let sqlx::Error::Database(db) = &err {
        match db.code().as_deref() {
            Some("23505") => {
                let constraint = db.constraint().unwrap_or_default();
                return match conflicts.iter().find(|(c, _, _)| *c == constraint) {
                    Some((_, status, message)) => ApiError::new(*status, *message),
                    None => ApiError::conflict(crate::tr!("core.duplicate_resource")),
                };
            }
            Some("23503") => return ApiError::bad_request(crate::tr!("core.bad_reference")),
            Some("22001") => return ApiError::bad_request(crate::tr!("core.value_too_long")),
            _ => {}
        }
    }
    ApiError::internal(err)
}
