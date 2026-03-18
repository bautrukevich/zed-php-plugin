use std::fs;
use std::path::{Path, PathBuf};

use php_tools_core::composer::Psr4Mapping;
use php_tools_core::generator::PhpFileType;

/// Walk up the directory tree from `start`, returning the first directory
/// that contains a `composer.json` file.
///
/// Returns `None` if no `composer.json` is found up to the filesystem root.
pub fn find_composer_root(start: &Path) -> Option<PathBuf> {
    let mut current = start.to_path_buf();
    loop {
        if current.join("composer.json").is_file() {
            return Some(current);
        }
        match current.parent() {
            Some(parent) => current = parent.to_path_buf(),
            None => return None,
        }
    }
}

/// Map an absolute directory path to a PHP namespace string using PSR-4 mappings.
///
/// - `dir`: the directory to resolve (absolute path)
/// - `composer_root`: the directory that contains `composer.json`
/// - `mapping`: parsed PSR-4 entries
///
/// Returns a namespace string ending with `\\` (e.g. `"App\\Services\\"`), or
/// `None` if `dir` does not fall under any PSR-4 mapped directory.
pub fn dir_to_namespace(dir: &Path, composer_root: &Path, mapping: &Psr4Mapping) -> Option<String> {
    // Compute relative path from composer_root to dir, with trailing slash.
    let rel = dir.strip_prefix(composer_root).ok()?;
    // Convert to forward-slash string, always ending with '/'
    let rel_str = {
        let s = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        if s.is_empty() {
            String::new()
        } else {
            format!("{}/", s)
        }
    };

    for (prefix, dir_path) in mapping.entries() {
        if rel_str == *dir_path {
            // Exact match — dir is the mapped root itself.
            return Some(prefix.clone());
        }
        if rel_str.starts_with(dir_path.as_str()) {
            // `dir_path` always ends with '/' (normalized by Psr4Mapping::from_json),
            // so this starts_with check cannot match across segment boundaries.
            let sub = &rel_str[dir_path.len()..]; // e.g. "Services/"
                                                  // Convert '/' separators to '\\' for PHP namespace, remove trailing '/'
            let sub_ns = sub.trim_end_matches('/').replace('/', "\\");
            return Some(format!("{}{}\\", prefix, sub_ns));
        }
    }
    None
}

