/// Split a fully-qualified PHP name into (namespace, short_name).
///
/// "App\\Services\\PaymentService" -> Ok(("App\\Services", "PaymentService"))
pub fn split_fqn(fqn: &str) -> Result<(String, String), String> {
    let normalized = fqn.trim().trim_start_matches('\\').to_string();
    match normalized.rfind('\\') {
        Some(pos) => Ok((
            normalized[..pos].to_string(),
            normalized[pos + 1..].to_string(),
        )),
        None => Err(format!(
            "'{}' has no namespace separator. Provide a fully-qualified name, e.g. App\\\\Services\\\\ClassName",
            fqn
        )),
    }
}

/// Return true if `name` is a valid PHP identifier (class/interface/etc. name).
///
/// # Unicode behaviour
///
/// This function uses [`char::is_alphabetic`] and [`char::is_alphanumeric`], which
/// accept the full Unicode alphabetic/alphanumeric range (e.g. `é`, `中`). PHP's
/// actual identifier grammar allows `[a-zA-Z_\x80-\xFF]` for the first character and
/// `[a-zA-Z0-9_\x80-\xFF]` for subsequent characters — ASCII letters/digits/underscore
/// plus raw bytes ≥ 0x80. This implementation is therefore broader than the PHP spec:
/// it accepts Unicode letters that PHP does not. For the expected ASCII use cases this
/// distinction is irrelevant, but callers should be aware of the gap if non-ASCII input
/// is possible.
pub fn is_valid_php_identifier(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let mut chars = name.chars();
    let first = chars.next().unwrap();
    (first.is_alphabetic() || first == '_') && chars.all(|c| c.is_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_split_simple() {
        assert_eq!(
            split_fqn("App\\Services\\PaymentService"),
            Ok(("App\\Services".into(), "PaymentService".into()))
        );
    }

    #[test]
    fn test_split_deep_namespace() {
        assert_eq!(
            split_fqn("App\\Domain\\Payment\\Services\\PaymentProcessor"),
            Ok((
                "App\\Domain\\Payment\\Services".into(),
                "PaymentProcessor".into()
            ))
        );
    }

    #[test]
    fn test_split_no_namespace_returns_error() {
        assert!(split_fqn("PaymentService").is_err());
    }

    #[test]
    fn test_split_trims_leading_backslash() {
        assert_eq!(
            split_fqn("\\App\\Services\\Foo"),
            Ok(("App\\Services".into(), "Foo".into()))
        );
    }

    #[test]
    fn test_valid_identifiers() {
        assert!(is_valid_php_identifier("PaymentService"));
        assert!(is_valid_php_identifier("_MyClass"));
        assert!(is_valid_php_identifier("MyClass2"));
    }

    #[test]
    fn test_invalid_identifiers() {
        assert!(!is_valid_php_identifier(""));
        assert!(!is_valid_php_identifier("2MyClass"));
        assert!(!is_valid_php_identifier("My-Class"));
    }
}
