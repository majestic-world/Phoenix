//! The first line of a tool message: `título [tipo] · estado`.
use crate::theme::palette;
use gpui::SharedString;

pub(super) struct Status {
    pub label: &'static str,
    pub color: u32,
    /// Work the agent has not finished; stale once its turn ends.
    pub open: bool,
    pub done: bool,
}

fn status(raw: &str) -> Option<Status> {
    let p = palette();
    let (label, color, open) = match raw {
        "pending" => ("Pendente", p.muted, true),
        "in_progress" => ("Em andamento", p.accent, true),
        "completed" => ("Concluído", p.git_added, false),
        "failed" => ("Falhou", p.git_deleted, false),
        "cancelled" => ("Cancelado", p.muted, false),
        _ => return None,
    };
    Some(Status { label, color, open, done: raw == "completed" })
}

pub(super) struct Header {
    pub title: SharedString,
    pub status: Option<Status>,
    pub icon: &'static str,
}

const WRENCH: &str = "icons/wrench.svg";

fn icon(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "read" => "icons/file-text.svg",
        "edit" | "move" => "icons/pencil.svg",
        "delete" => "icons/trash.svg",
        "search" => "icons/search.svg",
        "execute" => "icons/square-terminal.svg",
        "think" => "icons/brain.svg",
        "fetch" => "icons/globe.svg",
        "switch_mode" | "other" => WRENCH,
        _ => return None,
    })
}

pub(super) fn header(line: &str) -> Header {
    let line = line.trim();
    let (title, status) = line
        .rsplit_once(" · ")
        .and_then(|(title, raw)| Some((title, Some(status(raw)?))))
        .unwrap_or((line, None));
    let (title, icon) = title
        .strip_suffix(']')
        .and_then(|s| s.rsplit_once(" ["))
        .and_then(|(title, kind)| Some((title, icon(kind)?)))
        .unwrap_or((title, WRENCH));
    let action = title.split_once(':').and_then(|(verb, target)| {
        let action = match verb.trim() {
            "read" => "Ler",
            "write" => "Escrever",
            "edit" => "Editar",
            "search" => "Buscar",
            "delete" => "Excluir",
            "move" => "Mover",
            _ => return None,
        };
        Some((action, target.trim())).filter(|(_, target)| !target.is_empty())
    });
    Header {
        title: match action {
            Some((action, target)) => format!("{action} {target}").into(),
            None => title.to_owned().into(),
        },
        status,
        icon,
    }
}

#[cfg(test)]
mod tests {
    use super::header;

    #[test]
    fn headers_separate_the_title_from_its_kind_and_state() {
        let h = header("read: sample.txt [read] · in_progress");
        assert_eq!((h.title.as_ref(), h.icon), ("Ler sample.txt", "icons/file-text.svg"));
        assert!(h.status.unwrap().open);

        let h = header("Executar echo a · b [x] [execute] · completed");
        assert_eq!((h.title.as_ref(), h.icon), ("Executar echo a · b [x]", "icons/square-terminal.svg"));
        assert!(h.status.unwrap().done);

        let h = header("lista[0] · outro");
        assert_eq!(h.title.as_ref(), "lista[0] · outro");
        assert!(h.status.is_none());
    }
}
