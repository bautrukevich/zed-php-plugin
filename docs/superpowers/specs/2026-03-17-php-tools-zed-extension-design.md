# Design: php-tools Zed Extension

**Date:** 2026-03-17  
**Status:** Approved  
**Author:** brainstorming session

---

## Problem

PHPStorm provides "New PHP Class / Interface / Enum / Trait" actions that automatically populate the namespace based on the file path and `composer.json` PSR-4 mappings. Zed has no equivalent. Snippets alone are insufficient because they cannot read the project structure to determine the correct namespace.

## Solution

A Zed extension written in Rust (compiled to WebAssembly) that provides slash commands for creating PHP files. The extension reads `composer.json` from the project root, resolves the PSR-4 namespace mapping from the user-supplied fully-qualified class name, generates the file content, and writes the file to disk using a shell command.

---

## Scope

### In scope
- Creating PHP files: class, interface, enum, trait, abstract class
- Namespace auto-detection from `composer.json` PSR-4 `autoload` and `autoload-dev` sections
- Returning generated file content in the slash command output for preview
- Creating intermediate directories if they do not exist

### Out of scope
- Context menu entries in the file tree (not supported by Zed extension API)
- Custom command palette actions (not supported by Zed extension API)
- Generating method stubs or implementing interfaces
- Formatting / code style beyond the standard PHP file template

---

## Directory Structure

```
php-tools/               # extension root (git repo)
  extension.toml         # extension manifest + slash command registration
  Cargo.toml             # Rust crate definition
  src/
    lib.rs               # Extension trait impl, command routing
    composer.rs          # composer.json parsing, PSR-4 mapping resolution
    generator.rs         # PHP source code generation per file type
    namespace.rs         # namespace <-> file path conversion utilities
```

---

## Extension Manifest (`extension.toml`)

```toml
id = "php-tools"
name = "PHP Tools"
version = "0.1.0"
schema_version = 1
authors = ["..."]
description = "Create PHP files (class, interface, enum, trait) with auto-resolved namespaces from composer.json PSR-4 mappings."
repository = "https://github.com/..."

[slash_commands.php-class]
description = "Create a PHP class. Usage: /php-class App\\Services\\MyService"
requires_argument = true

[slash_commands.php-interface]
description = "Create a PHP interface. Usage: /php-interface App\\Contracts\\MyInterface"
requires_argument = true

[slash_commands.php-enum]
description = "Create a PHP enum. Usage: /php-enum App\\Enums\\MyEnum"
requires_argument = true

[slash_commands.php-trait]
description = "Create a PHP trait. Usage: /php-trait App\\Concerns\\MyTrait"
requires_argument = true

[slash_commands.php-abstract]
description = "Create a PHP abstract class. Usage: /php-abstract App\\Models\\BaseModel"
requires_argument = true

[[capabilities]]
kind = "process:exec"
command = "sh"
args = ["-c", "**"]
```

---

## User-Facing Commands

All commands accept a single argument: a fully-qualified PHP class name using backslash namespace separators.

| Command | Argument example | Created file |
|---|---|---|
| `/php-class` | `App\Services\PaymentService` | `src/Services/PaymentService.php` |
| `/php-interface` | `App\Contracts\PaymentInterface` | `src/Contracts/PaymentInterface.php` |
| `/php-enum` | `App\Enums\Status` | `src/Enums/Status.php` |
| `/php-trait` | `App\Concerns\HasTimestamps` | `src/Concerns/HasTimestamps.php` |
| `/php-abstract` | `App\Models\BaseModel` | `src/Models/BaseModel.php` |

---

## Namespace Resolution Algorithm (`composer.rs`, `namespace.rs`)

