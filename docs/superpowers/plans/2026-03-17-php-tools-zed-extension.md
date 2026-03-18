# php-tools Zed Extension — Implementation Plan

> **For agentic workers:** REQUIRED: Use superpowers:subagent-driven-development (if subagents available) or superpowers:executing-plans to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a Zed editor extension that provides slash commands (`/php-class`, `/php-interface`, etc.) for creating PHP files with automatically-resolved PSR-4 namespaces from `composer.json`.

**Architecture:** Four Rust modules — `namespace.rs` (pure string parsing), `generator.rs` (PHP content generation), `composer.rs` (composer.json PSR-4 resolution), and `lib.rs` (Extension trait, routing, file-write via `sh`). The first three contain only pure functions and are fully unit-tested natively with `cargo test`. `lib.rs` is thin glue with no logic of its own.

**Tech Stack:** Rust (edition 2021), `wasm32-wasip2` target, `zed_extension_api`, `serde_json` for JSON parsing. No other external dependencies.

---

## File Map

| File | Responsibility |
|------|---------------|
| `extension.toml` | Extension metadata, slash command registration, capability declarations |
| `Cargo.toml` | Rust crate config, dependencies |
| `src/namespace.rs` | `split_fqn()`: split FQN into (namespace, short_name). `is_valid_php_identifier()`. No I/O. |
| `src/generator.rs` | `generate()`: produce PHP file content for a given type+namespace+name. No I/O. |
| `src/composer.rs` | `Psr4Mapping`: parse composer.json, resolve FQN → relative file path. No I/O. |
| `src/lib.rs` | `PhpToolsExtension`: Extension trait impl, routing, `write_file_via_sh()`, `base64_encode()` helpers |

---

## Chunk 1: Project Scaffold

### Task 1: extension.toml

**Files:**
- Create: `extension.toml`

- [ ] **Step 1: Write `extension.toml`**

```toml
id = "php-tools"
name = "PHP Tools"
version = "0.1.0"
schema_version = 1
authors = ["Your Name <you@example.com>"]
description = "Create PHP files (class, interface, enum, trait, abstract class) with auto-resolved PSR-4 namespaces from composer.json."
repository = "https://github.com/your-username/zed-php-plugin"

[slash_commands.php-class]
description = "Create a PHP class. Usage: /php-class App\\Services\\MyService"
requires_argument = true

[slash_commands.php-interface]
description = "Create a PHP interface. Usage: /php-interface App\\Contracts\\MyInterface"
requires_argument = true

[slash_commands.php-enum]
description = "Create a PHP enum (pure, no backing type). Usage: /php-enum App\\Enums\\Status"
requires_argument = true

[slash_commands.php-trait]
description = "Create a PHP trait. Usage: /php-trait App\\Concerns\\HasTimestamps"
requires_argument = true

[slash_commands.php-abstract]
description = "Create a PHP abstract class. Usage: /php-abstract App\\Models\\BaseModel"
requires_argument = true

[[capabilities]]
kind = "process:exec"
command = "sh"
args = ["-c", "**"]
```

- [ ] **Step 2: Verify TOML syntax**

```bash
# macOS: install taplo if not present
brew install taplo
taplo check extension.toml
```

Expected: no errors printed, exit 0.  
If `taplo` is not available, visually verify the file has no syntax issues before continuing.

- [ ] **Step 3: Commit**

```bash
git add extension.toml
git commit -m "chore: add extension.toml manifest"
```

---

### Task 2: Cargo.toml + minimal lib.rs

**Files:**
- Create: `Cargo.toml`
- Create: `src/lib.rs`

- [ ] **Step 1: Write `Cargo.toml`**

```toml
[package]
name = "php-tools"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
zed_extension_api = "0.4"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

> **Note on version:** Check the latest stable `zed_extension_api` on crates.io before writing. The spec targets `"0.4"` — verify that is still current and update accordingly.

- [ ] **Step 2: Write minimal `src/lib.rs` that compiles**

```rust
use zed_extension_api as zed;
use zed::{Extension, SlashCommand, SlashCommandOutput, Worktree};

struct PhpToolsExtension;

impl Extension for PhpToolsExtension {
    fn new() -> Self {
        Self
    }

    fn run_slash_command(
        &self,
        _command: SlashCommand,
        _args: Vec<String>,
        _worktree: Option<&Worktree>,
    ) -> Result<SlashCommandOutput, String> {
        Ok(SlashCommandOutput {
            text: "Work in progress".to_string(),
            sections: vec![],
        })
    }
}

