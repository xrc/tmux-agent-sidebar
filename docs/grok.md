# Grok CLI Support

Status: **working (v1 + enriched hooks)** on this fork. The sidebar tracks
Grok Build TUI panes via lifecycle hooks, same pattern as Claude Code /
Codex / OpenCode. Branch **`grok-fork-adapter`** consumes Grok's
`feat/enriched-hooks` payloads (`CwdChanged`, tasks, `isBackgrounded`,
worktree events).

Upstream Grok hook reference (local install):
`~/.grok/docs/user-guide/10-hooks.md`.

Implementation: `src/adapter/grok.rs`, `hook.sh`, `Makefile` install targets.

---

## Quick start (this fork)

Example clone (Grok adapter work):

```bash
git clone git@github.com:xrc/tmux-agent-sidebar.git
cd tmux-agent-sidebar
# browse: https://github.com/xrc/tmux-agent-sidebar
git checkout grok-fork-adapter   # or feat/grok-upstream-adapter for base v1
make install-grok                # link TPM → fork, build, install, write hooks
```

If you already have a checkout:

```bash
cd <path-to-this-fork>
git checkout grok-fork-adapter
make install-grok
```

Then:

1. Restart the sidebar (`prefix + e` off → on).
2. Restart Grok (so config + hooks load).
3. Confirm Grok only uses Grok hooks (see [Grok config](#grok-config-only-grok-hooks)).

---

## What works

| Feature | Support | Notes |
|---------|---------|--------|
| Status `running` / `idle` / `error` | ✓ | Prompt / Stop / StopFailure |
| Prompt + response preview | ✓ | UserPromptSubmit / Stop |
| Waiting + permission | ✓ | Notification, PermissionDenied |
| Activity log | ✓ | PostToolUse → normalized tool names |
| Subagents | ✓ | SubagentStart / SubagentStop (`subagentId` / `subagentType`) |
| Desktop notifications | ✓ | Shared Stop / Notification paths |
| Permission badge | ✓ | Envelope `permissionMode` |
| Git / elapsed time | ✓ | Pane cwd + existing git worker |
| Task progress | ✓ | `TaskCreated` / `TaskCompleted` (`taskId`, `taskSubject`) |
| Background shell badge | ✓ | PostToolUse `isBackgrounded` + tool `background` → `@pane_bg_cmd` |
| Worktree lifecycle hooks | ✓ | `WorktreeCreate` / `WorktreeRemove` (Grok fire sites may lag) |
| Mid-session CwdChanged | ✓ | Envelope `cwd` + optional `previousCwd` |
| Agent identity | ✓ | Envelope `agent: "grok"`; hook path still forces label `grok` |

Hook events wired in `GrokAdapter::HOOK_REGISTRATIONS`:

`SessionStart`, `SessionEnd`, `UserPromptSubmit`, `Notification`, `Stop`,
`StopFailure`, `PermissionDenied`, `CwdChanged`, `SubagentStart`,
`SubagentStop`, `PostToolUse` → activity-log, `TaskCreated`,
`TaskCompleted`, `WorktreeCreate`, `WorktreeRemove`.

Not used: `PreToolUse`, `PostToolUseFailure`, `PreCompact` / `PostCompact`,
Claude-only `TeammateIdle`.

---

## Architecture (short)

```text
Grok hooks (~/.grok/hooks/*.json)
  → bash …/hook.sh grok <event>
  → tmux-agent-sidebar hook grok <event>
  → GrokAdapter::parse (camelCase + snake_case)
  → pane options + /tmp/tmux-agent-activity_<pane>.log
  → sidebar TUI
```

- **Adapter** (`src/adapter/grok.rs`): maps Grok payloads; normalizes tools
  (`run_terminal_command` → `Bash`, `read_file` → `Read`, …).
- **Setup**: `tmux-agent-sidebar setup grok` (or `make hooks-grok`) writes
  `~/.grok/hooks/tmux-agent-sidebar.json` from `HOOK_REGISTRATIONS`.
- **Identity**: agent label is always `grok` when `GROK_*` env vars are set
  (`hook.sh` + `cmd_hook`), so Claude-compat registrations cannot relabel the pane.

---

## Grok config: only Grok hooks

Grok loads Claude/Cursor hooks by default. Those hardcode `hook.sh claude …`
and cause **claude ↔ grok** label flips (and can wipe the row on a spurious
SessionEnd).

**Required for a clean experience:**

```toml
# ~/.grok/config.toml
[compat.claude]
hooks = false

[compat.cursor]
hooks = false
```

Skills / rules / MCP compat are unchanged; only **hooks** are disabled.
Real Claude Code is unaffected.

Hooks file:

```text
~/.grok/hooks/tmux-agent-sidebar.json
```

Reload: in Grok, `/hooks` then `r`, or fully restart Grok.

---

## Hardening (already in tree)

| Issue | Fix |
|-------|-----|
| Claude-compat hooks label pane `claude` | Disable foreign hooks; force agent `grok` when `GROK_*` is set |
| macOS binary `grok-macos-aarc` ≠ `grok` | Process match accepts `grok` and `grok-*` |
| False “agent gone” cleared row + **deleted activity log** | Process match + skip SessionEnd teardown while Grok is still alive |
| Notices “missing hooks” after fix | Re-scan on Notices popup open; hooks must use plugin `hook.sh` path |
| Activity empty after clear | Log is on disk under `/tmp/`; rebuilds as tools run; select the Grok row |

---

## Makefile targets

| Target | Purpose |
|--------|---------|
| `make install-grok` | `link-tpm` + release build + hooks JSON |
| `make install` | `link-tpm` + release → `bin/` |
| `make link-tpm` | Symlink `~/.tmux/plugins/tmux-agent-sidebar` → this repo |
| `make check-link` | Verify that symlink |
| `make hooks-grok` | Rewrite `~/.grok/hooks/tmux-agent-sidebar.json` only |
| `make update-main` | Fetch hiroppy + merge into local `main` (clean tree required) |
| `make update-main PUSH_MAIN=1` | Same + `git push origin main` |
| `make test-grok` | Unit tests for adapter / setup / spawn modes |
| `make uninstall-grok` | Remove installed binary + Grok hooks file |

---

## Fork maintenance

Work lives on a fork of `hiroppy/tmux-agent-sidebar`. Day-to-day install is
this checkout; hiroppy remains the product upstream.

### Remotes

| Remote | URL |
|--------|-----|
| `origin` | Your GitHub fork (example: `git@github.com:xrc/tmux-agent-sidebar.git`) |
| `upstream` | `https://github.com/hiroppy/tmux-agent-sidebar.git` |

Example:

```bash
git clone git@github.com:xrc/tmux-agent-sidebar.git
cd tmux-agent-sidebar
# one-time if missing (also done by make update-main)
git remote add upstream https://github.com/hiroppy/tmux-agent-sidebar.git
```

### Feature branch

```text
grok-fork-adapter
```

Forked from `feat/grok-upstream-adapter` to consume Grok `feat/enriched-hooks`
payloads. Use a branch so Grok work is not mixed into local `main` until you
want it. A branch is better for a PR to hiroppy.

### TPM → fork

```bash
make link-tpm      # real TPM clone → PLUGIN_DIR.bak.<timestamp>, then symlink
make check-link
```

`make install` / `install-grok` call `link-tpm` first (no-op if already correct).

### Pull hiroppy, then update the feature branch

Working tree must be **clean** (commit or stash first).

```bash
cd <path-to-this-fork>
git checkout grok-fork-adapter
git status                    # clean

make update-main              # fetch hiroppy → merge into local main
# make update-main PUSH_MAIN=1   # also push fork main

git merge main                # still on grok-fork-adapter after update-main
make install-grok
# restart sidebar
```

### After TPM `prefix + I`

If the plugin path is no longer a symlink to this fork:

```bash
make link-tpm
make install-grok
```

### PR to hiroppy (when ready)

```bash
git checkout grok-fork-adapter
git push -u origin grok-fork-adapter
gh pr create --repo hiroppy/tmux-agent-sidebar
# or open the compare URL on GitHub: <your-fork>:grok-fork-adapter → hiroppy:main
```

---

## Smoke checklist

1. `make check-link` OK.
2. Sidebar row: **grok** (never flips to **claude**).
3. Prompt → **running** → tools → **idle**.
4. Activity tab shows tools for the selected Grok pane.
5. Optional: `tmux show-options -p | rg pane_agent` in the Grok pane → `grok`.
6. Enriched: mid-session `cd` updates cwd; `background: true` shell → status
   **background** / `@pane_bg_cmd`; task hooks set attention when completed.

### Minimal test prompt

```text
Reply "sidebar-test: start". Read AGENTS.md (one-sentence summary).
Grep the repo for GROK_AGENT. Run: pwd && date +%H:%M:%S.
Write only /tmp/tmux-agent-sidebar-grok-smoke.txt with one line "ok".
Final line exactly: sidebar-test: done
```

---

## Known gaps / future work

- Capture redacted real hook payloads for Stop / Notification / Subagent
  fields if edge cases appear.
- Optional: `PostToolUseFailure` → activity or error styling.
- Task progress and background-shell UI need Grok-side signals that do not
  exist yet.
- Website agent matrix / getting-started page for Grok (upstream PR material).

---

## Code map

| Path | Role |
|------|------|
| `src/adapter/grok.rs` | `HOOK_REGISTRATIONS` + `parse()` |
| `src/event/adapter.rs` | `resolve_adapter("grok")` |
| `src/tmux/types.rs` | `GROK_AGENT`, `AgentType::Grok` |
| `src/process.rs` | Match `grok` / `grok-*` binaries |
| `src/cli/hook.rs` | Force agent `grok` when `GROK_*` env set |
| `src/cli/hook/handlers/session.rs` | Skip SessionEnd wipe while Grok alive |
| `hook.sh` | Thin wrapper + Grok env remapping |
| `Makefile` | link-tpm, install-grok, update-main |
| `src/cli/setup/mod.rs` | `setup grok` snippet + config path |
