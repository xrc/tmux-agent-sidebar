#!/usr/bin/env bash
# Thin wrapper: delegates to the Rust binary. Called by Claude Code /
# Codex / Grok hooks (settings.json / hooks/*.json).
#
# Why this file exists even though `tmux-agent-sidebar setup` can emit
# absolute binary paths:
#
# 1. Late binding. settings.json only needs to know where `hook.sh`
#    lives. The actual binary is resolved fresh on every hook fire, so
#    the user can move or rebuild the binary (bin/ ↔ target/release/,
#    relocate the plugin dir, swap install methods) without having to
#    regenerate their agent config. Without this indirection, any
#    setup-generated path becomes a stale snapshot the moment the
#    binary moves.
#
# 2. Graceful absence. If the binary is missing — during a rebuild,
#    mid-uninstall, or on a fresh clone before `cargo build` — this
#    script exits 0 silently, so the agent session never sees a hook
#    failure. A direct binary invocation would surface "no such file"
#    errors into the user's workflow.
#
# Keep this wrapper small and side-effect-free. Any logic that needs to
# know event semantics belongs in the Rust `hook` subcommand.
PLUGIN_DIR="$(cd "$(dirname "$0")" && pwd -P)"
# Fallback location used when this script is executed from a Claude Code
# plugin install (e.g. `${CLAUDE_PLUGIN_ROOT}/hook.sh`). The plugin cache
# never contains the binary, so hop over to the tmux plugin directory
# where TPM placed it.
TPM_DIR="$HOME/.tmux/plugins/tmux-agent-sidebar"
if [ -x "$PLUGIN_DIR/bin/tmux-agent-sidebar" ]; then
  BIN="$PLUGIN_DIR/bin/tmux-agent-sidebar"
elif [ -x "$PLUGIN_DIR/target/release/tmux-agent-sidebar" ]; then
  BIN="$PLUGIN_DIR/target/release/tmux-agent-sidebar"
elif [ -x "$TPM_DIR/bin/tmux-agent-sidebar" ]; then
  BIN="$TPM_DIR/bin/tmux-agent-sidebar"
elif [ -x "$TPM_DIR/target/release/tmux-agent-sidebar" ]; then
  BIN="$TPM_DIR/target/release/tmux-agent-sidebar"
elif command -v tmux-agent-sidebar &>/dev/null; then
  BIN="tmux-agent-sidebar"
else
  exit 0
fi

# Grok Build TUI loads Claude Code hooks for compatibility (see
# [compat.claude] hooks). Those registrations hardcode `hook.sh claude
# <event>`, so a Grok pane would be labeled "claude" and flip between
# claude/grok when both hook sets fire. Grok always injects GROK_* env
# vars on hook processes — when any of them is set, force agent=grok
# and keep the event name from argv (or map from GROK_HOOK_EVENT).
if [ -n "${GROK_SESSION_ID:-}${GROK_HOOK_EVENT:-}${GROK_WORKSPACE_ROOT:-}" ]; then
  event="${2:-}"
  if [ -z "$event" ] && [ -n "${GROK_HOOK_EVENT:-}" ]; then
    # GROK_HOOK_EVENT is snake_case (e.g. post_tool_use); convert to the
    # kebab external names the binary expects (activity-log for PostToolUse).
    case "$GROK_HOOK_EVENT" in
      session_start) event="session-start" ;;
      session_end) event="session-end" ;;
      user_prompt_submit) event="user-prompt-submit" ;;
      notification) event="notification" ;;
      stop) event="stop" ;;
      stop_failure) event="stop-failure" ;;
      permission_denied) event="permission-denied" ;;
      subagent_start) event="subagent-start" ;;
      subagent_stop|subagent_end) event="subagent-stop" ;;
      post_tool_use) event="activity-log" ;;
      *) event=$(printf '%s' "$GROK_HOOK_EVENT" | tr '_' '-') ;;
    esac
  fi
  if [ -n "$event" ]; then
    set -- grok "$event"
  else
    set -- grok
  fi
fi

exec "$BIN" hook "$@"
