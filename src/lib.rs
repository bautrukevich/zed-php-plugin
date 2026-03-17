use zed_extension_api as zed;
use zed::{Extension, SlashCommand, SlashCommandOutput, Worktree};

mod namespace;
mod generator;
mod composer;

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
