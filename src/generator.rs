#[derive(Debug, Clone, Copy)]
pub enum PhpFileType {
    Class,
    Interface,
    Enum,
    Trait,
    AbstractClass,
}

impl PhpFileType {
    fn keyword(&self) -> &'static str {
        match self {
            PhpFileType::Class => "final readonly class",
            PhpFileType::Interface => "interface",
            PhpFileType::Enum => "enum",
            PhpFileType::Trait => "trait",
            PhpFileType::AbstractClass => "abstract class",
        }
    }
}

/// Generate PHP file content for the given type, namespace, and short class name.
///
/// # Preconditions
/// - `namespace` must be a non-empty, valid PHP namespace (e.g. `App\Services`)
/// - `short_name` must be a valid PHP identifier (e.g. `PaymentService`); validate with
///   `namespace::is_valid_php_identifier` before calling
///
/// Callers are responsible for validation; passing empty or invalid inputs will produce
/// syntactically invalid PHP.
pub fn generate(file_type: PhpFileType, namespace: &str, short_name: &str) -> String {
    format!(
        "<?php\n\ndeclare(strict_types=1);\n\nnamespace {};\n\n{} {}\n{{\n}}\n",
        namespace,
        file_type.keyword(),
        short_name,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_class_output() {
        let result = generate(PhpFileType::Class, "App\\Services", "PaymentService");
        assert_eq!(
            result,
            "<?php\n\ndeclare(strict_types=1);\n\nnamespace App\\Services;\n\nfinal readonly class PaymentService\n{\n}\n"
        );
    }

    #[test]
    fn test_interface_output() {
        let result = generate(PhpFileType::Interface, "App\\Contracts", "PaymentInterface");
        assert_eq!(
            result,
            "<?php\n\ndeclare(strict_types=1);\n\nnamespace App\\Contracts;\n\ninterface PaymentInterface\n{\n}\n"
        );
    }

    #[test]
    fn test_enum_output() {
        let result = generate(PhpFileType::Enum, "App\\Enums", "Status");
        assert_eq!(
            result,
            "<?php\n\ndeclare(strict_types=1);\n\nnamespace App\\Enums;\n\nenum Status\n{\n}\n"
        );
    }

    #[test]
    fn test_trait_output() {
        let result = generate(PhpFileType::Trait, "App\\Concerns", "HasTimestamps");
        assert_eq!(
            result,
            "<?php\n\ndeclare(strict_types=1);\n\nnamespace App\\Concerns;\n\ntrait HasTimestamps\n{\n}\n"
        );
    }

    #[test]
    fn test_abstract_class_output() {
        let result = generate(PhpFileType::AbstractClass, "App\\Models", "BaseModel");
        assert_eq!(
            result,
            "<?php\n\ndeclare(strict_types=1);\n\nnamespace App\\Models;\n\nabstract class BaseModel\n{\n}\n"
        );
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
