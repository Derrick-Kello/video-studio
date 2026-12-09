//! Getting the AI tools onto a machine: each agent's official installer and its sign-in command.
//! The app only ever runs commands from this list, never text from the UI.

use serde::Serialize;

#[derive(Serialize, Clone, Copy, Debug)]
pub struct Installer {
    pub id: &'static str,
    pub name: &'static str,
    /// Official installer for macOS and Linux, run with bash.
    pub unix: Option<&'static str>,
    /// Official installer for Windows, run with PowerShell.
    pub windows: Option<&'static str>,
    /// What to run in a terminal to sign in (interactive); None when no sign-in is needed.
    pub signin: Option<&'static str>,
    pub docs: &'static str,
}

pub const INSTALLERS: &[Installer] = &[
    Installer { id: "claude", name: "Claude Code", unix: Some("curl -fsSL https://claude.ai/install.sh | bash"), windows: Some("irm https://claude.ai/install.ps1 | iex"), signin: Some("claude"), docs: "https://docs.claude.com/en/docs/claude-code/setup" },
    Installer { id: "opencode", name: "OpenCode", unix: Some("curl -fsSL https://opencode.ai/install | bash"), windows: Some("npm install -g opencode-ai"), signin: Some("opencode auth login"), docs: "https://opencode.ai/docs" },
    Installer { id: "codex", name: "Codex CLI", unix: Some("npm install -g @openai/codex"), windows: Some("npm install -g @openai/codex"), signin: Some("codex login"), docs: "https://github.com/openai/codex" },
    Installer { id: "gemini", name: "Gemini CLI", unix: Some("npm install -g @google/gemini-cli"), windows: Some("npm install -g @google/gemini-cli"), signin: Some("gemini"), docs: "https://github.com/google-gemini/gemini-cli" },
    Installer { id: "antigravity", name: "Antigravity CLI", unix: Some("curl -fsSL https://antigravity.google/cli/install.sh | bash"), windows: Some("irm https://antigravity.google/cli/install.ps1 | iex"), signin: Some("agy"), docs: "https://antigravity.google/docs/cli/install" },
    Installer { id: "cursor", name: "Cursor CLI", unix: Some("curl https://cursor.com/install -fsS | bash"), windows: None, signin: Some("cursor-agent login"), docs: "https://cursor.com/cli" },
    Installer { id: "qwen", name: "Qwen Code", unix: Some("npm install -g @qwen-code/qwen-code@latest"), windows: Some("npm install -g @qwen-code/qwen-code@latest"), signin: Some("qwen"), docs: "https://github.com/QwenLM/qwen-code" },
    Installer { id: "ollama", name: "Ollama (local models)", unix: Some("curl -fsSL https://ollama.com/install.sh | sh"), windows: None, signin: None, docs: "https://ollama.com/download" },
];

pub fn find(id: &str) -> Option<&'static Installer> {
    INSTALLERS.iter().find(|i| i.id == id)
}

/// (program, args) that run an installer here, or None when this OS needs the docs instead.
/// macOS gets the Ollama app from its download page rather than the Linux script.
pub fn install_command(i: &Installer, os: &str) -> Option<(&'static str, Vec<String>)> {
    match os {
        "windows" => i.windows.map(|c| ("powershell", vec!["-NoProfile".into(), "-ExecutionPolicy".into(), "Bypass".into(), "-Command".into(), c.into()])),
        "macos" if i.id == "ollama" => None,
        _ => i.unix.map(|c| ("bash", vec!["-lc".into(), c.into()])),
    }
}

/// (program, args) that open a terminal window running `command`, so the user can sign in there.
pub fn terminal_command(command: &str, os: &str) -> (&'static str, Vec<String>) {
    match os {
        "macos" => {
            let script = format!("tell application \"Terminal\"\nactivate\ndo script \"{}\"\nend tell", command.replace('\\', "\\\\").replace('"', "\\\""));
            ("osascript", vec!["-e".into(), script])
        }
        "windows" => ("cmd", vec!["/c".into(), "start".into(), "cmd".into(), "/k".into(), command.into()]),
        _ => ("x-terminal-emulator", vec!["-e".into(), "bash".into(), "-lc".into(), format!("{command}; exec bash")]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_agent_has_an_installer_or_docs() {
        for (id, _, _) in crate::providers::AGENT_CLIS {
            let i = find(id).unwrap_or_else(|| panic!("no installer entry for {id}"));
            assert!(i.unix.is_some() && i.docs.starts_with("https://"), "{id}");
        }
        assert!(find("nope").is_none());
    }

    #[test]
    fn builds_install_and_terminal_commands_per_os() {
        let claude = find("claude").unwrap();
        assert_eq!(install_command(claude, "macos").unwrap(), ("bash", vec!["-lc".into(), "curl -fsSL https://claude.ai/install.sh | bash".into()]));
        assert_eq!(install_command(claude, "windows").unwrap().0, "powershell");
        assert!(install_command(find("ollama").unwrap(), "macos").is_none());
        assert!(install_command(find("cursor").unwrap(), "windows").is_none());
        let (prog, args) = terminal_command("opencode auth login", "macos");
        assert_eq!(prog, "osascript");
        assert!(args[1].contains("do script \"opencode auth login\""));
        assert_eq!(terminal_command("codex login", "windows").1.last().unwrap(), "codex login");
    }
}
