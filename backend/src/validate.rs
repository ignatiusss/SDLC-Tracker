//! Input validation for projects/tasks/settings (SRS FR-002, FR-003,
//! FR-008, OQ-017/ADR-014).
//!
//! Every function answers one question — "is this value allowed?" — and
//! collects ALL problems instead of stopping at the first, so the client
//! can show every field error in one round trip (API spec: 422 `details[]`
//! lists every violated field, no fail-fast).

use crate::errors::FieldError;

/// Task/project status + category + priority value sets
/// (same strings as the CHECK constraints in `migrations/0001_init.sql`).
pub const TASK_STATUSES: [&str; 6] = [
    "TODO",
    "IN_PROGRESS",
    "IN_REVIEW",
    "BLOCKED",
    "COMPLETED",
    "CANCELLED",
];
pub const TASK_CATEGORIES: [&str; 6] = [
    "FEATURE",
    "BUG_FIX",
    "ENHANCEMENT",
    "MAINTENANCE",
    "RESEARCH",
    "DOCUMENTATION",
];
pub const PRIORITIES: [&str; 4] = ["LOW", "MEDIUM", "HIGH", "CRITICAL"];
pub const PROJECT_STATUSES: [&str; 4] = ["ACTIVE", "ON_HOLD", "ARCHIVED", "COMPLETED"];
pub const SETTINGS_KEYS: [&str; 2] = ["theme", "default_report_format"];
pub const THEMES: [&str; 2] = ["dark", "light"];
pub const REPORT_FORMATS: [&str; 3] = ["pdf", "xlsx", "markdown"];

/// Validate a project create/update body. Returns the list of problems
/// (empty = valid).
pub fn validate_project(
    name: &str,
    description: &str,
    repository_url: &str,
    status: &str,
) -> Vec<FieldError> {
    let mut errors: Vec<FieldError> = Vec::new();

    let trimmed_name = name.trim();
    if trimmed_name.is_empty() || trimmed_name.len() > 120 {
        errors.push(field("name", "must be 1–120 characters"));
    }
    if description.len() > 2000 {
        errors.push(field("description", "must be at most 2000 characters"));
    }
    // Repository URL: a plain link we never fetch. Allowed forms:
    // http(s)://… or git@… (SRS FR-002).
    if !repository_url.is_empty()
        && !(repository_url.starts_with("http://")
            || repository_url.starts_with("https://")
            || repository_url.starts_with("git@"))
    {
        errors.push(field(
            "repository_url",
            "must start with http://, https:// or git@",
        ));
    }
    if !PROJECT_STATUSES.contains(&status) {
        errors.push(field(
            "status",
            "must be one of ACTIVE, ON_HOLD, ARCHIVED, COMPLETED",
        ));
    }
    errors
}

/// A task documentation URL must be http(s) only (SRS FR-003).
pub fn is_valid_doc_url(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

/// Git branch reference (SRS FR-008): manual text, 1–100 chars AFTER
/// trimming, characters `[A-Za-z0-9/._-]`. No repository access, no
/// naming restrictions beyond this.
pub fn validate_git_branch(value: &str) -> Result<(), &'static str> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(()); // blank = no reference, stored as ""
    }
    if trimmed.len() > 100 {
        return Err("git_branch must be 1–100 characters");
    }
    let allowed = trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-'));
    if !allowed {
        return Err("git_branch may only contain letters, digits, / . _ -");
    }
    Ok(())
}

/// Commit hash (OQ-017 resolved / ADR-014): STRICT hex `[0-9a-fA-F]{1,64}`
/// after trimming whitespace. Short hashes allowed (SHA-1 = 40, SHA-256 =
/// 64). Empty = no reference → NULL. Existence is NEVER verified.
pub fn validate_commit_hash(value: &str) -> Result<Option<String>, &'static str> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.len() > 64 {
        return Err("commit_hash must be 1–64 characters (hex)");
    }
    // `is_ascii_hexdigit` is exactly the 0-9 a-f A-F set we need —
    // one call instead of a hand-written range match (clippy:
    // `manual_is_ascii_check`).
    let is_hex = trimmed.bytes().all(|b| b.is_ascii_hexdigit());
    if !is_hex {
        return Err("commit_hash must contain only hex characters (0-9, a-f, A-F)");
    }
    Ok(Some(trimmed.to_string()))
}

