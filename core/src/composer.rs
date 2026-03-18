use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Deserialize)]
struct ComposerJson {
    autoload: Option<Autoload>,
    #[serde(rename = "autoload-dev")]
    autoload_dev: Option<Autoload>,
}

#[derive(Debug, Deserialize)]
struct Autoload {
    #[serde(rename = "psr-4")]
    psr4: Option<HashMap<String, Psr4Value>>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Psr4Value {
    Single(String),
    Multiple(Vec<String>),
}

impl Psr4Value {
    fn first_dir(&self) -> &str {
        match self {
            Psr4Value::Single(s) => s,
            Psr4Value::Multiple(v) => v.first().map(String::as_str).unwrap_or(""),
        }
    }
}

pub struct Psr4Mapping {
    entries: Vec<(String, String)>,
}

impl Psr4Mapping {
    /// Parse from the raw text of a composer.json file.
    ///
    /// **Note:** When a prefix maps to an array of directories (the array form of PSR-4),
    /// only the **first** directory in the array is used. Subsequent directories are ignored.
    pub fn from_json(json: &str) -> Result<Self, String> {
        let composer: ComposerJson = serde_json::from_str(json)
            .map_err(|e| format!("Failed to parse composer.json: {}", e))?;

        let mut entries: Vec<(String, String)> = Vec::new();

        fn collect(map: &HashMap<String, Psr4Value>, out: &mut Vec<(String, String)>) {
            for (prefix, value) in map {
                // PSR-4 prefixes must end with '\\' (or be empty for the global fallback).
                // Skip malformed entries silently.
                if !prefix.is_empty() && !prefix.ends_with('\\') {
                    continue;
                }
                let raw_dir = value.first_dir();
                if !raw_dir.is_empty() {
                    // Normalize: always end with '/' so path concatenation is unambiguous.
                    let dir = if raw_dir.ends_with('/') {
                        raw_dir.to_string()
                    } else {
                        format!("{}/", raw_dir)
                    };
                    out.push((prefix.clone(), dir));
                }
            }
        }

        if let Some(a) = &composer.autoload {
            if let Some(p) = &a.psr4 {
                collect(p, &mut entries);
            }
        }
        if let Some(a) = &composer.autoload_dev {
            if let Some(p) = &a.psr4 {
                collect(p, &mut entries);
            }
        }

        if entries.is_empty() {
            return Err("No PSR-4 autoload entries found in composer.json. \
                 Add an \"autoload\": { \"psr-4\": { ... } } section."
                .into());
        }

        // Longest prefix first so a more-specific prefix is always tried before a shorter one.
        entries.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

        Ok(Self { entries })
    }

    /// Resolve a fully-qualified PHP class name to a relative file path.
    ///
    /// "App\\Services\\PaymentService" -> Some("src/Services/PaymentService.php")
    pub fn resolve_file_path(&self, fqn: &str) -> Option<String> {
        for (prefix, dir) in &self.entries {
            if fqn.starts_with(prefix.as_str()) {
                let rest = &fqn[prefix.len()..]; // e.g. "Services\\PaymentService"
                let path_part = rest.replace('\\', "/");
                return Some(format!("{}{}.php", dir, path_part));
            }
        }
        None
    }

    /// List namespace prefixes available in composer.json (for error messages).
    pub fn available_prefixes(&self) -> Vec<&str> {
        self.entries.iter().map(|(p, _)| p.as_str()).collect()
    }

    /// Return the parsed PSR-4 entries as `(namespace_prefix, dir_path)` pairs.
    ///
    /// Entries are sorted longest-prefix-first (same order as stored internally).
    pub fn entries(&self) -> &[(String, String)] {
        &self.entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIMPLE: &str = r#"{
        "autoload": { "psr-4": { "App\\": "src/" } }
    }"#;

    const MULTI_PREFIX: &str = r#"{
        "autoload": {
            "psr-4": {
                "App\\": "src/",
                "App\\Tests\\": "tests/"
            }
        }
    }"#;

