//! The skills Phoenix publishes, compared with the ones installed for the user.
//!
//! Reading needs no Node: GitHub lists the published folders with their Git hashes, and the
//! `skills` CLI records the hash it installed. Changes go through that CLI, so what Phoenix
//! installs is what `npx skills` manages, and the other way around.
use crate::{chat::process::command_output, updater};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::{
    collections::HashMap,
    env, fs,
    io::ErrorKind,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const SOURCE: &str = "majestic-world/Phoenix";
const TREE: &str = "https://api.github.com/repos/majestic-world/Phoenix/git/trees/main:skills";
const RAW: &str = "https://raw.githubusercontent.com/majestic-world/Phoenix/main/skills";
/// The major version whose options and JSON results this module knows.
const CLI: &str = "skills@1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Missing,
    Current,
    Outdated,
    /// Installed, but GitHub did not say whether it is current.
    Unverified,
    /// Installed from Phoenix, which no longer publishes it.
    Withdrawn,
    /// The name is taken by a skill that did not come from Phoenix.
    Foreign,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Skill {
    pub name: String,
    pub description: String,
    /// Agents only run it when the user asks for it by name.
    pub manual: bool,
    pub status: Status,
    /// In `.agents/skills`, which most agents read.
    pub shared: bool,
    /// In Claude Code's own folder, the only one it reads.
    pub claude: bool,
}

impl Skill {
    pub fn installed(&self) -> bool {
        !matches!(self.status, Status::Missing | Status::Foreign)
    }

    /// Installed for some agents only; installing again completes it.
    pub fn partial(&self) -> bool {
        self.installed() && self.status != Status::Withdrawn && !(self.shared && self.claude)
    }
}

/// Published skills by name, with the Git hash of each folder.
pub(crate) type Catalog = Vec<(String, String)>;

#[derive(Default)]
pub(crate) struct Survey {
    pub skills: Vec<Skill>,
    /// Kept to compare again when GitHub is unavailable.
    pub catalog: Option<Catalog>,
    /// Why the published skills could not be read.
    pub problem: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    /// Also updates and completes an existing installation.
    Install,
    Remove,
}

struct Folders {
    lock: PathBuf,
    shared: PathBuf,
    claude: PathBuf,
}

impl Folders {
    /// The same places the CLI uses.
    fn find() -> Result<Self> {
        let var = |name: &str| env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
        let home = var("USERPROFILE").context("A pasta do usuário não foi encontrada.")?;
        let agents = home.join(".agents");
        Ok(Self {
            lock: var("XDG_STATE_HOME").map_or_else(|| agents.clone(), |state| state.join("skills")).join(".skill-lock.json"),
            shared: agents.join("skills"),
            claude: var("CLAUDE_CONFIG_DIR").unwrap_or_else(|| home.join(".claude")).join("skills"),
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Lock {
    skills: HashMap<String, Locked>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Locked {
    source: String,
    skill_folder_hash: String,
}

fn read_lock(path: &Path) -> Result<Lock> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).context("O registro de skills instaladas está ilegível."),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Lock::default()),
        Err(error) => Err(anyhow::Error::new(error).context("Não foi possível ler o registro de skills instaladas.")),
    }
}

/// Names become folders and command arguments, so accept only what a skill may be called.
fn valid_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('-') && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn get(url: &str, limit: u64) -> Result<Vec<u8>> {
    let response = updater::agent(Duration::from_secs(10)).get(url)
        .header("Accept", "application/vnd.github+json").call();
    let mut response = match response {
        Ok(response) => response,
        Err(ureq::Error::StatusCode(403 | 429)) => bail!("O GitHub limitou as verificações. Tente de novo mais tarde."),
        Err(ureq::Error::StatusCode(code)) => bail!("O GitHub respondeu {code}."),
        Err(error) => return Err(anyhow::Error::new(error).context("Não foi possível falar com o GitHub.")),
    };
    ensure!(response.status().is_success(), "O GitHub respondeu {}.", response.status());
    response.body_mut().with_config().limit(limit).read_to_vec().context("Não foi possível ler a resposta do GitHub.")
}

fn parse_catalog(bytes: &[u8]) -> Result<Catalog> {
    #[derive(Deserialize)]
    struct Tree {
        tree: Vec<Entry>,
    }
    #[derive(Deserialize)]
    struct Entry {
        path: String,
        #[serde(rename = "type")]
        kind: String,
        sha: String,
    }
    let tree: Tree = serde_json::from_slice(bytes).context("Resposta inesperada do GitHub.")?;
    Ok(tree.tree.into_iter().filter(|e| e.kind == "tree" && valid_name(&e.path)).map(|e| (e.path, e.sha)).collect())
}

/// The description and manual-only mark from a SKILL.md front matter.
fn front_matter(text: &str) -> (String, bool) {
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    let (mut description, mut manual) = (String::new(), false);
    if lines.next().map(str::trim_end) != Some("---") {
        return (description, manual);
    }
    for line in lines.take_while(|line| line.trim_end() != "---") {
        if let Some(value) = line.strip_prefix("description:") {
            let value = value.trim();
            description = match value.as_bytes() {
                [b'"', .., b'"'] => serde_json::from_str(value).unwrap_or_else(|_| value.trim_matches('"').to_owned()),
                [b'\'', .., b'\''] => value[1..value.len() - 1].replace("''", "'"),
                _ => value.to_owned(),
            };
        } else if let Some(value) = line.strip_prefix("disable-model-invocation:") {
            manual = value.trim() == "true";
        }
    }
    (description, manual)
}

/// Compare the published skills with what is on disk. Without a catalog, list only what
/// Phoenix installed.
fn compare(catalog: Option<&Catalog>, lock: &Lock, folders: &Folders) -> Vec<Skill> {
    let ours = |entry: &&Locked| entry.source.eq_ignore_ascii_case(SOURCE);
    let published = catalog.into_iter().flatten().map(|(name, _)| name);
    let locked = lock.skills.iter().filter(|(name, entry)| ours(entry) && valid_name(name)).map(|(name, _)| name);
    let mut names: Vec<&String> = published.chain(locked).collect();
    names.sort_unstable();
    names.dedup();
    names.into_iter().filter_map(|name| {
        let has = |root: &Path| root.join(name).join("SKILL.md").is_file();
        let (shared, claude) = (has(&folders.shared), has(&folders.claude));
        let hash = catalog.and_then(|catalog| catalog.iter().find(|(n, _)| n == name)).map(|(_, hash)| hash);
        let status = match lock.skills.get(name).filter(ours) {
            // Deleted by hand: the record alone installs nothing.
            _ if !shared && !claude => {
                hash?;
                Status::Missing
            }
            None => Status::Foreign,
            Some(entry) => match hash {
                Some(hash) if *hash == entry.skill_folder_hash => Status::Current,
                Some(_) => Status::Outdated,
                None if catalog.is_some() => Status::Withdrawn,
                None => Status::Unverified,
            },
        };
        Some(Skill { name: name.clone(), description: String::new(), manual: false, status, shared, claude })
    }).collect()
}

/// Blocking; call on a worker. `previous` stands in for GitHub when it does not answer.
pub(crate) fn survey(previous: Option<Catalog>) -> Result<Survey> {
    let folders = Folders::find()?;
    let (catalog, problem) = match get(TREE, 1024 * 1024).and_then(|bytes| parse_catalog(&bytes)) {
        Ok(catalog) => (Some(catalog), None),
        Err(error) => (previous, Some(format!("{error:#}"))),
    };
    let mut skills = compare(catalog.as_ref(), &read_lock(&folders.lock)?, &folders);
    std::thread::scope(|scope| {
        for skill in &mut skills {
            let folders = &folders;
            let online = problem.is_none();
            scope.spawn(move || {
                // A foreign skill's text would describe something else.
                let local = [&folders.shared, &folders.claude].into_iter().filter(|_| skill.installed())
                    .find_map(|root| fs::read_to_string(root.join(&skill.name).join("SKILL.md")).ok());
                let text = local.or_else(|| {
                    let bytes = online.then(|| get(&format!("{RAW}/{}/SKILL.md", skill.name), 256 * 1024))?.ok()?;
                    String::from_utf8(bytes).ok()
                });
                (skill.description, skill.manual) = front_matter(&text.unwrap_or_default());
            });
        }
    });
    Ok(Survey { skills, catalog, problem })
}

/// What went wrong, from the CLI's `--json` results.
fn failures(stdout: &str) -> Option<Vec<String>> {
    #[derive(Deserialize)]
    struct Outcome {
        #[serde(default)]
        name: String,
        status: String,
        reason: Option<String>,
        error: Option<String>,
    }
    // Progress may come before the results, which start on a line of their own.
    let start = if stdout.starts_with('[') { 0 } else { stdout.rfind("\n[")? + 1 };
    let outcomes: Vec<Outcome> = serde_json::from_str(stdout[start..].trim_end()).ok()?;
    Some(outcomes.into_iter().filter(|o| matches!(o.status.as_str(), "failed" | "skipped")).map(|o| {
        let why = o.error.or(o.reason).unwrap_or(o.status);
        if o.name.is_empty() { why } else { format!("{}: {why}", o.name) }
    }).collect())
}

/// Blocking; call on a worker. Installs for every agent that reads `.agents/skills` and for
/// Claude Code, which does not, or removes from all of them.
pub(crate) fn apply(change: Change, names: &[String]) -> Result<()> {
    ensure!(!names.is_empty() && names.iter().all(|name| valid_name(name)), "Nome de skill inválido.");
    let npx = which::which("npx").map_err(|_| anyhow::anyhow!("Instale o Node.js para gerenciar skills: o comando npx não foi encontrado."))?;
    let folders = Folders::find()?;
    let mut command = Command::new(npx);
    command.args(["--yes", CLI]);
    match change {
        Change::Install => command.args(["add", SOURCE, "--skill"]).args(names)
            .args(["--agent", "codex", "claude-code", "--global", "--yes", "--json"]),
        Change::Remove => command.arg("remove").args(names).args(["--global", "--yes", "--json"]),
    };
    let output = command_output(
        command.env("DISABLE_TELEMETRY", "1").env("NO_COLOR", "1")
            .current_dir(folders.shared.ancestors().nth(2).unwrap_or(&folders.shared))
            .creation_flags(0x08000000),
    ).context("Não foi possível iniciar o npx.")?;
    let results = failures(&String::from_utf8_lossy(&output.stdout));
    match results {
        Some(problems) if !problems.is_empty() => bail!("{}", problems.join("; ")),
        Some(_) if output.status.success() => {}
        _ => {
            let error = String::from_utf8_lossy(&output.stderr);
            let line = error.lines().map(str::trim).rfind(|line| !line.is_empty()).unwrap_or("sem detalhes");
            bail!("A CLI de skills falhou: {line}");
        }
    }
    // Trust the disk over the report: a link may be refused without failing the command.
    let has = |root: &Path, name: &String| root.join(name).join("SKILL.md").is_file();
    let wrong = |root: &Path| -> Vec<&str> {
        names.iter().filter(|name| has(root, name) != (change == Change::Install)).map(String::as_str).collect()
    };
    let verb = if change == Change::Install { "não ficou disponível" } else { "continua instalada" };
    for (root, place) in [(&folders.claude, "no Claude Code"), (&folders.shared, "em .agents/skills")] {
        let wrong = wrong(root);
        ensure!(wrong.is_empty(), "{} {verb} {place}.", wrong.join(", "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(installed: &[(&str, bool, bool)]) -> (tempfile::TempDir, Folders) {
        let home = tempfile::tempdir().unwrap();
        let folders = Folders {
            lock: home.path().join("lock.json"),
            shared: home.path().join("shared"),
            claude: home.path().join("claude"),
        };
        for &(name, shared, claude) in installed {
            for root in [(shared, &folders.shared), (claude, &folders.claude)].into_iter().filter(|(on, _)| *on).map(|(_, root)| root) {
                fs::create_dir_all(root.join(name)).unwrap();
                fs::write(root.join(name).join("SKILL.md"), "").unwrap();
            }
        }
        (home, folders)
    }

    fn lock(entries: &[(&str, &str, &str)]) -> Lock {
        let skills = entries.iter().map(|&(name, source, hash)| (name.to_owned(), Locked { source: source.into(), skill_folder_hash: hash.into() }));
        Lock { skills: skills.collect() }
    }

    #[test]
    fn each_skill_gets_the_state_its_folders_and_record_support() {
        let (_home, folders) = fixture(&[
            ("current", true, true), ("no-claude", true, false), ("old", true, true),
            ("other", true, true), ("gone", true, true), ("unrelated", true, true),
        ]);
        let lock = lock(&[
            ("current", SOURCE, "a"), ("no-claude", "Majestic-World/phoenix", "b"), ("old", SOURCE, "x"),
            ("other", "someone/skills", "d"), ("gone", SOURCE, "e"), ("unrelated", "someone/skills", "f"),
            ("deleted", SOURCE, "g"),
        ]);
        let catalog: Catalog = [("current", "a"), ("no-claude", "b"), ("old", "c"), ("other", "d"), ("deleted", "g"), ("new", "h")]
            .map(|(name, hash)| (name.to_owned(), hash.to_owned())).into();
        let found: Vec<_> = compare(Some(&catalog), &lock, &folders).into_iter()
            .map(|skill| (skill.partial(), skill.name, skill.status)).collect();
        let expected = [
            (false, "current", Status::Current), (false, "deleted", Status::Missing), (false, "gone", Status::Withdrawn),
            (false, "new", Status::Missing), (true, "no-claude", Status::Current), (false, "old", Status::Outdated),
            (false, "other", Status::Foreign),
        ].map(|(partial, name, status)| (partial, name.to_owned(), status));
        assert_eq!(found, expected);
        // Offline, only what Phoenix installed is known, and nothing is called outdated.
        let offline = compare(None, &lock, &folders);
        assert_eq!(offline.len(), 4);
        assert!(offline.iter().all(|skill| skill.status == Status::Unverified));
    }

    #[test]
    fn catalog_keeps_only_folders_with_safe_names() {
        let bytes = br#"{"tree":[{"path":"gio-design","type":"tree","sha":"a"},{"path":"README.md","type":"blob","sha":"b"},
            {"path":"--all","type":"tree","sha":"c"},{"path":"a & b","type":"tree","sha":"d"}]}"#;
        assert_eq!(parse_catalog(bytes).unwrap(), [("gio-design".to_owned(), "a".to_owned())]);
        assert!(parse_catalog(br#"{"message":"Not Found"}"#).is_err());
    }

    #[test]
    fn front_matter_reads_plain_and_quoted_descriptions() {
        let read = |value: &str| front_matter(&format!("---\r\nname: x\r\n{value}\r\n---\r\ndescription: corpo\r\n"));
        assert_eq!(read("description: Cria apps: rápido"), ("Cria apps: rápido".into(), false));
        assert_eq!(read(r#"description: "Diz \"oi\"""#).0, r#"Diz "oi""#);
        assert_eq!(read("description: 'd''água'").0, "d'água");
        assert_eq!(read("disable-model-invocation: true"), (String::new(), true));
        assert_eq!(front_matter("sem cabeçalho").0, "");
    }

    #[test]
    fn cli_results_report_what_failed() {
        let ok = "│ progresso\n[\n  {\n    \"name\": \"a\",\n    \"status\": \"installed\",\n    \"agents\": [\n      \"Codex\"\n    ]\n  }\n]\n";
        assert_eq!(failures(ok), Some(vec![]));
        assert_eq!(failures(r#"[{"name":"a","status":"skipped","reason":"No match"}]"#), Some(vec!["a: No match".into()]));
        assert_eq!(failures(r#"[{"status":"failed","error":"Boom"}]"#), Some(vec!["Boom".into()]));
        assert_eq!(failures("npm error network"), None);
    }
}
