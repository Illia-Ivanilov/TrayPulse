# Questions for the user

Template: Problem / Options (pros/cons) / Recommendation / What is blocked.

Problem: rust-analyzer and `cargo` (the Stop hook, the check command) share `target/` and can block each other ("waiting for file lock").
Options: set `rust-analyzer.cargo.targetDir` so the language server builds elsewhere. How to pass that setting to the `rust-analyzer-lsp` plugin of Claude Code is unverified.
Recommendation: verify the plugin's config first; do not rely on it until then.
What is blocked: nothing; only slower builds when both run at once.