/// Business dates are `YYYY-MM-DD` calendar dates (SRS glossary).
/// Format check + range sanity (no calendar library needed in Phase 2).
pub fn is_valid_date(value: &str) -> bool {
    let parts: Vec<&str> = value.split('-').collect();
    if parts.len() != 3 {
        return false;
    }
    let year: i32 = match parts[0].parse() {
        Ok(y) => y,
        Err(_) => return false,
    };
    let month: u32 = match parts[1].parse() {
        Ok(m) => m,
        Err(_) => return false,
    };
    let day: u32 = match parts[2].parse() {
        Ok(d) => d,
        Err(_) => return false,
    };
    (2000..=2100).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day)
}

/// A work-log / log-filter period (used by later phases too).
pub fn is_valid_period(from: &str, to: &str) -> bool {
    is_valid_date(from) && is_valid_date(to) && from <= to
}

fn field(name: &str, reason: &str) -> FieldError {
    FieldError {
        field: name.to_string(),
        reason: reason.to_string(),
    }
}

/// Today's local calendar date as `YYYY-MM-DD` (overdue + weekly-window
/// calculations, SRS A-01/A-09: "today" = the host's local date).
///
/// `chrono::Local::now()` reads the OS time zone, so the value is the
/// user's own day. (Phase 2 note: a hand-rolled civil-date algorithm was
/// tried first and got the leap-year math wrong; `chrono` is a maintained
///, well-tested crate, so we use it.)
pub fn today_local() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// `days_ago_date(n)` → the `YYYY-MM-DD` string of today minus n days
/// (used for the dashboard's 7-day window, SRS FR-001).
pub fn days_ago_date(n: i64) -> String {
    (chrono::Local::now() - chrono::Duration::days(n))
        .format("%Y-%m-%d")
        .to_string()
}

/// A work log's shared field rules (SRS FR-005):
///
/// - `activity_date`: valid `YYYY-MM-DD` calendar date (future OK — planning)
/// - `description`: trimmed, at most 2000 characters (0 allowed = empty)
/// - `duration_minutes`: integer, 1–1440 (one day per log)
///
/// Collects ALL problems (no fail-fast) and returns them.
pub fn validate_work_log_fields(
    activity_date: &str,
    description: &str,
    duration_minutes: i64,
) -> Vec<FieldError> {
    let mut errors = Vec::new();
    if !is_valid_date(activity_date) {
        errors.push(FieldError {
            field: "activity_date".into(),
            reason: "must be a valid YYYY-MM-DD date".into(),
        });
    }
    let trimmed_description = description.trim();
    if trimmed_description.len() > 2000 {
        errors.push(FieldError {
            field: "description".into(),
            reason: "must be at most 2000 characters".into(),
        });
    }
    if !(1..=1440).contains(&duration_minutes) {
        errors.push(FieldError {
            field: "duration_minutes".into(),
            reason: "must be between 1 and 1440".into(),
        });
    }
    errors
}

// ------------------------------------------------------------------
// Phase 3 — attachments (SRS FR-007, NFR-012)
// ------------------------------------------------------------------

/// Allowed upload extensions (SRS FR-007, A-07). Compared lowercased.
pub const ALLOWED_EXTENSIONS: [&str; 13] = [
    "png", "jpg", "jpeg", "gif", "webp", "pdf", "md", "txt", "csv", "xlsx", "docx", "pptx", "zip",
];