/// Create a PHP file for `class_name` of `file_type` inside `dir`.
///
/// - Namespace is derived automatically via `dir_to_namespace`.
/// - Intermediate directories are created if needed.
/// - Returns the absolute path of the written file, or an `Err` describing
///   what went wrong.
pub fn create_php_file(
    dir: &Path,
    class_name: &str,
    file_type: PhpFileType,
    composer_root: &Path,
    mapping: &Psr4Mapping,
) -> Result<PathBuf, String> {
    // Validate class name.
    if !php_tools_core::namespace::is_valid_php_identifier(class_name) {
        return Err(format!("'{}' is not a valid PHP identifier", class_name));
    }

    // Resolve namespace from directory.
    let ns_with_trailing = dir_to_namespace(dir, composer_root, mapping).ok_or_else(|| {
        format!(
            "Directory '{}' does not match any PSR-4 mapping",
            dir.display()
        )
    })?;

    // Strip the trailing '\\' for the namespace argument to generate().
    let namespace = ns_with_trailing.trim_end_matches('\\');

    // Generate PHP file content.
    let content = php_tools_core::generator::generate(file_type, namespace, class_name);

    // Determine output path and write.
    fs::create_dir_all(dir).map_err(|e| format!("Failed to create directories: {}", e))?;

    let file_path = dir.join(format!("{}.php", class_name));
    if file_path.exists() {
        return Err(format!("File already exists: {}", file_path.display()));
    }
    fs::write(&file_path, content).map_err(|e| format!("Failed to write file: {}", e))?;

    Ok(file_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    // -----------------------------------------------------------------------
    // Helpers
    // -----------------------------------------------------------------------

    fn make_mapping(json: &str) -> Psr4Mapping {
        Psr4Mapping::from_json(json).expect("valid composer.json fixture")
    }

    fn simple_mapping() -> Psr4Mapping {
        make_mapping(r#"{"autoload":{"psr-4":{"App\\":"src/"}}}"#)
    }

    // -----------------------------------------------------------------------
    // find_composer_root
    // -----------------------------------------------------------------------

    #[test]
    fn find_composer_root_finds_in_start_dir() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        fs::write(root.join("composer.json"), "{}").unwrap();

        assert_eq!(find_composer_root(root), Some(root.to_path_buf()));
    }

    #[test]
    fn find_composer_root_finds_two_levels_up() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        fs::write(root.join("composer.json"), "{}").unwrap();

        // Create a nested directory two levels deep
        let nested = root.join("src").join("Services");
        fs::create_dir_all(&nested).unwrap();

        assert_eq!(find_composer_root(&nested), Some(root.to_path_buf()));
    }

    #[test]
    fn find_composer_root_returns_none_when_absent() {
        let tmp = TempDir::new().unwrap();
        // No composer.json anywhere inside this temp tree.
        let nested = tmp.path().join("deep").join("dir");
        fs::create_dir_all(&nested).unwrap();

        // ASSUMPTION: no composer.json exists in any ancestor of the temp dir
        // (i.e. /tmp and its parents on macOS/Linux). This holds in standard CI
        // environments. If this test becomes flaky, the "finds two levels up"
        // test already proves upward traversal terminates at the nearest ancestor,
        // which is the stronger correctness guarantee.
        let result = find_composer_root(&nested);
        assert!(result.is_none());
    }

    // -----------------------------------------------------------------------
    // dir_to_namespace
    // -----------------------------------------------------------------------

    #[test]
    fn dir_to_namespace_maps_src_root_to_app_prefix() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let src = root.join("src");
        fs::create_dir_all(&src).unwrap();

        let mapping = simple_mapping();
        assert_eq!(
            dir_to_namespace(&src, root, &mapping),
            Some("App\\".to_string())
        );
    }

    #[test]
    fn dir_to_namespace_maps_subdirectory_to_full_namespace() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let services = root.join("src").join("Services");
        fs::create_dir_all(&services).unwrap();

        let mapping = simple_mapping();
        assert_eq!(
            dir_to_namespace(&services, root, &mapping),
            Some("App\\Services\\".to_string())
        );
    }

    #[test]
    fn dir_to_namespace_returns_none_for_unrelated_dir() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let other = root.join("other");
        fs::create_dir_all(&other).unwrap();

        let mapping = simple_mapping();
        assert_eq!(dir_to_namespace(&other, root, &mapping), None);
    }

    #[test]
    fn dir_to_namespace_composer_root_itself_returns_none() {
        // The composer_root directory is not itself a namespaced directory —
        // PSR-4 entries map *subdirs* to prefixes, not the project root.
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        fs::create_dir(root.join("src")).unwrap();

        let mapping = simple_mapping();
        assert_eq!(dir_to_namespace(root, root, &mapping), None);
    }

    // -----------------------------------------------------------------------
    // create_php_file
    // -----------------------------------------------------------------------

    #[test]
    fn create_php_file_creates_file_with_correct_content() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let src = root.join("src");
        fs::create_dir_all(&src).unwrap();

        let mapping = simple_mapping();
        let result = create_php_file(&src, "MyService", PhpFileType::Class, root, &mapping);

        assert!(result.is_ok(), "expected Ok, got {:?}", result);
        let path = result.unwrap();
        assert_eq!(path, src.join("MyService.php"));
        assert!(path.exists());

        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains("namespace App;"), "content: {}", content);
        assert!(content.contains("class MyService"), "content: {}", content);
    }

    #[test]
    fn create_php_file_returns_err_for_invalid_class_name() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let src = root.join("src");
        fs::create_dir_all(&src).unwrap();

        let mapping = simple_mapping();
        let result = create_php_file(&src, "2Invalid", PhpFileType::Class, root, &mapping);
        assert!(result.is_err());
    }

    #[test]
    fn create_php_file_returns_err_when_dir_not_in_mapping() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let unrelated = root.join("templates");
        fs::create_dir_all(&unrelated).unwrap();

        let mapping = simple_mapping();
        let result = create_php_file(&unrelated, "MyService", PhpFileType::Class, root, &mapping);
        assert!(result.is_err());
    }

    #[test]
    fn create_php_file_refuses_overwrite() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let src = root.join("src");
        fs::create_dir_all(&src).unwrap();

        let mapping = simple_mapping();

        // First creation succeeds.
        let first = create_php_file(&src, "MyService", PhpFileType::Class, root, &mapping);
        assert!(first.is_ok(), "first creation should succeed: {:?}", first);

        // Second creation with the same name must be rejected.
        let second = create_php_file(&src, "MyService", PhpFileType::Class, root, &mapping);
        assert!(second.is_err(), "expected Err on overwrite attempt, got Ok");
        let msg = second.unwrap_err();
        assert!(
            msg.contains("already exists"),
            "error message should mention 'already exists', got: {}",
            msg
        );
    }
}
