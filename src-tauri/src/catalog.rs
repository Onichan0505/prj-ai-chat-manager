use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use chat_import::{Conversation, ImportReport};
use rusqlite::{Connection, MAIN_DB, OpenFlags, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use unicode_normalization::UnicodeNormalization;
use uuid::Uuid;

const APP_ID: i64 = 0x41434d31;
const MANUAL_PROJECT_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS manual_projects (
        chat_id INTEGER PRIMARY KEY REFERENCES chats(id), previous TEXT NOT NULL,
        destination TEXT NOT NULL, status TEXT NOT NULL
    );
";
const SCHEMA: &str = "
    PRAGMA foreign_keys = ON;
    CREATE TABLE IF NOT EXISTS settings (revision INTEGER NOT NULL);
    INSERT INTO settings SELECT 0 WHERE NOT EXISTS (SELECT 1 FROM settings);
    CREATE TABLE IF NOT EXISTS genres (id INTEGER PRIMARY KEY, name TEXT UNIQUE NOT NULL);
    CREATE TABLE IF NOT EXISTS rules (
        id INTEGER PRIMARY KEY, phrase TEXT NOT NULL, priority INTEGER NOT NULL,
        genre_id INTEGER NOT NULL REFERENCES genres(id)
    );
    CREATE TABLE IF NOT EXISTS chats (
        id INTEGER PRIMARY KEY, service TEXT NOT NULL, scope TEXT NOT NULL,
        source_id TEXT NOT NULL, title TEXT, genre_id INTEGER REFERENCES genres(id),
        UNIQUE(service, scope, source_id)
    );
    CREATE TABLE IF NOT EXISTS events (
        id INTEGER PRIMARY KEY, action TEXT NOT NULL, count INTEGER NOT NULL,
        time TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
    );
    PRAGMA application_id = 1094929713;
    PRAGMA user_version = 1;
";

#[derive(Debug, Error)]
pub enum CatalogError {
    #[error("ローカルデータベースを処理できません")]
    Database(#[from] rusqlite::Error),
    #[error("ローカルフォルダを使用できません")]
    Folder(#[from] std::io::Error),
    #[error("入力を確認してください")]
    Invalid,
    #[error("プレビューが古くなっています。再度プレビューしてください")]
    Stale,
    #[error("バックアップを確認できません")]
    Backup,
}

#[derive(Clone, Serialize)]
pub struct Genre {
    id: i64,
    name: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    id: i64,
    phrase: String,
    priority: i64,
    genre_id: i64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chat {
    id: i64,
    service: String,
    scope: String,
    source_id: String,
    title: Option<String>,
    genre_id: Option<i64>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    chat_id: i64,
    from_genre_id: Option<i64>,
    to_genre_id: i64,
    method: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInput {
    chat_id: i64,
    text: String,
}

#[derive(Serialize)]
pub struct ModelInputs {
    revision: i64,
    items: Vec<ModelInput>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCandidate {
    chat_id: i64,
    genre_id: i64,
}

#[derive(Clone, Serialize)]
pub struct Preview {
    token: String,
    changes: Vec<Proposal>,
    conflicts: usize,
    unresolved: usize,
    #[serde(skip)]
    revision: i64,
}

#[derive(Serialize)]
pub struct Event {
    id: i64,
    action: String,
    count: i64,
    time: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BackupReason {
    Manual,
    BeforeApply,
    BeforeRestore,
    BeforeProjectPlan,
}

impl BackupReason {
    fn code(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::BeforeApply => "beforeApply",
            Self::BeforeRestore => "beforeRestore",
            Self::BeforeProjectPlan => "beforeProjectPlan",
        }
    }

    fn read(path: &Path) -> Option<(Self, u64)> {
        let metadata = fs::symlink_metadata(path).ok()?;
        if !metadata.is_file() || metadata.len() > 64 {
            return None;
        }
        let contents = fs::read_to_string(path).ok()?;
        let (code, date) = contents.split_once(' ')?;
        let reason = [
            Self::Manual,
            Self::BeforeApply,
            Self::BeforeRestore,
            Self::BeforeProjectPlan,
        ]
        .into_iter()
        .find(|reason| reason.code() == code)?;
        Some((reason, date.parse().ok()?))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Backup {
    id: String,
    created_at: Option<u64>,
    reason: Option<BackupReason>,
}

#[derive(Serialize)]
pub struct Snapshot {
    genres: Vec<Genre>,
    rules: Vec<Rule>,
    chats: Vec<Chat>,
    backups: Vec<Backup>,
    events: Vec<Event>,
    projects: Vec<ManualProject>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualProject {
    chat_id: i64,
    previous: String,
    destination: String,
    status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleInput {
    pub id: Option<i64>,
    pub phrase: String,
    pub priority: i64,
    pub genre_id: i64,
}

#[derive(Clone, Copy)]
pub enum Service {
    ChatGpt,
    Codex,
}

impl Service {
    fn code(self) -> &'static str {
        match self {
            Self::ChatGpt => "chatgpt",
            Self::Codex => "codex",
        }
    }
}

pub struct Catalog {
    db: Connection,
    backup_dir: PathBuf,
    excerpts: HashMap<i64, String>,
    preview: Option<Preview>,
}

impl Catalog {
    pub fn open(directory: &Path) -> Result<Self, CatalogError> {
        fs::create_dir_all(directory)?;
        let backup_dir = directory.join("backups");
        fs::create_dir_all(&backup_dir)?;
        let db = Connection::open(directory.join("catalog.sqlite3"))?;
        db.busy_timeout(Duration::from_secs(3))?;
        db.execute_batch("PRAGMA trusted_schema = OFF;")?;
        let app_id: i64 = db.pragma_query_value(None, "application_id", |row| row.get(0))?;
        let version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
        match (app_id, version) {
            (0, 0) => {
                db.execute_batch(SCHEMA)?;
                db.execute(
                    "INSERT OR IGNORE INTO genres (name) VALUES ('開発'),('学習'),('仕事'),('生活'),('旅行'),('創作')",
                    [],
                )?;
            }
            (APP_ID, 1) => db.execute_batch("PRAGMA foreign_keys = ON;")?,
            _ => return Err(CatalogError::Database(rusqlite::Error::InvalidQuery)),
        }
        db.execute_batch(MANUAL_PROJECT_SCHEMA)?;
        Ok(Self {
            db,
            backup_dir,
            excerpts: HashMap::new(),
            preview: None,
        })
    }

    pub fn snapshot(&self) -> Result<Snapshot, CatalogError> {
        let genres = self
            .db
            .prepare("SELECT id, name FROM genres ORDER BY id")?
            .query_map([], |row| {
                Ok(Genre {
                    id: row.get(0)?,
                    name: row.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        let events = self
            .db
            .prepare("SELECT id, action, count, time FROM events ORDER BY id DESC LIMIT 30")?
            .query_map([], |row| {
                Ok(Event {
                    id: row.get(0)?,
                    action: row.get(1)?,
                    count: row.get(2)?,
                    time: row.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        let mut backups = Vec::new();
        for entry in fs::read_dir(&self.backup_dir)? {
            let entry = entry?;
            if entry.file_type()?.is_file()
                && let Some(id) = backup_id(&entry.file_name().to_string_lossy())
            {
                let (reason, created_at) =
                    match BackupReason::read(&self.backup_dir.join(format!("{id}.reason"))) {
                        Some((reason, time)) => (Some(reason), Some(time)),
                        None => (
                            None,
                            entry
                                .metadata()
                                .ok()
                                .and_then(|metadata| metadata.modified().ok())
                                .and_then(timestamp),
                        ),
                    };
                backups.push(Backup {
                    id,
                    created_at,
                    reason,
                });
            }
        }
        backups.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        let projects = self
            .db
            .prepare(
                "SELECT chat_id,previous,destination,status FROM manual_projects ORDER BY chat_id",
            )?
            .query_map([], |row| {
                Ok(ManualProject {
                    chat_id: row.get(0)?,
                    previous: row.get(1)?,
                    destination: row.get(2)?,
                    status: row.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(Snapshot {
            genres,
            rules: self.rules()?,
            chats: self.chats()?,
            backups,
            events,
            projects,
        })
    }

    pub fn import(
        &mut self,
        service: Service,
        scope: &str,
        report: ImportReport,
    ) -> Result<usize, CatalogError> {
        let scope = checked_text(scope, 80)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut excerpts = Vec::new();
        for Conversation {
            id,
            title,
            user_messages,
        } in report.conversations
        {
            let row: i64 = tx.query_row(
                "INSERT INTO chats (service,scope,source_id,title) VALUES (?,?,?,?)
                 ON CONFLICT(service,scope,source_id) DO UPDATE SET title=excluded.title RETURNING id",
                params![service.code(), scope, id, title],
                |row| row.get(0),
            )?;
            let excerpt: String = user_messages.join("\n").chars().take(1_024).collect();
            excerpts.push((row, excerpt));
        }
        change(&tx, "import", excerpts.len())?;
        tx.commit()?;
        let count = excerpts.len();
        self.excerpts.extend(excerpts);
        self.preview = None;
        Ok(count)
    }

    pub fn save_genre(&mut self, id: Option<i64>, name: &str) -> Result<(), CatalogError> {
        let name = checked_text(name, 40)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(id) = id {
            if tx.execute("UPDATE genres SET name=? WHERE id=?", params![name, id])? != 1 {
                return Err(CatalogError::Invalid);
            }
        } else {
            tx.execute("INSERT INTO genres (name) VALUES (?)", [name])?;
        }
        change(&tx, "genre", 1)?;
        tx.commit()?;
        self.preview = None;
        Ok(())
    }

    pub fn save_rule(&mut self, input: RuleInput) -> Result<(), CatalogError> {
        let phrase = checked_text(&input.phrase, 120)?;
        if !(-1_000..=1_000).contains(&input.priority) {
            return Err(CatalogError::Invalid);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(id) = input.id {
            if tx.execute(
                "UPDATE rules SET phrase=?,priority=?,genre_id=? WHERE id=?",
                params![phrase, input.priority, input.genre_id, id],
            )? != 1
            {
                return Err(CatalogError::Invalid);
            }
        } else {
            tx.execute(
                "INSERT INTO rules (phrase,priority,genre_id) VALUES (?,?,?)",
                params![phrase, input.priority, input.genre_id],
            )?;
        }
        change(&tx, "rule", 1)?;
        tx.commit()?;
        self.preview = None;
        Ok(())
    }

    pub fn remove_rule(&mut self, id: i64) -> Result<(), CatalogError> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx.execute("DELETE FROM rules WHERE id=?", [id])? != 1 {
            return Err(CatalogError::Invalid);
        }
        change(&tx, "rule", 1)?;
        tx.commit()?;
        self.preview = None;
        Ok(())
    }

    pub fn model_inputs(&self) -> Result<ModelInputs, CatalogError> {
        let revision = revision(&self.db)?;
        let rules = self.rules()?;
        let rules: Vec<_> = rules
            .iter()
            .map(|rule| (rule, normalize(&rule.phrase)))
            .collect();
        let items = self
            .chats()?
            .into_iter()
            .filter_map(|chat| {
                let text = self.classification_text(&chat);
                if text.trim().is_empty() || !matches!(rule_match(&rules, &text), RuleMatch::None) {
                    return None;
                }
                Some(ModelInput {
                    chat_id: chat.id,
                    text,
                })
            })
            .take(1000)
            .collect();
        Ok(ModelInputs { revision, items })
    }

    pub fn preview(
        &mut self,
        input_revision: Option<i64>,
        candidates: Vec<ModelCandidate>,
    ) -> Result<Preview, CatalogError> {
        let revision = revision(&self.db)?;
        if input_revision.is_some_and(|input| revision != input)
            || (!candidates.is_empty() && input_revision.is_none())
        {
            return Err(CatalogError::Stale);
        }
        if candidates.len() > 1000 {
            return Err(CatalogError::Invalid);
        }
        let destinations: HashSet<i64> = self
            .db
            .prepare("SELECT id FROM genres")?
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        let mut model_matches = HashMap::new();
        for candidate in candidates {
            if !destinations.contains(&candidate.genre_id)
                || model_matches
                    .insert(candidate.chat_id, candidate.genre_id)
                    .is_some()
            {
                return Err(CatalogError::Invalid);
            }
        }
        let rules = self.rules()?;
        let rules: Vec<_> = rules
            .iter()
            .map(|rule| (rule, normalize(&rule.phrase)))
            .collect();
        let mut preview = Preview {
            token: Uuid::new_v4().to_string(),
            changes: Vec::new(),
            conflicts: 0,
            unresolved: 0,
            revision,
        };
        for chat in self.chats()? {
            let text = self.classification_text(&chat);
            let (to_genre_id, method) = match rule_match(&rules, &text) {
                RuleMatch::Genre(genre_id) => (genre_id, "rule"),
                RuleMatch::Conflict => {
                    preview.conflicts += 1;
                    continue;
                }
                RuleMatch::None => match model_matches.get(&chat.id) {
                    Some(genre_id) if !text.trim().is_empty() => (*genre_id, "model"),
                    _ => {
                        preview.unresolved += 1;
                        continue;
                    }
                },
            };
            if Some(to_genre_id) != chat.genre_id {
                preview.changes.push(Proposal {
                    chat_id: chat.id,
                    from_genre_id: chat.genre_id,
                    to_genre_id,
                    method,
                });
            }
        }
        if revision != self::revision(&self.db)? {
            return Err(CatalogError::Stale);
        }
        self.preview = Some(preview.clone());
        Ok(preview)
    }

    pub fn apply(&mut self, token: &str, ids: &[i64]) -> Result<usize, CatalogError> {
        let plan = self
            .preview
            .as_ref()
            .filter(|plan| plan.token == token)
            .ok_or(CatalogError::Stale)?;
        if plan.revision != revision(&self.db)? {
            return Err(CatalogError::Stale);
        }
        let selected: HashSet<i64> = ids.iter().copied().collect();
        let changes: Vec<_> = plan
            .changes
            .iter()
            .filter(|item| selected.contains(&item.chat_id))
            .collect();
        if changes.is_empty() || changes.len() != ids.len() {
            return Err(CatalogError::Invalid);
        }
        self.backup(BackupReason::BeforeApply)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if plan.revision != revision(&tx)? {
            return Err(CatalogError::Stale);
        }
        for item in &changes {
            if tx.execute(
                "UPDATE chats SET genre_id=? WHERE id=? AND genre_id IS ?",
                params![item.to_genre_id, item.chat_id, item.from_genre_id],
            )? != 1
            {
                return Err(CatalogError::Stale);
            }
        }
        let count = changes.len();
        change(&tx, "apply", count)?;
        tx.commit()?;
        self.preview = None;
        Ok(count)
    }

    pub fn backup(&self, reason: BackupReason) -> Result<String, CatalogError> {
        let id = Uuid::new_v4().to_string();
        let temp = self.backup_dir.join(format!("{id}.partial"));
        let destination = self.backup_dir.join(format!("{id}.sqlite3"));
        let reason_path = self.backup_dir.join(format!("{id}.reason"));
        let result = (|| {
            self.db
                .backup(MAIN_DB, &temp, None::<fn(rusqlite::backup::Progress)>)?;
            validate_backup(&temp)?;
            // Publish the backup only after its display metadata has been written.
            let created_at = timestamp(SystemTime::now()).ok_or(CatalogError::Backup)?;
            fs::write(&reason_path, format!("{} {created_at}", reason.code()))?;
            fs::rename(&temp, &destination)?;
            Ok(id)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
            let _ = fs::remove_file(reason_path);
        }
        result
    }

    pub fn restore(&mut self, id: &str) -> Result<(), CatalogError> {
        let id = Uuid::parse_str(id).map_err(|_| CatalogError::Invalid)?;
        let path = self.backup_dir.join(format!("{id}.sqlite3"));
        validate_backup(&path)?;
        let previous_revision = revision(&self.db)?;
        self.backup(BackupReason::BeforeRestore)?;
        self.db
            .restore(MAIN_DB, path, None::<fn(rusqlite::backup::Progress)>)?;
        self.preview = None;
        self.excerpts.clear();
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(MANUAL_PROJECT_SCHEMA)?;
        tx.execute(
            "UPDATE settings SET revision = max(revision, ?)",
            [previous_revision],
        )?;
        change(&tx, "restore", 1)?;
        tx.commit()?;
        Ok(())
    }

    pub fn record_project_plan(
        &mut self,
        id: i64,
        previous: &str,
        destination: &str,
    ) -> Result<(), CatalogError> {
        let previous = checked_text(previous, 140)?;
        let destination = checked_text(destination, 140)?;
        if previous == destination {
            return Err(CatalogError::Invalid);
        }
        let eligible: bool = self.db.query_row(
            "SELECT EXISTS (SELECT 1 FROM chats WHERE id=? AND service='chatgpt' AND genre_id IS NOT NULL)",
            [id], |row| row.get(0),
        )?;
        if !eligible {
            return Err(CatalogError::Invalid);
        }
        self.backup(BackupReason::BeforeProjectPlan)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT INTO manual_projects(chat_id,previous,destination,status) VALUES (?,?,?,'planned')
             ON CONFLICT(chat_id) DO UPDATE SET previous=excluded.previous,destination=excluded.destination,status='planned'",
            params![id, previous, destination],
        )?;
        change(&tx, "project_plan", 1)?;
        tx.commit()?;
        self.preview = None;
        Ok(())
    }

    pub fn report_project_move(&mut self, id: i64, status: &str) -> Result<(), CatalogError> {
        if !matches!(status, "confirmed" | "held") {
            return Err(CatalogError::Invalid);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx.execute(
            "UPDATE manual_projects SET status=? WHERE chat_id=? AND status IN ('planned','held')",
            params![status, id],
        )? != 1
        {
            return Err(CatalogError::Invalid);
        }
        change(&tx, "project_report", 1)?;
        tx.commit()?;
        self.preview = None;
        Ok(())
    }

    fn chats(&self) -> Result<Vec<Chat>, CatalogError> {
        Ok(self
            .db
            .prepare(
                "SELECT id,service,scope,source_id,title,genre_id FROM chats ORDER BY id DESC",
            )?
            .query_map([], |row| {
                Ok(Chat {
                    id: row.get(0)?,
                    service: row.get(1)?,
                    scope: row.get(2)?,
                    source_id: row.get(3)?,
                    title: row.get(4)?,
                    genre_id: row.get(5)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    fn classification_text(&self, chat: &Chat) -> String {
        let title = chat.title.as_deref().unwrap_or_default();
        let excerpt = self.excerpts.get(&chat.id).map_or("", String::as_str);
        normalize(&format!("{title}\n{excerpt}"))
    }

    fn rules(&self) -> Result<Vec<Rule>, CatalogError> {
        Ok(self
            .db
            .prepare("SELECT id,phrase,priority,genre_id FROM rules ORDER BY priority DESC,id")?
            .query_map([], |row| {
                Ok(Rule {
                    id: row.get(0)?,
                    phrase: row.get(1)?,
                    priority: row.get(2)?,
                    genre_id: row.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }
}

fn checked_text(value: &str, max: usize) -> Result<&str, CatalogError> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > max || value.chars().any(char::is_control) {
        return Err(CatalogError::Invalid);
    }
    Ok(value)
}

fn normalize(value: &str) -> String {
    value.nfkc().flat_map(char::to_lowercase).collect()
}

enum RuleMatch {
    None,
    Genre(i64),
    Conflict,
}

fn rule_match(rules: &[(&Rule, String)], text: &str) -> RuleMatch {
    let mut matching = rules.iter().filter(|(_, phrase)| text.contains(phrase));
    let Some((first, _)) = matching.next() else {
        return RuleMatch::None;
    };
    if matching
        .take_while(|(rule, _)| rule.priority == first.priority)
        .any(|(rule, _)| rule.genre_id != first.genre_id)
    {
        RuleMatch::Conflict
    } else {
        RuleMatch::Genre(first.genre_id)
    }
}

fn revision(db: &Connection) -> Result<i64, rusqlite::Error> {
    db.query_row("SELECT revision FROM settings", [], |row| row.get(0))
}

fn change(db: &Connection, operation: &str, count: usize) -> Result<(), rusqlite::Error> {
    db.execute("UPDATE settings SET revision = revision + 1", [])?;
    db.execute(
        "INSERT INTO events (action,count) VALUES (?,?)",
        params![
            operation,
            i64::try_from(count).map_err(|_| rusqlite::Error::InvalidQuery)?
        ],
    )?;
    Ok(())
}

fn backup_id(filename: &str) -> Option<String> {
    Uuid::parse_str(filename.strip_suffix(".sqlite3")?)
        .ok()
        .map(|id| id.to_string())
}

fn timestamp(time: SystemTime) -> Option<u64> {
    u64::try_from(time.duration_since(UNIX_EPOCH).ok()?.as_millis()).ok()
}

fn validate_backup(path: &Path) -> Result<(), CatalogError> {
    if !fs::symlink_metadata(path)
        .map_err(|_| CatalogError::Backup)?
        .file_type()
        .is_file()
    {
        return Err(CatalogError::Backup);
    }
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let id: i64 = db.pragma_query_value(None, "application_id", |row| row.get(0))?;
    let version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let check: String = db.pragma_query_value(None, "quick_check", |row| row.get(0))?;
    if id != APP_ID || version != 1 || check != "ok" {
        return Err(CatalogError::Backup);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn import_sample(catalog: &mut Catalog) -> i64 {
        catalog
            .import(
                Service::ChatGpt,
                "個人",
                ImportReport {
                    conversations: vec![Conversation {
                        id: "synthetic-conversation".to_owned(),
                        title: Some("合成会話".to_owned()),
                        user_messages: vec!["Ｇｉｔの操作を相談".to_owned()],
                    }],
                    skipped: 0,
                },
            )
            .unwrap();
        catalog.snapshot().unwrap().chats[0].id
    }

    fn rule(catalog: &mut Catalog, genre_id: i64, priority: i64) {
        catalog
            .save_rule(RuleInput {
                id: None,
                phrase: "Git".to_owned(),
                priority,
                genre_id,
            })
            .unwrap();
    }

    #[test]
    fn preview_approval_backup_and_restore_use_the_normal_catalog() {
        let directory = tempfile::tempdir().unwrap();
        let mut catalog = Catalog::open(directory.path()).unwrap();
        let id = import_sample(&mut catalog);
        assert_eq!(id, import_sample(&mut catalog));
        assert_eq!(catalog.snapshot().unwrap().chats.len(), 1);
        rule(&mut catalog, 1, 100);
        let preview = catalog.preview(None, vec![]).unwrap();
        assert_eq!(preview.changes.len(), 1);
        assert_eq!(catalog.snapshot().unwrap().chats[0].genre_id, None);
        assert!(catalog.apply("invalid", &[id]).is_err());
        assert!(catalog.apply(&preview.token, &[id, id]).is_err());
        assert!(catalog.snapshot().unwrap().backups.is_empty());
        assert_eq!(catalog.apply(&preview.token, &[id]).unwrap(), 1);
        assert_eq!(catalog.snapshot().unwrap().chats[0].genre_id, Some(1));
        assert!(catalog.apply(&preview.token, &[id]).is_err());
        let snapshot = catalog.snapshot().unwrap();
        let backup = &snapshot.backups[0];
        assert_eq!(backup.reason, Some(BackupReason::BeforeApply));
        assert!(backup.created_at.is_some());
        catalog.restore(&backup.id).unwrap();
        let restored = catalog.snapshot().unwrap();
        assert_eq!(restored.chats[0].genre_id, None);
        assert!(
            restored
                .backups
                .iter()
                .any(|backup| backup.reason == Some(BackupReason::BeforeRestore))
        );
        assert!(catalog.excerpts.is_empty());
    }

    #[test]
    fn backup_list_orders_recognized_and_legacy_files_by_date() {
        let directory = tempfile::tempdir().unwrap();
        let mut catalog = Catalog::open(directory.path()).unwrap();
        let legacy = catalog.backup(BackupReason::Manual).unwrap();
        fs::remove_file(catalog.backup_dir.join(format!("{legacy}.reason"))).unwrap();
        let old_date = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let legacy_file = fs::File::options()
            .write(true)
            .open(catalog.backup_dir.join(format!("{legacy}.sqlite3")))
            .unwrap();
        legacy_file
            .set_times(fs::FileTimes::new().set_modified(old_date))
            .unwrap();
        drop(legacy_file);
        let manual = catalog.backup(BackupReason::Manual).unwrap();

        let snapshot = catalog.snapshot().unwrap();
        assert_eq!(snapshot.backups.len(), 2);
        assert_eq!(snapshot.backups[0].id, manual);
        assert_eq!(snapshot.backups[0].reason, Some(BackupReason::Manual));
        assert_eq!(snapshot.backups[1].id, legacy);
        assert_eq!(snapshot.backups[1].reason, None);
        assert_eq!(snapshot.backups[1].created_at, Some(1_700_000_000_000));
        catalog.restore(&legacy).unwrap();
    }

    #[test]
    fn rule_conflicts_take_precedence_over_model_and_edits_invalidate_the_plan() {
        let directory = tempfile::tempdir().unwrap();
        let mut catalog = Catalog::open(directory.path()).unwrap();
        let id = import_sample(&mut catalog);
        let input = catalog.model_inputs().unwrap();
        assert_eq!(input.items[0].chat_id, id);
        let candidate = ModelCandidate {
            chat_id: id,
            genre_id: 3,
        };
        let proposal = catalog
            .preview(Some(input.revision), vec![candidate])
            .unwrap();
        assert_eq!(proposal.changes[0].method, "model");
        rule(&mut catalog, 1, 50);
        assert!(matches!(
            catalog.apply(&proposal.token, &[id]),
            Err(CatalogError::Stale)
        ));
        rule(&mut catalog, 2, 50);
        let preview = catalog.preview(None, vec![]).unwrap();
        assert_eq!(preview.conflicts, 1);
        assert!(preview.changes.is_empty());
        assert!(catalog.model_inputs().unwrap().items.is_empty());
    }

    #[test]
    fn model_candidates_require_a_current_revision_and_known_destinations() {
        let directory = tempfile::tempdir().unwrap();
        let mut catalog = Catalog::open(directory.path()).unwrap();
        let id = import_sample(&mut catalog);
        let revision = catalog.model_inputs().unwrap().revision;
        let candidate = ModelCandidate {
            chat_id: id,
            genre_id: 100,
        };
        assert!(matches!(
            catalog.preview(Some(revision), vec![candidate]),
            Err(CatalogError::Invalid)
        ));
        catalog.save_genre(None, "新規").unwrap();
        assert!(matches!(
            catalog.preview(Some(revision), vec![]),
            Err(CatalogError::Stale)
        ));
    }

    #[test]
    fn chatgpt_move_reports_require_a_project_plan() {
        let directory = tempfile::tempdir().unwrap();
        let mut catalog = Catalog::open(directory.path()).unwrap();
        let id = import_sample(&mut catalog);
        assert!(catalog.record_project_plan(id, "所属なし", "開発").is_err());
        assert!(catalog.report_project_move(id, "confirmed").is_err());
        rule(&mut catalog, 1, 50);
        let preview = catalog.preview(None, vec![]).unwrap();
        catalog.apply(&preview.token, &[id]).unwrap();
        catalog.record_project_plan(id, "所属なし", "開発").unwrap();
        catalog.report_project_move(id, "held").unwrap();
        catalog.report_project_move(id, "confirmed").unwrap();
        let snapshot = catalog.snapshot().unwrap();
        assert_eq!(snapshot.backups.len(), 2);
        assert!(
            snapshot
                .backups
                .iter()
                .any(|backup| backup.reason == Some(BackupReason::BeforeProjectPlan))
        );
        assert_eq!(snapshot.projects[0].status, "confirmed");
        assert_eq!(snapshot.projects[0].previous, "所属なし");
    }
}
