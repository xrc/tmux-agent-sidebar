use serde_json::{Map, Value};

use crate::event::{AgentEvent, AgentEventKind, EventAdapter};
use crate::tmux::GROK_AGENT;
use crate::tool_name::CanonicalTool;

use super::{HookRegistration, json_str, json_value_or_null};

pub struct GrokAdapter;

impl GrokAdapter {
    /// Single source of truth for Grok Build TUI hook wiring. Verified against
    /// Grok's lifecycle hook docs (`~/.grok/docs/user-guide/10-hooks.md`) and
    /// the `feat/enriched-hooks` payloads (`agent`, `permissionMode`,
    /// `CwdChanged`, `isBackgrounded`, task + worktree lifecycle).
    ///
    /// Intentionally omits `TeammateIdle` (Claude-only) and compaction /
    /// pre-tool events the sidebar does not surface.
    ///
    /// Payload field names prefer Grok's camelCase envelope (`sessionId`,
    /// `toolName`, …) and fall back to Claude-style snake_case so fixtures
    /// and Claude-compat payloads still parse.
    pub const HOOK_REGISTRATIONS: &'static [HookRegistration] = &[
        HookRegistration {
            trigger: "SessionStart",
            matcher: None,
            kind: AgentEventKind::SessionStart,
        },
        HookRegistration {
            trigger: "SessionEnd",
            matcher: None,
            kind: AgentEventKind::SessionEnd,
        },
        HookRegistration {
            trigger: "UserPromptSubmit",
            matcher: None,
            kind: AgentEventKind::UserPromptSubmit,
        },
        HookRegistration {
            trigger: "Notification",
            matcher: None,
            kind: AgentEventKind::Notification,
        },
        HookRegistration {
            trigger: "Stop",
            matcher: None,
            kind: AgentEventKind::Stop,
        },
        HookRegistration {
            trigger: "StopFailure",
            matcher: None,
            kind: AgentEventKind::StopFailure,
        },
        HookRegistration {
            trigger: "PermissionDenied",
            matcher: None,
            kind: AgentEventKind::PermissionDenied,
        },
        HookRegistration {
            trigger: "CwdChanged",
            matcher: None,
            kind: AgentEventKind::CwdChanged,
        },
        HookRegistration {
            trigger: "SubagentStart",
            matcher: None,
            kind: AgentEventKind::SubagentStart,
        },
        HookRegistration {
            trigger: "SubagentStop",
            matcher: None,
            kind: AgentEventKind::SubagentStop,
        },
        // Upstream trigger stays PostToolUse; internal kind is ActivityLog
        // (same pattern as Claude / Codex).
        HookRegistration {
            trigger: "PostToolUse",
            matcher: None,
            kind: AgentEventKind::ActivityLog,
        },
        HookRegistration {
            trigger: "TaskCreated",
            matcher: None,
            kind: AgentEventKind::TaskCreated,
        },
        HookRegistration {
            trigger: "TaskCompleted",
            matcher: None,
            kind: AgentEventKind::TaskCompleted,
        },
        HookRegistration {
            trigger: "WorktreeCreate",
            matcher: None,
            kind: AgentEventKind::WorktreeCreate,
        },
        HookRegistration {
            trigger: "WorktreeRemove",
            matcher: None,
            kind: AgentEventKind::WorktreeRemove,
        },
    ];
}

/// Read camelCase first, then snake_case. Empty string if both missing.
fn field<'a>(input: &'a Value, camel: &str, snake: &str) -> &'a str {
    let c = json_str(input, camel);
    if !c.is_empty() {
        return c;
    }
    json_str(input, snake)
}

fn optional_field(input: &Value, camel: &str, snake: &str) -> Option<String> {
    let s = field(input, camel, snake);
    if s.is_empty() { None } else { Some(s.into()) }
}

fn value_field(input: &Value, camel: &str, snake: &str) -> Value {
    if let Some(v) = input.get(camel) {
        return v.clone();
    }
    json_value_or_null(input, snake)
}