    const ARRAY_PATHS: &str = r#"{
        "autoload": { "psr-4": { "App\\": ["src/", "lib/"] } }
    }"#;

    const WITH_AUTOLOAD_DEV: &str = r#"{
        "autoload": { "psr-4": { "App\\": "src/" } },
        "autoload-dev": { "psr-4": { "Tests\\": "tests/" } }
    }"#;

    const NO_PSR4: &str = r#"{ "name": "vendor/project" }"#;

    #[test]
    fn test_simple_resolution() {
        let m = Psr4Mapping::from_json(SIMPLE).unwrap();
        assert_eq!(
            m.resolve_file_path("App\\Services\\PaymentService"),
            Some("src/Services/PaymentService.php".into())
        );
    }

    #[test]
    fn test_longest_prefix_wins() {
        let m = Psr4Mapping::from_json(MULTI_PREFIX).unwrap();
        // "App\\Tests\\" (10 chars) beats "App\\" (4 chars)
        assert_eq!(
            m.resolve_file_path("App\\Tests\\FooTest"),
            Some("tests/FooTest.php".into())
        );
        // Plain App\\ still works for non-test classes
        assert_eq!(
            m.resolve_file_path("App\\Services\\Foo"),
            Some("src/Services/Foo.php".into())
        );
    }

    #[test]
    fn test_array_paths_uses_first_dir() {
        let m = Psr4Mapping::from_json(ARRAY_PATHS).unwrap();
        assert_eq!(
            m.resolve_file_path("App\\Services\\Foo"),
            Some("src/Services/Foo.php".into())
        );
    }

    #[test]
    fn test_autoload_dev_included() {
        let m = Psr4Mapping::from_json(WITH_AUTOLOAD_DEV).unwrap();
        assert_eq!(
            m.resolve_file_path("Tests\\Unit\\FooTest"),
            Some("tests/Unit/FooTest.php".into())
        );
    }

    #[test]
    fn test_no_match_returns_none() {
        let m = Psr4Mapping::from_json(SIMPLE).unwrap();
        assert!(m.resolve_file_path("Vendor\\Other\\Class").is_none());
    }

    #[test]
    fn test_invalid_json_returns_error() {
        assert!(Psr4Mapping::from_json("not json").is_err());
    }

    #[test]
    fn test_missing_psr4_returns_error() {
        assert!(Psr4Mapping::from_json(NO_PSR4).is_err());
    }

    #[test]
    fn test_available_prefixes() {
        let m = Psr4Mapping::from_json(SIMPLE).unwrap();
        assert_eq!(m.available_prefixes(), vec!["App\\"]);
    }

    #[test]
    fn test_direct_child_of_prefix() {
        // App\MyService (class directly under the mapped root, no subdirectory)
        let m = Psr4Mapping::from_json(SIMPLE).unwrap();
        assert_eq!(
            m.resolve_file_path("App\\MyService"),
            Some("src/MyService.php".into())
        );
    }

    #[test]
    fn test_malformed_prefix_without_trailing_backslash_is_skipped() {
        // Prefix "App" (no trailing \\) is malformed PSR-4 and should not match anything,
        // even if the FQN starts with "App".
        let malformed = r#"{ "autoload": { "psr-4": { "App": "src/" } } }"#;
        // A malformed-only composer.json has no valid entries → should return Err
        assert!(Psr4Mapping::from_json(malformed).is_err());
    }

    #[test]
    fn test_dir_without_trailing_slash_is_normalized() {
        // composer.json with "src" instead of "src/" — must still produce correct path.
        let no_slash = r#"{ "autoload": { "psr-4": { "App\\": "src" } } }"#;
        let m = Psr4Mapping::from_json(no_slash).unwrap();
        assert_eq!(
            m.resolve_file_path("App\\Services\\PaymentService"),
            Some("src/Services/PaymentService.php".into())
        );
    }

    #[test]
    fn test_empty_array_path_is_discarded() {
        // An entry with an empty array of paths produces no valid mapping.
        // If it's the only entry, from_json should return Err (no valid entries).
        let empty_array = r#"{ "autoload": { "psr-4": { "App\\": [] } } }"#;
        assert!(Psr4Mapping::from_json(empty_array).is_err());
    }
}
