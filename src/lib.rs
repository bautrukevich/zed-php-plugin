use zed::{Extension, SlashCommand, SlashCommandOutput, SlashCommandOutputSection, Worktree};
use zed_extension_api as zed;

use php_tools_core::composer::Psr4Mapping;
use php_tools_core::generator::{generate, PhpFileType};
use php_tools_core::namespace;

struct PhpToolsExtension;

impl Extension for PhpToolsExtension {
    fn new() -> Self {
        Self
    }

    fn run_slash_command(
        &self,
        command: SlashCommand,
        args: Vec<String>,
        worktree: Option<&Worktree>,
    ) -> Result<SlashCommandOutput, String> {
        if args.len() != 1 {
            return Err(format!(
                "Usage: /{} App\\Namespace\\ClassName",
                command.name
            ));
        }
        // Normalize: strip surrounding whitespace and any leading backslash.
        let fqn = args[0].trim().trim_start_matches('\\').to_string();
        if fqn.is_empty() {
            return Err(format!(
                "Usage: /{} App\\Namespace\\ClassName",
                command.name
            ));
        }

        let worktree = worktree
            .ok_or("No project is open. Open a folder containing a composer.json first.")?;

        let file_type = match command.name.as_str() {
            "php-class" => PhpFileType::Class,
            "php-interface" => PhpFileType::Interface,
            "php-enum" => PhpFileType::Enum,
            "php-trait" => PhpFileType::Trait,
            "php-abstract" => PhpFileType::AbstractClass,
            other => return Err(format!("Unknown command: {}", other)),
        };

        let composer_raw = worktree.read_text_file("composer.json").map_err(|_| {
            "composer.json not found in project root. \
             Make sure this is a Composer project with a PSR-4 autoload section."
                .to_string()
        })?;

        let mapping = Psr4Mapping::from_json(&composer_raw)?;

        let (ns, short_name) = namespace::split_fqn(&fqn)?;

        if !namespace::is_valid_php_identifier(&short_name) {
            return Err(format!("'{}' is not a valid PHP identifier.", short_name));
        }

        let relative_path = mapping.resolve_file_path(&fqn).ok_or_else(|| {
            let prefixes = mapping.available_prefixes().join(", ");
            format!(
                "No PSR-4 prefix matches '{}'. \
                 Available prefixes in composer.json: {}",
                fqn, prefixes
            )
        })?;

        let root = worktree.root_path();
        let absolute_path = format!("{}/{}", root.trim_end_matches('/'), relative_path);

        // Refuse to overwrite an existing file.
        if worktree.read_text_file(&relative_path).is_ok() {
            return Err(format!("File already exists: {}", relative_path));
        }

        let content = generate(file_type, &ns, &short_name);
        write_file_via_sh(&absolute_path, &content)?;

        let text = format!("Created: {}\n\n{}", relative_path, content);
        let len = text.len();

        Ok(SlashCommandOutput {
            text,
            sections: vec![SlashCommandOutputSection {
                range: (0..len).into(),
                label: format!("PHP: {}", relative_path),
            }],
        })
    }
}

/// Write `content` to `absolute_path`, creating all parent directories.
/// Base64-encodes the content to avoid any shell-escaping issues.
fn write_file_via_sh(absolute_path: &str, content: &str) -> Result<(), String> {
    use zed::process::Command;

    let dir = parent_dir(absolute_path);
    let b64 = base64_encode(content.as_bytes());
    let safe_dir = shell_single_quote(&dir);
    let safe_path = shell_single_quote(absolute_path);

    // mkdir -p creates all missing directories; base64 -d decodes content without escaping risk.
    let cmd = format!("mkdir -p {safe_dir} && printf '%s' '{b64}' | base64 -d > {safe_path}");

    let output = Command::new("sh")
        .args(["-c", &cmd])
        .output()
        .map_err(|e| format!("Failed to run sh: {}", e))?;

    // output.status is Option<i32>; None means the process was killed by a signal.
    let success = output.status == Some(0);
    if !success {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("File write failed: {}", stderr));
    }

    Ok(())
}

/// Return the parent directory of a path string (everything before the last '/').
fn parent_dir(path: &str) -> String {
    match path.rfind('/') {
        Some(0) => "/".to_string(),
        Some(i) => path[..i].to_string(),
        None => ".".to_string(),
    }
}

/// Wrap a string in single quotes, escaping any embedded single quotes.
fn shell_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Pure Rust standard base64 encoder (no external crate needed).
fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

zed::register_extension!(PhpToolsExtension);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parent_dir_nested() {
        assert_eq!(parent_dir("/a/b/c"), "/a/b");
    }

    #[test]
    fn test_parent_dir_no_slash() {
        assert_eq!(parent_dir("foo"), ".");
    }

    #[test]
    fn test_parent_dir_root_file() {
        assert_eq!(parent_dir("/Foo.php"), "/");
    }

    #[test]
    fn test_parent_dir_single_level() {
        assert_eq!(parent_dir("/project/Foo.php"), "/project");
    }

    #[test]
    fn test_shell_single_quote_plain() {
        assert_eq!(shell_single_quote("hello"), "'hello'");
    }

    #[test]
    fn test_shell_single_quote_with_embedded_quote() {
        // it's → 'it'\''s'
        assert_eq!(shell_single_quote("it's"), "'it'\\''s'");
    }

    #[test]
    fn test_shell_single_quote_empty() {
        assert_eq!(shell_single_quote(""), "''");
    }

    #[test]
    fn test_base64_encode_empty() {
        assert_eq!(base64_encode(b""), "");
    }

    #[test]
    fn test_base64_encode_rfc4648_vector() {
        // "Man" → "TWFu" (RFC 4648 §10 test vector)
        assert_eq!(base64_encode(b"Man"), "TWFu");
    }

    #[test]
    fn test_base64_encode_one_byte_padding() {
        // "Ma" → "TWE=" (one padding char)
        assert_eq!(base64_encode(b"Ma"), "TWE=");
    }

    #[test]
    fn test_base64_encode_two_byte_padding() {
        // "M" → "TQ==" (two padding chars)
        assert_eq!(base64_encode(b"M"), "TQ==");
    }
}