/// MIME type for each allowed extension. We derive the type from the
/// (validated) extension instead of trusting the client's
/// `Content-Type` header (SRS FR-007: never trust client metadata).
pub fn content_type_for_extension(ext: &str) -> Option<&'static str> {
    match ext {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "pdf" => Some("application/pdf"),
        "md" => Some("text/markdown"),
        "txt" => Some("text/plain"),
        "csv" => Some("text/csv"),
        "xlsx" => Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        "docx" => Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
        "pptx" => Some("application/vnd.openxmlformats-officedocument.presentationml.presentation"),
        "zip" => Some("application/zip"),
        _ => None,
    }
}

/// The client-supplied original filename, kept as metadata only.
/// Strips path components (Windows/Unix separators) and control
/// characters so the name can never steer a filesystem path.
pub fn sanitize_filename(name: &str) -> String {
    let last_component = name
        .rsplit(['/', '\\'])
        .next()
        .filter(|component| !component.is_empty())
        .unwrap_or(name);
    last_component
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

/// UUID v4 for on-disk storage keys (`<task_id>/<uuid4><ext>`),
/// generated from OS entropy (`/dev/urandom`) — no extra dependency,
/// and the randomness is what makes path traversal structurally
/// impossible: the name we write is never derived from user input.
pub fn new_storage_key(task_id: i64, extension: &str) -> String {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut file| std::io::Read::read_exact(&mut file, &mut bytes))
        .expect("read OS randomness (storage key)");
    // RFC 4122 version/variant bits.
    bytes[6] = (bytes[6] & 0x0f) | 0x40; // version 4
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // variant 1
    let uuid = hex4(&bytes);
    format!("{task_id}/{uuid}.{extension}")
}

/// Encode 16 bytes as a 32-character lowercase hex string.
fn hex4(bytes: &[u8; 16]) -> String {
    let mut out = String::with_capacity(32);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_hash_accepts_valid_hex_in_all_shapes() {
        assert_eq!(validate_commit_hash("a"), Ok(Some("a".into())));
        assert_eq!(validate_commit_hash("9F2C1AB"), Ok(Some("9F2C1AB".into())));
        // 40-char SHA-1 and 64-char SHA-256
        assert!(validate_commit_hash("a1b2c3d4e5f678901234567890123456789012345678").is_ok());
        let sha256 = "a1b2".repeat(16);
        assert!(validate_commit_hash(&sha256).is_ok());
        // whitespace is trimmed first
        assert_eq!(
            validate_commit_hash("  9f2c1ab  "),
            Ok(Some("9f2c1ab".into()))
        );
        // empty = NULL
        assert_eq!(validate_commit_hash(""), Ok(None));
        assert_eq!(validate_commit_hash("   "), Ok(None));
    }

    #[test]
    fn commit_hash_rejects_invalid_values() {
        assert!(validate_commit_hash("xyz123").is_err());
        assert!(validate_commit_hash("abc-123").is_err());
        assert!(validate_commit_hash("commit123").is_err());
        let too_long = "a".repeat(65);
        assert!(validate_commit_hash(&too_long).is_err());
    }

    #[test]
    fn branch_rules_are_lenient_and_bounded() {
        assert!(validate_git_branch("feature/login-v2").is_ok());
        assert!(validate_git_branch("  main  ").is_ok()); // trimmed
        let long = "a".repeat(101);
        assert!(validate_git_branch(&long).is_err());
        assert!(validate_git_branch("main (wip)").is_err()); // space not allowed
    }

    #[test]
    fn date_and_period_rules() {
        assert!(is_valid_date("2026-12-03"));
        assert!(!is_valid_date("2026-13-01"));
        assert!(!is_valid_date("03/12/2026"));
        assert!(is_valid_period("2026-12-01", "2026-12-31"));
        assert!(!is_valid_period("2026-12-31", "2026-12-01"));
    }

    #[test]
    fn today_and_days_ago_are_well_formed_dates() {
        assert!(is_valid_date(&today_local()));
        assert!(is_valid_date(&days_ago_date(0)));
        assert!(is_valid_date(&days_ago_date(6)));
        // days_ago_date(n) must be n days before days_ago_date(0).
        assert!(days_ago_date(6) < days_ago_date(0));
        assert!(days_ago_date(0) <= today_local());
    }
}