zed::register_extension!(PhpToolsExtension);
```

- [ ] **Step 3: Install the wasm target and verify the crate compiles**

```bash
rustup target add wasm32-wasip2
cargo build --target wasm32-wasip2
```

Expected: `Compiling php-tools ...` then `Finished`. No errors.

If the `wasm32-wasip2` target is unavailable on your Rust toolchain, try `wasm32-wasi` instead and update `.cargo/config.toml` accordingly.

- [ ] **Step 4: Commit**

```bash
git add Cargo.toml Cargo.lock src/lib.rs
git commit -m "chore: scaffold Rust crate, compiles to wasm32"
```

---

## Chunk 2: Pure Logic Modules

### Task 3: `src/namespace.rs`

**Files:**
- Create: `src/namespace.rs`
- Modify: `src/lib.rs` — add `mod namespace;`

- [ ] **Step 1: Write failing tests first**

Create `src/namespace.rs` with only the tests — no implementation yet:

```rust
pub fn split_fqn(_fqn: &str) -> Result<(String, String), String> {
    unimplemented!()
}

pub fn is_valid_php_identifier(_name: &str) -> bool {
    unimplemented!()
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
```

Add to `src/lib.rs` (below the `use` statements):

```rust
mod namespace;
```

- [ ] **Step 2: Run tests, verify they fail with `unimplemented!()`**

```bash
cargo test namespace
```

Expected: tests panic with `not implemented`.

- [ ] **Step 3: Implement `split_fqn` and `is_valid_php_identifier`**

Replace the stub functions in `src/namespace.rs`:

```rust
/// Split a fully-qualified PHP name into (namespace, short_name).
///
/// "App\\Services\\PaymentService" -> Ok(("App\\Services", "PaymentService"))
pub fn split_fqn(fqn: &str) -> Result<(String, String), String> {
    let normalized = fqn.trim().trim_matches('\\').to_string();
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
pub fn is_valid_php_identifier(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let mut chars = name.chars();
    let first = chars.next().unwrap();
    (first.is_alphabetic() || first == '_') && chars.all(|c| c.is_alphanumeric() || c == '_')
}
```

- [ ] **Step 4: Run tests, verify all pass**

```bash
cargo test namespace
```

Expected: `test namespace::tests::test_split_simple ... ok` (all 6 tests pass).

- [ ] **Step 5: Commit**

```bash
git add src/namespace.rs src/lib.rs
git commit -m "feat: add namespace splitting and identifier validation"
```

---

### Task 4: `src/generator.rs`

**Files:**
- Create: `src/generator.rs`
- Modify: `src/lib.rs` — add `mod generator;`

- [ ] **Step 1: Write failing tests first**

Create `src/generator.rs`:

```rust
#[derive(Debug, Clone, Copy)]
pub enum PhpFileType {
    Class,
    Interface,
    Enum,
    Trait,
    AbstractClass,
}

pub fn generate(_file_type: PhpFileType, _namespace: &str, _short_name: &str) -> String {
    unimplemented!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_class_output() {
        let result = generate(PhpFileType::Class, "App\\Services", "PaymentService");
        assert_eq!(
            result,
            "<?php\n\ndeclare(strict_types=1);\n\nnamespace App\\Services;\n\nclass PaymentService\n{\n}\n"
        );
    }

    #[test]
    fn test_interface_output() {
        let result = generate(PhpFileType::Interface, "App\\Contracts", "PaymentInterface");
        assert!(result.contains("interface PaymentInterface"));
        assert!(result.contains("namespace App\\Contracts;"));
    }

    #[test]
    fn test_enum_output() {
        let result = generate(PhpFileType::Enum, "App\\Enums", "Status");
        assert!(result.contains("enum Status"));
    }

    #[test]
    fn test_trait_output() {
        let result = generate(PhpFileType::Trait, "App\\Concerns", "HasTimestamps");
        assert!(result.contains("trait HasTimestamps"));
    }

    #[test]
    fn test_abstract_class_output() {
        let result = generate(PhpFileType::AbstractClass, "App\\Models", "BaseModel");
        assert!(result.contains("abstract class BaseModel"));
    }

    #[test]
    fn test_strict_types_always_present() {
        let result = generate(PhpFileType::Class, "App", "Foo");
        assert!(result.contains("declare(strict_types=1);"));
    }

    #[test]
    fn test_php_opening_tag() {
        let result = generate(PhpFileType::Class, "App", "Foo");
        assert!(result.starts_with("<?php\n"));
    }
}
```

Add to `src/lib.rs`:

```rust
mod generator;
```

- [ ] **Step 2: Run tests, verify they fail**

```bash
cargo test generator
```

Expected: panics with `not implemented`.

- [ ] **Step 3: Implement `generate`**

Replace `generate` stub in `src/generator.rs`:

```rust
impl PhpFileType {
    fn keyword(&self) -> &'static str {
        match self {
            PhpFileType::Class => "class",
            PhpFileType::Interface => "interface",
            PhpFileType::Enum => "enum",
            PhpFileType::Trait => "trait",
            PhpFileType::AbstractClass => "abstract class",
        }
    }
}

/// Generate PHP file content: opening tag, strict_types, namespace, type declaration.
pub fn generate(file_type: PhpFileType, namespace: &str, short_name: &str) -> String {
    format!(
        "<?php\n\ndeclare(strict_types=1);\n\nnamespace {};\n\n{} {}\n{{\n}}\n",
        namespace,
        file_type.keyword(),
        short_name,
    )
}
```

- [ ] **Step 4: Run tests, verify all pass**

```bash
cargo test generator
```

Expected: all 7 tests pass.

- [ ] **Step 5: Commit**

```bash
git add src/generator.rs src/lib.rs
git commit -m "feat: add PHP file content generator for all 5 types"
```

---

### Task 5: `src/composer.rs`

**Files:**
- Create: `src/composer.rs`
- Modify: `src/lib.rs` — add `mod composer;`

- [ ] **Step 1: Write failing tests first**

Create `src/composer.rs`:

```rust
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
    pub fn from_json(_json: &str) -> Result<Self, String> {
        unimplemented!()
    }

    pub fn resolve_file_path(&self, _fqn: &str) -> Option<String> {
        unimplemented!()
    }

    pub fn available_prefixes(&self) -> Vec<&str> {
        unimplemented!()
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
}
```

Add to `src/lib.rs`:

```rust
mod composer;
```

- [ ] **Step 2: Run tests, verify they fail**

```bash
cargo test composer
```

Expected: panics with `not implemented`.

- [ ] **Step 3: Implement `Psr4Mapping`**

Replace the three stub `impl` methods in `src/composer.rs`:

```rust
impl Psr4Mapping {
    /// Parse from the raw text of a composer.json file.
    pub fn from_json(json: &str) -> Result<Self, String> {
        let composer: ComposerJson = serde_json::from_str(json)
            .map_err(|e| format!("Failed to parse composer.json: {}", e))?;

        let mut entries: Vec<(String, String)> = Vec::new();

        fn collect(map: &HashMap<String, Psr4Value>, out: &mut Vec<(String, String)>) {
            for (prefix, value) in map {
                let dir = value.first_dir().to_string();
                if !dir.is_empty() {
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
            return Err(
                "No PSR-4 autoload entries found in composer.json. \
                 Add an \"autoload\": { \"psr-4\": { ... } } section."
                    .into(),
            );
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
}
```

- [ ] **Step 4: Run tests, verify all pass**

```bash
cargo test composer
```

Expected: all 9 tests pass.

- [ ] **Step 5: Run all tests together**

```bash
cargo test
```

Expected: all tests pass (namespace + generator + composer).

- [ ] **Step 6: Commit**

```bash
git add src/composer.rs src/lib.rs
git commit -m "feat: add PSR-4 resolver — parses composer.json, resolves FQN to file path"
```

---

## Chunk 3: Extension Integration

### Task 6: Complete `src/lib.rs`

**Files:**
- Modify: `src/lib.rs` — full implementation of `run_slash_command`, `write_file_via_sh`, helpers

- [ ] **Step 1: Write the complete `src/lib.rs`**

Replace the contents of `src/lib.rs` entirely:

```rust
use zed_extension_api as zed;
use zed::{Extension, SlashCommand, SlashCommandOutput, SlashCommandOutputSection, Worktree};

mod composer;
mod generator;
mod namespace;

use composer::Psr4Mapping;
use generator::{generate, PhpFileType};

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
        let fqn = args.join(" ").trim().to_string();
        if fqn.is_empty() {
            return Err(format!(
                "Usage: /{} App\\\\Namespace\\\\ClassName",
                command.name
            ));
        }

        let worktree = worktree.ok_or(
            "No project is open. Open a folder containing a composer.json first.",
        )?;

        let file_type = match command.name.as_str() {
            "php-class"     => PhpFileType::Class,
            "php-interface" => PhpFileType::Interface,
            "php-enum"      => PhpFileType::Enum,
            "php-trait"     => PhpFileType::Trait,
            "php-abstract"  => PhpFileType::AbstractClass,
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
    use zed::process;

    let dir = parent_dir(absolute_path);
    let b64 = base64_encode(content.as_bytes());
    let safe_dir  = shell_single_quote(&dir);
    let safe_path = shell_single_quote(absolute_path);

    // mkdir -p creates all missing directories; base64 -d decodes content without escaping risk.
    let cmd = format!(
        "mkdir -p {safe_dir} && printf '%s' '{b64}' | base64 -d > {safe_path}"
    );

    let output = process::Command::new("sh")
        .args(["-c", &cmd])
        .output()
        .map_err(|e| format!("Failed to run sh: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("File write failed: {}", stderr));
    }

    Ok(())
}

/// Return the parent directory of a path string (everything before the last '/').
fn parent_dir(path: &str) -> String {
    match path.rfind('/') {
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
    const TABLE: &[u8] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

zed::register_extension!(PhpToolsExtension);
```

- [ ] **Step 2: Confirm unit tests still pass**

```bash
cargo test
```

Expected: all tests (namespace + generator + composer) still pass.

- [ ] **Step 3: Build the WASM binary**

```bash
cargo build --target wasm32-wasip2 --release
```

Expected: `Finished release [optimized]`. Check `target/wasm32-wasip2/release/` contains `php_tools.wasm`.

If there are compile errors, the most common causes are:
- API changes in `zed_extension_api` — check the crate docs at `docs.rs/zed_extension_api`
- Missing trait method signatures — verify against the docs for the version in your `Cargo.toml`

- [ ] **Step 4: Commit**

```bash
git add src/lib.rs
git commit -m "feat: implement run_slash_command with PSR-4 resolution and file creation"
```

---

### Task 7: Dev Extension Testing

**Goal:** Install the extension locally in Zed and verify each command creates files correctly.

- [ ] **Step 1: Prepare a test PHP project**

```bash
mkdir -p /tmp/php-test-project/src/Services
cat > /tmp/php-test-project/composer.json << 'EOF'
{
    "name": "test/project",
    "autoload": {
        "psr-4": {
            "App\\": "src/"
        }
    },
    "autoload-dev": {
        "psr-4": {
            "Tests\\": "tests/"
        }
    }
}
EOF
```

- [ ] **Step 2: Open the project in Zed**

```bash
zed /tmp/php-test-project
```

- [ ] **Step 3: Install the php-tools extension as a dev extension**

In Zed: open the Extensions panel (`zed: extensions`), click **Install Dev Extension**, select the `zed-php-plugin` directory (this repository).

Expected: extension appears in the list as "PHP Tools (dev extension)".

- [ ] **Step 4: Test `/php-class`**

Open the AI panel in Zed. Type:

```
/php-class App\Services\PaymentService
```

Expected output:
```
Created: src/Services/PaymentService.php

<?php

declare(strict_types=1);

namespace App\Services;

class PaymentService
{
}
```

Verify the file exists on disk:

```bash
cat /tmp/php-test-project/src/Services/PaymentService.php
```

- [ ] **Step 5: Test each remaining command**

Run these commands in the Zed AI panel and verify files are created:

```
/php-interface App\Contracts\PaymentInterface
/php-enum App\Enums\Status
/php-trait App\Concerns\HasTimestamps
/php-abstract App\Models\BaseModel
```

For each: check the file appears in the project tree and has the correct content.

- [ ] **Step 6: Test error cases**

| Command / Action | Expected error |
|---------|---------------|
| `/php-class PaymentService` | "has no namespace separator" |
| `/php-class Vendor\Other\Foo` | "No PSR-4 prefix matches" + available prefixes |
| `/php-class App\Services\PaymentService` (run again, file exists) | "File already exists" |
| `/php-class` (no argument) | "Usage: /php-class ..." |
| Delete/rename `composer.json`, then run any command | "composer.json not found in project root" |
| Replace `composer.json` with `{}` (no autoload section), run a command | "No PSR-4 autoload entries found" |

For the last two cases, restore the original `composer.json` after testing.

- [ ] **Step 7: Check Zed logs if anything is wrong**

```bash
# macOS
tail -f ~/Library/Logs/Zed/Zed.log
```

Or use `zed: open log` from the command palette. Extension output appears there.

- [ ] **Step 8: Final commit**

```bash
git add -A
git commit -m "feat: php-tools v0.1.0 — create PHP files from Zed AI panel slash commands"
```

---

## Post-Implementation

After all tasks pass, run the `superpowers:finishing-a-development-branch` skill to decide how to proceed with merge / PR / publishing to the Zed extension registry.