1. Read `composer.json` from the worktree root using `worktree.read_text_file("composer.json")`.
2. Parse JSON. Extract both `autoload.psr-4` and `autoload-dev.psr-4` maps.
3. Build a list of `(namespace_prefix, Vec<directory>)` pairs. PSR-4 allows a prefix to map to either a single string or an array of directory paths. Both forms must be parsed. Sort pairs by prefix length descending (longest prefix wins).
4. Given the fully-qualified class name `App\Services\PaymentService`:
   - Strip the short class name (`PaymentService`) from the end → get namespace `App\Services`
   - For each `(prefix, dirs)` pair: check if the fully-qualified name starts with `prefix`
   - On match: use the **first** directory in `dirs` (mirrors Composer's autoloader behaviour). The relative file path = `dirs[0]` + remaining namespace parts (backslash → `/`) + `ClassName.php`
5. If no match is found: return a descriptive error to the user.
6. Combine with `worktree.root_path()` to get the absolute file path.

### Example

`composer.json`:
```json
{
  "autoload": {
    "psr-4": {
      "App\\": "src/"
    }
  }
}
```

Input: `App\Services\PaymentService`  
Match: prefix `App\` → dir `src/`  
Remaining: `Services\PaymentService`  
Result: `src/Services/PaymentService.php`

---

## File Content Generation (`generator.rs`)

All generated files follow this structure:

```php
<?php

declare(strict_types=1);

namespace <Namespace>;

<keyword> <ShortName>
{
}
```

- `<?php` — opening tag
- `declare(strict_types=1);` — strict types, always present
- `namespace <Namespace>;` — derived from the input, everything except the short class name
- blank line before the type declaration
- `<keyword>` is one of: `class`, `interface`, `enum`, `trait`, `abstract class`
- Opening `{` on the same line as the declaration (PSR-12 style)
- Enums are generated as **pure enums** (no backing type). Backed enums (`enum Status: string`) are out of scope for v0.1.

### Example outputs per type

**class:** `class PaymentService\n{\n}`  
**interface:** `interface PaymentInterface\n{\n}`  
**enum:** `enum Status\n{\n}`  
**trait:** `trait HasTimestamps\n{\n}`  
**abstract class:** `abstract class BaseModel\n{\n}`

---

## File Writing (`lib.rs`)

The extension runs in a WebAssembly sandbox and cannot write files directly. It uses `process::Command` to invoke `sh` with a **base64-encoded** payload to eliminate all shell-escaping concerns:

```rust
// Pseudo-code
let b64 = base64_encode(&file_content);
let cmd = format!(
    "mkdir -p '{dir}' && printf '%s' '{b64}' | base64 -d > '{file_path}'"
);
process::Command::new("sh")
    .args(["-c", &cmd])
    .output()
```

- `base64 -d` is available on both macOS (`/usr/bin/base64`) and Linux (`coreutils`).
- Only the base64 alphabet characters appear in the shell argument, so no further escaping is needed.
- Directory and file path are wrapped in single quotes; single quotes in paths are escaped as `'\''`.
- The `process:exec` capability must grant `sh`.

---

## Slash Command Output

On success, the command returns:

```
Created: src/Services/PaymentService.php

<?php

declare(strict_types=1);

namespace App\Services;

class PaymentService
{
}
```

On error (e.g., no matching PSR-4 prefix, file already exists, write failure):

```
Error: No PSR-4 prefix found for namespace "App\Services" in composer.json.
```

---

## Error Cases

| Situation | Response |
|---|---|
| `composer.json` not found in worktree | Error message explaining how to set up PSR-4 |
| `composer.json` has no `autoload.psr-4` section | Error with guidance |
| No PSR-4 prefix matches the given namespace | Error listing available prefixes |
| Target file already exists | Error: file already exists at `<path>` |
| Argument is empty or malformed | Error with usage hint |
| `sh` command fails (permission, etc.) | Error with the shell error output |
| No worktree available (file opened outside a project) | Error: command requires an open project with a `composer.json` |

---

## Capabilities

```toml
[[capabilities]]
kind = "process:exec"
command = "sh"
args = ["-c", "**"]
```

Users who restrict capabilities can override this in their Zed settings. The extension does not download any files and does not require network access.

---

## Dependencies (`Cargo.toml`)

```toml
[dependencies]
zed_extension_api = "0.4"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

`serde_json` is used to parse `composer.json`. No other external dependencies.

---

## Testing Strategy

Unit tests for pure functions (no I/O):

- `composer.rs`: parse various `composer.json` shapes, resolve namespace → path
- `generator.rs`: generate content for each file type, verify output string
- `namespace.rs`: namespace ↔ path roundtrip

Integration test: install as dev extension in Zed, create a test PHP project with a known `composer.json`, run each slash command, verify files created on disk.

---

## Publishing

The extension will be published to the [zed-industries/extensions](https://github.com/zed-industries/extensions) registry by submitting a pull request that adds the repository as a git submodule.

License: MIT (required by Zed extension registry).
