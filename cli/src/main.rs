use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process;

use clap::{Parser, Subcommand};

use php_tools_cli::create::{create_php_file, find_composer_root};
use php_tools_core::composer::Psr4Mapping;
use php_tools_core::generator::PhpFileType;

#[derive(Parser)]
#[command(name = "php-tools", about = "PHP file generator for Zed editor")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Class {
        dir: PathBuf,
    },
    Interface {
        dir: PathBuf,
    },
    Enum {
        dir: PathBuf,
    },
    Trait {
        dir: PathBuf,
    },
    #[command(name = "abstract")]
    Abstract {
        dir: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();

    let (dir, file_type) = match cli.command {
        Command::Class { dir } => (dir, PhpFileType::Class),
        Command::Interface { dir } => (dir, PhpFileType::Interface),
        Command::Enum { dir } => (dir, PhpFileType::Enum),
        Command::Trait { dir } => (dir, PhpFileType::Trait),
        Command::Abstract { dir } => (dir, PhpFileType::AbstractClass),
    };

    // Prompt for identifier name on stderr so it doesn't pollute stdout output.
    let label = match file_type {
        PhpFileType::Class | PhpFileType::AbstractClass => "Class name",
        PhpFileType::Interface => "Interface name",
        PhpFileType::Enum => "Enum name",
        PhpFileType::Trait => "Trait name",
    };
    eprint!("{}: ", label);
    io::stderr().flush().ok();

    let stdin = io::stdin();
    let class_name = stdin
        .lock()
        .lines()
        .next()
        .unwrap_or_else(|| Ok(String::new()))
        .unwrap_or_default();
    let class_name = class_name.trim().to_string();

    if class_name.is_empty() {
        eprintln!("Error: class name must not be empty");
        process::exit(1);
    }

    // Locate composer.json root by walking up from dir.
    let composer_root = match find_composer_root(&dir) {
        Some(root) => root,
        None => {
            eprintln!(
                "Error: no composer.json found in '{}' or any parent directory",
                dir.display()
            );
            process::exit(1);
        }
    };

    // Parse PSR-4 mapping from composer.json.
    let composer_json_path = composer_root.join("composer.json");
    let composer_json = match std::fs::read_to_string(&composer_json_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!(
                "Error: failed to read '{}': {}",
                composer_json_path.display(),
                e
            );
            process::exit(1);
        }
    };

    let mapping = match Psr4Mapping::from_json(&composer_json) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    };

    // Create the PHP file.
    match create_php_file(&dir, &class_name, file_type, &composer_root, &mapping) {
        Ok(path) => {
            println!("{}", path.display());
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}
