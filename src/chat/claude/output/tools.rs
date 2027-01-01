//! One readable transcript row per tool call, from its request to its result.
use super::{append_content, string};
use serde_json::Value;
use std::{collections::HashMap, fmt::Write};

const TITLE_CHARS: usize = 160;

/// `título [tipo]`, as the ACP adapter also writes it.
pub(super) fn title(name: &str, input: &Value) -> String {
    let (action, target, kind) = match name {
        "Bash" | "PowerShell" => ("Executar", "command", "execute"),
        "Read" => ("Ler", "file_path", "read"),
        "Glob" | "Grep" => ("Buscar", "pattern", "search"),
        "WebFetch" => ("Acessar", "url", "fetch"),
        "WebSearch" | "web_search" => ("Pesquisar", "query", "fetch"),
        "NotebookEdit" => ("Editar", "notebook_path", "edit"),
        "Task" | "Agent" => ("Delegar", "description", "other"),
        "Skill" => ("Usar skill", "skill", "other"),
        "TodoWrite" | "TaskCreate" | "TaskUpdate" => ("Atualizar tarefas", "subject", "think"),
        "TaskList" | "TaskGet" => ("Consultar tarefas", "", "think"),
        _ => {
            return match name.strip_prefix("mcp__").and_then(|s| s.split_once("__")) {
                Some((server, tool)) => format!("{server}: {tool} [other]"),
                None => format!("{name} [other]"),
            };
        }
    };
    let mut title = action.to_owned();
    if let Some(line) = input[target].as_str().and_then(|s| s.trim().lines().next()) {
        title.push(' ');
        title.extend(line.chars().take(TITLE_CHARS));
        if line.chars().nth(TITLE_CHARS).is_some() {
            title.push('…');
        }
    }
    let _ = write!(title, " [{kind}]");
    title
}

fn details(input: &Value) -> String {
    let mut text = String::new();
    for (key, value) in input.as_object().into_iter().flatten() {
        let _ = match value {
            Value::String(s) => write!(text, "\n{key}: {s}"),
            value => write!(text, "\n{key}: {value}"),
        };
    }
    text
}

enum Call {
    /// The diff already shows a successful edit.
    Edit,
    Shown { key: String, title: String, details: String },
}

/// Calls waiting for a result, by tool-use ID.
#[derive(Default)]
pub(super) struct Calls(HashMap<String, Call>);

pub(super) enum Outcome {
    /// Nothing to add to the transcript.
    Settled,
    /// Replaces the row of the call.
    Row { key: String, text: String },
    Unknown,
}

impl Calls {
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    pub(super) fn edit(&mut self, block: &Value) {
        self.0.insert(string(block, "id").into(), Call::Edit);
    }

    pub(super) fn start(&mut self, block: &Value, key: &str) -> String {
        let title = title(string(block, "name"), &block["input"]);
        let details = details(&block["input"]);
        let text = format!("{title} · in_progress{details}");
        self.0.insert(string(block, "id").into(), Call::Shown { key: key.into(), title, details });
        text
    }

    pub(super) fn finish(&mut self, block: &Value) -> Outcome {
        let failed = block["is_error"] == true;
        match self.0.remove(string(block, "tool_use_id")) {
            Some(Call::Edit) if !failed => Outcome::Settled,
            Some(Call::Shown { key, title, details }) => {
                let state = if failed { "failed" } else { "completed" };
                let mut text = format!("{title} · {state}{details}");
                if !block["content"].is_null() {
                    text.push_str("\n\n");
                    append_content(&mut text, &block["content"]);
                }
                Outcome::Row { key, text }
            }
            _ => Outcome::Unknown,
        }
    }
}
