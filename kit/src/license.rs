//! License keys, the scheme shared by every Glowing Cat app:
//!
//! ```text
//! key = HMAC-SHA256(salt, email.to_lowercase().trim())
//!         -> hex, first 16 chars, uppercased, shown as XXXX-XXXX-XXXX-XXXX
//! ```
//!
//! The salt is each app's secret. It is never stored in this crate: apps pass
//! their own (from their git-ignored `license.rs`).

use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

/// The expected 16-character key (no dashes, uppercase) for an email address.
pub fn expected_key(salt: &str, email: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(salt.as_bytes()).expect("HMAC accepts any key length");
    mac.update(email.to_lowercase().trim().as_bytes());
    let digest = mac.finalize().into_bytes();
    let hex = digest
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    hex[..16].to_uppercase()
}

/// Show a key as `XXXX-XXXX-XXXX-XXXX` (keeps up to 16 letters and digits).
pub fn format_key(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(16)
        .collect::<String>()
        .to_uppercase();
    clean
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("-")
}

/// A key without dashes or spaces, uppercased.
pub fn normalize_key(key: &str) -> String {
    key.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_uppercase()
}

/// Whether `key` is a valid license for `email` under `salt`. Dashes, spaces
/// and letter case in the key, and case and surrounding spaces in the email,
/// don't matter.
pub fn is_valid(salt: &str, key: &str, email: &str) -> bool {
    let email = email.trim();
    if email.is_empty() {
        return false;
    }
    let clean = normalize_key(key);
    clean.len() == 16 && clean == expected_key(salt, email)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SALT: &str = "GlowingCat-Test-Salt";

    #[test]
    fn matches_the_python_key_generator() {
        // Computed with the algorithm in generate_license_key.py.
        assert_eq!(
            format_key(&expected_key(SALT, "User@Example.com")),
            "A972-A38E-B3B1-2958"
        );
        assert_eq!(
            format_key(&expected_key("another-salt", "a@b.com")),
            "DB5F-FF72-DBD0-5C3C"
        );
    }

    #[test]
    fn expected_key_is_16_upper_hex() {
        let k = expected_key(SALT, "user@example.com");
        assert_eq!(k.len(), 16);
        assert!(k
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_lowercase()));
    }

    #[test]
    fn validation_is_case_and_dash_insensitive_and_email_normalized() {
        let email = "User@Example.com";
        let raw = expected_key(SALT, email);
        assert!(is_valid(SALT, &raw, email));
        assert!(is_valid(SALT, &format_key(&raw), email));
        assert!(is_valid(SALT, &raw.to_lowercase(), email));
        assert!(is_valid(SALT, &raw, "  user@example.com  "));
    }

    #[test]
    fn rejects_bad_key_empty_email_or_other_salt() {
        let email = "user@example.com";
        assert!(!is_valid(SALT, "0000-0000-0000-0000", email));
        assert!(!is_valid(SALT, &expected_key(SALT, email), ""));
        assert!(!is_valid(SALT, "", email));
        assert!(!is_valid(SALT, &expected_key(SALT, "a@b.com"), "c@d.com"));
        // A key made for one app does not unlock another.
        assert!(!is_valid("other-app", &expected_key(SALT, email), email));
    }

    #[test]
    fn format_key_groups_in_fours() {
        assert_eq!(format_key("ABCDEF0123456789"), "ABCD-EF01-2345-6789");
        assert_eq!(format_key("abcd1234"), "ABCD-1234");
        assert_eq!(normalize_key("ab-cd 12"), "ABCD12");
    }
}