/// Grok tools use snake_case IDs (`run_terminal_command`, `read_file`, …).
/// Normalize to the shared PascalCase vocabulary so activity labels and
/// color strategies stay agent-agnostic.
fn normalize_tool_name(raw: &str) -> String {
    let canonical = match raw {
        "run_terminal_command" | "Bash" => CanonicalTool::Bash,
        "read_file" | "Read" => CanonicalTool::Read,
        "search_replace" | "Edit" | "MultiEdit" => CanonicalTool::Edit,
        "write" | "Write" => CanonicalTool::Write,
        "grep" | "Grep" => CanonicalTool::Grep,
        "list_dir" | "Glob" | "ListDir" => CanonicalTool::Glob,
        "web_search" | "WebSearch" => CanonicalTool::WebSearch,
        "web_fetch" | "WebFetch" => CanonicalTool::WebFetch,
        "spawn_subagent" | "Task" | "Agent" => CanonicalTool::Agent,
        other => return other.to_string(),
    };
    canonical.as_str().to_string()
}

/// Copy common Grok input keys onto the snake_case names the label
/// extractor expects. Keys are added alongside originals.
///
/// For Bash, also map Grok's `background` bool onto `run_in_background`
/// so the shared activity handler can set `@pane_bg_cmd`.
fn normalize_tool_input(tool_name: &str, input: Value) -> Value {
    let Value::Object(mut map) = input else {
        return input;
    };
    let rewrites: &[(&str, &str)] = match tool_name {
        "Read" | "Write" | "Edit" => &[
            ("target_file", "file_path"),
            ("file_path", "file_path"),
            ("path", "file_path"),
            ("filePath", "file_path"),
        ],
        "Grep" => &[("pattern", "pattern"), ("path", "path")],
        "Bash" => &[
            ("background", "run_in_background"),
            ("runInBackground", "run_in_background"),
        ],
        _ => &[],
    };
    copy_keys(&mut map, rewrites);
    Value::Object(map)
}

/// True when PostToolUse payload marks the tool as backgrounded (envelope
/// `isBackgrounded`) or when the tool input already requests background.
fn payload_is_backgrounded(input: &Value) -> bool {
    for key in ["isBackgrounded", "is_backgrounded"] {
        if input.get(key).and_then(|v| v.as_bool()) == Some(true) {
            return true;
        }
    }
    false
}

/// Ensure activity-log consumers see `run_in_background: true` when Grok
/// reports backgrounding via the envelope flag (not only tool input).
fn inject_background_flag(mut tool_input: Value) -> Value {
    match &mut tool_input {
        Value::Object(map) => {
            map.insert("run_in_background".into(), Value::Bool(true));
        }
        other => {
            let mut map = Map::new();
            map.insert("run_in_background".into(), Value::Bool(true));
            if !other.is_null() {
                map.insert("_original".into(), other.clone());
            }
            return Value::Object(map);
        }
    }
    tool_input
}

fn copy_keys(map: &mut Map<String, Value>, pairs: &[(&str, &str)]) {
    for (src, dst) in pairs {
        if map.contains_key(*dst) {
            continue;
        }
        if let Some(value) = map.get(*src).cloned() {
            map.insert((*dst).to_string(), value);
        }
    }
}

fn first_nonempty<'a>(input: &'a Value, keys: &[(&str, &str)]) -> &'a str {
    for (camel, snake) in keys {
        let v = field(input, camel, snake);
        if !v.is_empty() {
            return v;
        }
    }
    ""
}

