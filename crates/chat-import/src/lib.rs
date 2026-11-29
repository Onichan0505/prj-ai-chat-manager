use std::{
    collections::HashSet,
    io::{BufRead, Read, Seek, SeekFrom},
};

use serde::Serialize;
use serde_json::Value;
use thiserror::Error;
use zip::ZipArchive;

const MAX_ZIP_BYTES: u64 = 512 * 1024 * 1024;
const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
const MAX_SELECTED_BYTES: u64 = 128 * 1024 * 1024;
const MAX_ZIP_ENTRIES: usize = 10_000;
const MAX_CONVERSATIONS: usize = 10_000;
const MAX_ROLLOUT_BYTES: usize = 64 * 1024 * 1024;
const MAX_LINE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_BRANCH_NODES: usize = 10_000;
const MAX_MESSAGES: usize = 32;
const MAX_TEXT_CHARS: usize = 4_096;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Conversation {
    pub id: String,
    pub title: Option<String>,
    pub user_messages: Vec<String>,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct ImportReport {
    pub conversations: Vec<Conversation>,
    pub skipped: usize,
}

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("入力を読み取れません")]
    Io(#[from] std::io::Error),
    #[error("ZIPを読み取れません")]
    Zip(#[from] zip::result::ZipError),
    #[error("JSONを読み取れません")]
    Json(#[from] serde_json::Error),
    #[error("安全に読み取れないZIPエントリがあります")]
    UnsafeEntry,
    #[error("取り込み上限を超えています")]
    Limit,
    #[error("対応する会話データが見つかりません")]
    Unsupported,
}

pub fn chatgpt_zip(mut reader: impl Read + Seek) -> Result<ImportReport, ImportError> {
    if reader.seek(SeekFrom::End(0))? > MAX_ZIP_BYTES {
        return Err(ImportError::Limit);
    }
    reader.rewind()?;
    let mut archive = ZipArchive::new(reader)?;
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(ImportError::Limit);
    }

    let mut inputs = Vec::new();
    let mut names = HashSet::new();
    let mut selected_bytes = 0;
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index)?;
        let name = entry.name()?;
        if !safe_zip_name(&name) || entry.is_symlink() {
            return Err(ImportError::UnsafeEntry);
        }
        if !entry.is_file() || !conversation_filename(&name) {
            continue;
        }
        if !names.insert(name.into_owned()) {
            return Err(ImportError::UnsafeEntry);
        }
        selected_bytes += entry.size().min(MAX_ENTRY_BYTES + 1);
        if entry.size() > MAX_ENTRY_BYTES || selected_bytes > MAX_SELECTED_BYTES {
            return Err(ImportError::Limit);
        }
        inputs.push(index);
    }
    if inputs.is_empty() {
        return Err(ImportError::Unsupported);
    }

    let mut report = ImportReport::default();
    let mut seen = HashSet::new();
    let mut total_rows = 0;
    let mut actual_bytes = 0;
    for index in inputs {
        let mut bytes = Vec::new();
        archive
            .by_index(index)?
            .take(MAX_ENTRY_BYTES + 1)
            .read_to_end(&mut bytes)?;
        let length = bytes.len() as u64;
        actual_bytes += length;
        if length > MAX_ENTRY_BYTES || actual_bytes > MAX_SELECTED_BYTES {
            return Err(ImportError::Limit);
        }

        let rows: Vec<Value> = serde_json::from_slice(&bytes)?;
        total_rows += rows.len();
        if total_rows > MAX_CONVERSATIONS {
            return Err(ImportError::Limit);
        }
        for row in rows {
            match chatgpt_conversation(&row) {
                Some(chat) if seen.insert(chat.id.clone()) => report.conversations.push(chat),
                _ => report.skipped += 1,
            }
        }
    }
    Ok(report)
}

pub fn codex_rollout(mut reader: impl BufRead) -> Result<Conversation, ImportError> {
    let mut id = None;
    let mut messages = Vec::new();
    let mut line = Vec::new();
    let mut total = 0;
    loop {
        line.clear();
        let read = (&mut reader)
            .take(MAX_LINE_BYTES + 1)
            .read_until(b'\n', &mut line)?;
        if read == 0 {
            break;
        }
        total += read;
        if read as u64 > MAX_LINE_BYTES || total > MAX_ROLLOUT_BYTES {
            return Err(ImportError::Limit);
        }
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }

        let record: Value = match serde_json::from_slice(&line) {
            Ok(record) => record,
            Err(error) if error.is_eof() && !line.ends_with(b"\n") => break,
            Err(error) => return Err(error.into()),
        };
        let payload = &record["payload"];
        match record["type"].as_str() {
            Some("session_meta") if id.is_none() => {
                id = valid_id(&payload["id"]).map(str::to_owned)
            }
            Some("response_item") if payload["type"] == "message" && payload["role"] == "user" => {
                if let Some(parts) = payload["content"].as_array() {
                    for part in parts.iter().filter(|part| part["type"] == "input_text") {
                        add_text(&mut messages, &part["text"]);
                    }
                }
            }
            _ => {}
        }
    }
    let id = id.ok_or(ImportError::Unsupported)?;
    Ok(Conversation {
        id,
        title: None,
        user_messages: messages,
    })
}

fn safe_zip_name(name: &str) -> bool {
    let path = name.strip_suffix('/').unwrap_or(name);
    !path.contains(['\\', ':', '\0'])
        && path
            .split('/')
            .all(|component| !matches!(component, "" | "." | ".."))
}

fn conversation_filename(name: &str) -> bool {
    if name == "conversations.json" {
        return true;
    }
    name.strip_prefix("conversations-")
        .and_then(|name| name.strip_suffix(".json"))
        .is_some_and(|number| {
            !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
        })
}

fn valid_id(value: &Value) -> Option<&str> {
    value.as_str().filter(|id| {
        !id.is_empty()
            && id.len() <= 128
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    })
}

fn chatgpt_conversation(row: &Value) -> Option<Conversation> {
    let id = valid_id(&row["id"]).or_else(|| valid_id(&row["conversation_id"]))?;
    let mut node_id = row["current_node"].as_str()?;
    let mapping = row["mapping"].as_object()?;
    let mut visited = HashSet::new();
    let mut branch = Vec::new();
    loop {
        if visited.len() == MAX_BRANCH_NODES || !visited.insert(node_id) {
            return None;
        }
        let node = mapping.get(node_id)?;
        branch.push(&node["message"]);
        match &node["parent"] {
            Value::Null => break,
            Value::String(parent) => node_id = parent,
            _ => return None,
        }
    }

    let mut user_messages = Vec::new();
    for message in branch.into_iter().rev() {
        if message["author"]["role"] == "user"
            && let Some(parts) = message["content"]["parts"].as_array()
        {
            for part in parts {
                add_text(&mut user_messages, part);
            }
        }
    }

    Some(Conversation {
        id: id.to_owned(),
        title: row["title"]
            .as_str()
            .map(|title| title.chars().take(256).collect()),
        user_messages,
    })
}

fn add_text(messages: &mut Vec<String>, value: &Value) {
    if messages.len() < MAX_MESSAGES
        && let Some(text) = value
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
    {
        messages.push(text.chars().take(MAX_TEXT_CHARS).collect());
    }
}
