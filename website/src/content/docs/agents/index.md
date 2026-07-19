---
title: Agent support overview
description: What the sidebar shows for Claude Code, Codex, OpenCode, and Grok, side by side.
---

Claude Code, Codex, OpenCode, and Grok work with the sidebar, but they expose different sets of hooks — so the sidebar's surface area is narrower for Codex, OpenCode, and Grok than it is for Claude Code.

## Feature support by agent

| Feature                                  | Claude Code | Codex        | OpenCode     | Grok         | Notes                                                                                                                           |
| ---------------------------------------- | ----------- | ------------ | ------------ | ------------ | ------------------------------------------------------------------------------------------------------------------------------- |
| Base status tracking                    | ✓           | ✓            | ✓            | ✓            | Covers `running`, `idle`, and `error`; `waiting` and `background` depend on agent-specific hooks                                |
| Prompt text display                      | ✓           | ✓            | ✓            | ✓            | Saved from `UserPromptSubmit`                                                                                                   |
| Response text display (`▷ ...`)          | ✓           | ✓            | ✓            | ✓            | Populated from the `Stop` payload                                                                                                |
| Background shell state                   | ✓           | —            | —            | —            | Claude Bash tools can report `run_in_background`; other agents do not currently document a background Bash flag                 |
| Waiting status + wait reason             | ✓           | —            | ✓            | ✓            | Grok and OpenCode map permission / notification hooks; Claude also has `TeammateIdle`                                           |
| API failure reason display               | ✓           | —            | ✓            | ✓            | `StopFailure` is wired for Claude, OpenCode, and Grok                                                                           |
| Permission badge                         | ✓ (`plan` / `edit` / `auto` / `!`) | ✓ (`auto` / `!` only) | — | ✓ (from hooks) | Codex badges are inferred from process arguments; Grok modes come from hook payloads                                    |
| Git branch display                       | ✓           | ✓            | ✓            | ✓            | Uses the pane `cwd`; Claude updates dynamically via `CwdChanged`                                                                |
| Elapsed time                             | ✓           | ✓            | ✓            | ✓            | Since the last prompt                                                                                                            |
| Task progress                            | ✓           | —            | —            | —            | Requires Claude task hooks; Grok does not document task lifecycle events                                                        |
| Task lifecycle notifications             | ✓           | ✓ (`Stop` only) | ✓            | ✓            | `Stop` desktop notifications fire for supported agents. Extra notification kinds vary.                                          |
| Sub-agent display                        | ✓           | —            | —            | ✓            | Requires `SubagentStart` / `SubagentStop`                                                                                        |
| Activity log                             | ✓           | ✓ (Bash only) | ✓            | ✓            | Grok tool names are normalized to the shared vocabulary (`run_terminal_command` → `Bash`, …)                                    |
| Worktree lifecycle tracking              | ✓           | —            | —            | —            | Requires `WorktreeCreate` / `WorktreeRemove`                                                                                     |