impl EventAdapter for GrokAdapter {
    fn parse(&self, event_name: &str, input: &Value) -> Option<AgentEvent> {
        match event_name {
            "session-start" => Some(AgentEvent::SessionStart {
                agent: GROK_AGENT.into(),
                cwd: field(input, "cwd", "cwd").into(),
                permission_mode: field(input, "permissionMode", "permission_mode").into(),
                source: field(input, "source", "source").into(),
                worktree: None,
                agent_id: optional_field(input, "agentId", "agent_id"),
                session_id: optional_field(input, "sessionId", "session_id"),
            }),
            "session-end" => Some(AgentEvent::SessionEnd {
                end_reason: first_nonempty(
                    input,
                    &[("endReason", "end_reason"), ("reason", "reason")],
                )
                .into(),
            }),
            "user-prompt-submit" => Some(AgentEvent::UserPromptSubmit {
                agent: GROK_AGENT.into(),
                cwd: field(input, "cwd", "cwd").into(),
                permission_mode: field(input, "permissionMode", "permission_mode").into(),
                prompt: field(input, "prompt", "prompt").into(),
                worktree: None,
                agent_id: optional_field(input, "agentId", "agent_id"),
                session_id: optional_field(input, "sessionId", "session_id"),
            }),
            "notification" => {
                let wait_reason = first_nonempty(
                    input,
                    &[
                        ("notificationType", "notification_type"),
                        ("waitReason", "wait_reason"),
                    ],
                );
                Some(AgentEvent::Notification {
                    agent: GROK_AGENT.into(),
                    cwd: field(input, "cwd", "cwd").into(),
                    permission_mode: field(input, "permissionMode", "permission_mode").into(),
                    wait_reason: wait_reason.into(),
                    meta_only: false,
                    worktree: None,
                    agent_id: optional_field(input, "agentId", "agent_id"),
                    session_id: optional_field(input, "sessionId", "session_id"),
                })
            }
            "stop" => {
                let last_message = first_nonempty(
                    input,
                    &[
                        ("lastAssistantMessage", "last_assistant_message"),
                        ("lastMessage", "last_message"),
                    ],
                );
                Some(AgentEvent::Stop {
                    agent: GROK_AGENT.into(),
                    cwd: field(input, "cwd", "cwd").into(),
                    permission_mode: field(input, "permissionMode", "permission_mode").into(),
                    last_message: last_message.into(),
                    response: None,
                    worktree: None,
                    agent_id: optional_field(input, "agentId", "agent_id"),
                    session_id: optional_field(input, "sessionId", "session_id"),
                })
            }
            "stop-failure" => {
                let error = first_nonempty(
                    input,
                    &[
                        ("errorMessage", "error_message"),
                        ("error", "error"),
                        ("errorType", "error_type"),
                    ],
                );
                Some(AgentEvent::StopFailure {
                    agent: GROK_AGENT.into(),
                    cwd: field(input, "cwd", "cwd").into(),
                    permission_mode: field(input, "permissionMode", "permission_mode").into(),
                    error: error.into(),
                    worktree: None,
                    agent_id: optional_field(input, "agentId", "agent_id"),
                    session_id: optional_field(input, "sessionId", "session_id"),
                })
            }
            "permission-denied" => Some(AgentEvent::PermissionDenied {
                agent: GROK_AGENT.into(),
                cwd: field(input, "cwd", "cwd").into(),
                permission_mode: field(input, "permissionMode", "permission_mode").into(),
                worktree: None,
                agent_id: optional_field(input, "agentId", "agent_id"),
                session_id: optional_field(input, "sessionId", "session_id"),
            }),
            "cwd-changed" => Some(AgentEvent::CwdChanged {
                // New path is envelope top-level `cwd`; `previousCwd` is
                // informational only for now.
                cwd: field(input, "cwd", "cwd").into(),
                worktree: None,
                agent_id: optional_field(input, "agentId", "agent_id"),
                session_id: optional_field(input, "sessionId", "session_id"),
            }),
            "subagent-start" => {
                let agent_type = first_nonempty(
                    input,
                    &[
                        ("agentType", "agent_type"),
                        ("subagentType", "subagent_type"),
                    ],
                );
                if agent_type.is_empty() {
                    return None;
                }
                Some(AgentEvent::SubagentStart {
                    agent_type: agent_type.into(),
                    agent_id: optional_field(input, "subagentId", "subagent_id")
                        .or_else(|| optional_field(input, "agentId", "agent_id")),
                })
            }
            "subagent-stop" => {
                let agent_type = first_nonempty(
                    input,
                    &[
                        ("agentType", "agent_type"),
                        ("subagentType", "subagent_type"),
                    ],
                );
                if agent_type.is_empty() {
                    return None;
                }
                let last_message = first_nonempty(
                    input,
                    &[
                        ("lastAssistantMessage", "last_assistant_message"),
                        ("lastMessage", "last_message"),
                        ("description", "description"),
                    ],
                );
                Some(AgentEvent::SubagentStop {
                    agent_type: agent_type.into(),
                    agent_id: optional_field(input, "subagentId", "subagent_id")
                        .or_else(|| optional_field(input, "agentId", "agent_id")),
                    last_message: last_message.into(),
                    transcript_path: field(input, "agentTranscriptPath", "agent_transcript_path")
                        .into(),
                })
            }
            "activity-log" => {
                let raw = field(input, "toolName", "tool_name");
                if raw.is_empty() {
                    return None;
                }
                let tool_name = normalize_tool_name(raw);
                // Prefer toolResponse, then toolResult (Grok variants), then
                // Claude-style tool_response.
                let tool_response = if input.get("toolResponse").is_some() {
                    value_field(input, "toolResponse", "tool_response")
                } else if input.get("toolResult").is_some() {
                    value_field(input, "toolResult", "tool_response")
                } else {
                    value_field(input, "toolResponse", "tool_response")
                };
                let mut tool_input =
                    normalize_tool_input(&tool_name, value_field(input, "toolInput", "tool_input"));
                // Grok PostToolUse always includes `isBackgrounded`. Fold it
                // into tool input so the shared activity handler can set
                // `@pane_bg_cmd` without agent-specific branches.
                if payload_is_backgrounded(input) {
                    tool_input = inject_background_flag(tool_input);
                }
                Some(AgentEvent::ActivityLog {
                    tool_name,
                    tool_input,
                    tool_response,
                })
            }
            "task-created" => Some(AgentEvent::TaskCreated {
                task_id: field(input, "taskId", "task_id").into(),
                task_subject: field(input, "taskSubject", "task_subject").into(),
            }),
            "task-completed" => Some(AgentEvent::TaskCompleted {
                task_id: field(input, "taskId", "task_id").into(),
                task_subject: field(input, "taskSubject", "task_subject").into(),
            }),
            "worktree-create" => Some(AgentEvent::WorktreeCreate),
            "worktree-remove" => Some(AgentEvent::WorktreeRemove {
                worktree_path: first_nonempty(
                    input,
                    &[("path", "path"), ("worktreePath", "worktree_path")],
                )
                .into(),
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn hook_registrations_match_parse_arms() {
        super::super::assert_table_drift_free("grok", GrokAdapter::HOOK_REGISTRATIONS);
    }

    #[test]
    fn session_start_camel_case() {
        let adapter = GrokAdapter;
        let event = adapter
            .parse(
                "session-start",
                &json!({
                    "cwd": "/tmp/proj",
                    "sessionId": "sess-g1",
                    "permissionMode": "plan",
                    "source": "startup",
                }),
            )
            .unwrap();
        assert_eq!(
            event,
            AgentEvent::SessionStart {
                agent: GROK_AGENT.into(),
                cwd: "/tmp/proj".into(),
                permission_mode: "plan".into(),
                source: "startup".into(),
                worktree: None,
                agent_id: None,
                session_id: Some("sess-g1".into()),
            }
        );
    }

    #[test]
    fn session_start_snake_case_fallback() {
        let adapter = GrokAdapter;
        let event = adapter
            .parse(
                "session-start",
                &json!({
                    "cwd": "/tmp",
                    "session_id": "sess-snake",
                    "permission_mode": "auto",
                }),
            )
            .unwrap();
        match event {
            AgentEvent::SessionStart {
                session_id,
                permission_mode,
                ..
            } => {
                assert_eq!(session_id.as_deref(), Some("sess-snake"));
                assert_eq!(permission_mode, "auto");
            }
            other => panic!("expected SessionStart, got {:?}", other),
        }
    }

    #[test]
    fn user_prompt_submit() {
        let adapter = GrokAdapter;
        let event = adapter
            .parse(
                "user-prompt-submit",
                &json!({
                    "cwd": "/tmp",
                    "prompt": "fix the bug",
                    "sessionId": "s2",
                }),
            )
            .unwrap();
        assert_eq!(
            event,
            AgentEvent::UserPromptSubmit {
                agent: GROK_AGENT.into(),
                cwd: "/tmp".into(),
                permission_mode: "".into(),
                prompt: "fix the bug".into(),
                worktree: None,
                agent_id: None,
                session_id: Some("s2".into()),
            }
        );
    }

    #[test]
    fn stop_prefers_last_assistant_message() {
        let adapter = GrokAdapter;
        let event = adapter
            .parse(
                "stop",
                &json!({
                    "cwd": "/tmp",
                    "lastAssistantMessage": "done",
                    "lastMessage": "ignored",
                }),
            )
            .unwrap();
        match event {
            AgentEvent::Stop { last_message, .. } => assert_eq!(last_message, "done"),
            other => panic!("expected Stop, got {:?}", other),
        }
    }

    #[test]
    fn activity_log_normalizes_run_terminal_command() {
        let adapter = GrokAdapter;
        let event = adapter
            .parse(
                "activity-log",
                &json!({
                    "toolName": "run_terminal_command",
                    "toolInput": { "command": "cargo test" },
                    "toolResponse": { "stdout": "ok" },
                }),
            )
            .unwrap();
        match event {
            AgentEvent::ActivityLog {
                tool_name,
                tool_input,
                tool_response,
            } => {
                assert_eq!(tool_name, "Bash");
                assert_eq!(tool_input["command"], "cargo test");
                assert_eq!(tool_response["stdout"], "ok");
            }
            other => panic!("expected ActivityLog, got {:?}", other),
        }
    }

    #[test]
    fn activity_log_normalizes_read_file_path_keys() {
        let adapter = GrokAdapter;
        let event = adapter
            .parse(
                "activity-log",
                &json!({
                    "toolName": "read_file",
                    "toolInput": { "target_file": "/a/b.rs" },
                }),
            )
            .unwrap();
        match event {
            AgentEvent::ActivityLog {
                tool_name,
                tool_input,
                ..
            } => {
                assert_eq!(tool_name, "Read");
                assert_eq!(tool_input["file_path"], "/a/b.rs");
                assert_eq!(tool_input["target_file"], "/a/b.rs");
            }
            other => panic!("expected ActivityLog, got {:?}", other),
        }
    }

    #[test]
    fn activity_log_accepts_snake_case_tool_name() {
        let adapter = GrokAdapter;
        let event = adapter
            .parse(
                "activity-log",
                &json!({
                    "tool_name": "run_terminal_command",
                    "tool_input": { "command": "ls" },
                }),
            )
            .unwrap();
        match event {
            AgentEvent::ActivityLog { tool_name, .. } => assert_eq!(tool_name, "Bash"),
            other => panic!("expected ActivityLog, got {:?}", other),
        }
    }

    #[test]
    fn activity_log_empty_tool_name_returns_none() {
        let adapter = GrokAdapter;
        assert!(adapter.parse("activity-log", &json!({})).is_none());
    }

    #[test]
    fn activity_log_unknown_tool_passes_through() {
        let adapter = GrokAdapter;
        let event = adapter
            .parse(
                "activity-log",
                &json!({
                    "toolName": "linear__save_issue",
                    "toolInput": { "title": "bug" },
                }),
            )
            .unwrap();
        match event {
            AgentEvent::ActivityLog { tool_name, .. } => {
                assert_eq!(tool_name, "linear__save_issue");
            }
            other => panic!("expected ActivityLog, got {:?}", other),
        }
    }

    #[test]
    fn subagent_start_requires_type() {
        let adapter = GrokAdapter;
        assert!(adapter.parse("subagent-start", &json!({})).is_none());
        let event = adapter
            .parse(
                "subagent-start",
                &json!({ "agentType": "explore", "agentId": "a1" }),
            )
            .unwrap();
        assert_eq!(
            event,
            AgentEvent::SubagentStart {
                agent_type: "explore".into(),
                agent_id: Some("a1".into()),
            }
        );
    }

    #[test]
    fn subagent_start_accepts_subagent_type_alias() {
        let adapter = GrokAdapter;
        let event = adapter
            .parse("subagent-start", &json!({ "subagentType": "plan" }))
            .unwrap();
        match event {
            AgentEvent::SubagentStart { agent_type, .. } => assert_eq!(agent_type, "plan"),
            other => panic!("expected SubagentStart, got {:?}", other),
        }
    }

    #[test]
    fn notification_and_permission_denied() {
        let adapter = GrokAdapter;
        let n = adapter
            .parse(
                "notification",
                &json!({
                    "cwd": "/tmp",
                    "notificationType": "permission_prompt",
                }),
            )
            .unwrap();
        match n {
            AgentEvent::Notification { wait_reason, .. } => {
                assert_eq!(wait_reason, "permission_prompt");
            }
            other => panic!("expected Notification, got {:?}", other),
        }

        let p = adapter
            .parse("permission-denied", &json!({ "cwd": "/tmp" }))
            .unwrap();
        assert!(matches!(p, AgentEvent::PermissionDenied { .. }));
    }

    #[test]
    fn stop_failure_and_session_end() {
        let adapter = GrokAdapter;
        let f = adapter
            .parse(
                "stop-failure",
                &json!({ "cwd": "/tmp", "errorMessage": "rate limited" }),
            )
            .unwrap();
        match f {
            AgentEvent::StopFailure { error, .. } => assert_eq!(error, "rate limited"),
            other => panic!("expected StopFailure, got {:?}", other),
        }

        let e = adapter
            .parse("session-end", &json!({ "endReason": "user_quit" }))
            .unwrap();
        assert_eq!(
            e,
            AgentEvent::SessionEnd {
                end_reason: "user_quit".into(),
            }
        );
    }

    #[test]
    fn cwd_changed_uses_envelope_cwd() {
        let adapter = GrokAdapter;
        let event = adapter
            .parse(
                "cwd-changed",
                &json!({
                    "cwd": "/new/path",
                    "previousCwd": "/old/path",
                    "sessionId": "s-cwd",
                    "agent": "grok",
                }),
            )
            .unwrap();
        assert_eq!(
            event,
            AgentEvent::CwdChanged {
                cwd: "/new/path".into(),
                worktree: None,
                agent_id: None,
                session_id: Some("s-cwd".into()),
            }
        );
    }

    #[test]
    fn task_lifecycle_camel_case() {
        let adapter = GrokAdapter;
        let created = adapter
            .parse(
                "task-created",
                &json!({ "taskId": "t1", "taskSubject": "build" }),
            )
            .unwrap();
        assert_eq!(
            created,
            AgentEvent::TaskCreated {
                task_id: "t1".into(),
                task_subject: "build".into(),
            }
        );
        let completed = adapter
            .parse(
                "task-completed",
                &json!({ "taskId": "t1", "taskSubject": "build", "exitCode": 0 }),
            )
            .unwrap();
        assert_eq!(
            completed,
            AgentEvent::TaskCompleted {
                task_id: "t1".into(),
                task_subject: "build".into(),
            }
        );
    }

    #[test]
    fn worktree_lifecycle() {
        let adapter = GrokAdapter;
        assert_eq!(
            adapter.parse("worktree-create", &json!({ "path": "/wt" })),
            Some(AgentEvent::WorktreeCreate)
        );
        assert_eq!(
            adapter.parse(
                "worktree-remove",
                &json!({ "path": "/wt", "sessionId": "s" })
            ),
            Some(AgentEvent::WorktreeRemove {
                worktree_path: "/wt".into(),
            })
        );
    }

    #[test]
    fn activity_log_injects_run_in_background_from_is_backgrounded() {
        let adapter = GrokAdapter;
        let event = adapter
            .parse(
                "activity-log",
                &json!({
                    "toolName": "run_terminal_command",
                    "toolInput": { "command": "npm run dev" },
                    "toolResult": { "stdout": "started" },
                    "isBackgrounded": true,
                    "durationMs": 12,
                }),
            )
            .unwrap();
        match event {
            AgentEvent::ActivityLog {
                tool_name,
                tool_input,
                ..
            } => {
                assert_eq!(tool_name, "Bash");
                assert_eq!(tool_input["command"], "npm run dev");
                assert_eq!(tool_input["run_in_background"], true);
            }
            other => panic!("expected ActivityLog, got {:?}", other),
        }
    }

    #[test]
    fn activity_log_maps_background_tool_input_flag() {
        let adapter = GrokAdapter;
        let event = adapter
            .parse(
                "activity-log",
                &json!({
                    "toolName": "run_terminal_command",
                    "toolInput": { "command": "sleep 99", "background": true },
                    "isBackgrounded": false,
                }),
            )
            .unwrap();
        match event {
            AgentEvent::ActivityLog { tool_input, .. } => {
                assert_eq!(tool_input["run_in_background"], true);
                assert_eq!(tool_input["background"], true);
            }
            other => panic!("expected ActivityLog, got {:?}", other),
        }
    }

    #[test]
    fn subagent_prefers_subagent_id() {
        let adapter = GrokAdapter;
        let event = adapter
            .parse(
                "subagent-start",
                &json!({
                    "subagentType": "explore",
                    "subagentId": "sub-9",
                    "agentId": "ignored",
                }),
            )
            .unwrap();
        assert_eq!(
            event,
            AgentEvent::SubagentStart {
                agent_type: "explore".into(),
                agent_id: Some("sub-9".into()),
            }
        );
    }

    #[test]
    fn unknown_event_returns_none() {
        let adapter = GrokAdapter;
        assert!(adapter.parse("teammate-idle", &json!({})).is_none());
        assert!(adapter.parse("pre-tool-use", &json!({})).is_none());
    }
}
