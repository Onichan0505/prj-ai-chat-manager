#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod model;
mod selected_file;

use std::{io::BufReader, sync::Mutex};

use catalog::{
    BackupReason, Catalog, ModelCandidate, ModelInputs, Preview, RuleInput, Service, Snapshot,
};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

type Store = Mutex<Catalog>;
type CommandResult<T> = Result<T, String>;

fn message(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn store(state: &Store) -> CommandResult<std::sync::MutexGuard<'_, Catalog>> {
    state
        .lock()
        .map_err(|_| "ローカル状態を読み取れません".into())
}

#[tauri::command]
fn snapshot(state: State<'_, Store>) -> CommandResult<Snapshot> {
    store(&state)?.snapshot().map_err(message)
}

#[derive(Serialize)]
struct Imported {
    count: usize,
    skipped: usize,
}

#[tauri::command]
async fn import_history(
    app: AppHandle,
    source: String,
    scope: String,
) -> CommandResult<Option<Imported>> {
    let (service, extension) = match source.as_str() {
        "chatgpt" => (Service::ChatGpt, "zip"),
        "codex" => (Service::Codex, "jsonl"),
        _ => return Err("取り込み元を確認してください".into()),
    };
    tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = app
            .dialog()
            .file()
            .add_filter("履歴ファイル", &[extension])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = selected
            .into_path()
            .map_err(|_| "ローカルファイルを指定してください")?;
        let file = selected_file::open(&path, extension)
            .map_err(|_| "リンクやネットワーク経由ではないローカルファイルを指定してください")?;
        let report = match service {
            Service::ChatGpt => chat_import::chatgpt_zip(file).map_err(message)?,
            Service::Codex => chat_import::ImportReport {
                conversations: vec![
                    chat_import::codex_rollout(BufReader::new(file)).map_err(message)?,
                ],
                skipped: 0,
            },
        };
        let skipped = report.skipped;
        let count = store(&app.state::<Store>())?
            .import(service, &scope, report)
            .map_err(message)?;
        Ok(Some(Imported { count, skipped }))
    })
    .await
    .map_err(|_| "取り込みを完了できませんでした".to_string())?
}

#[tauri::command]
fn save_genre(state: State<'_, Store>, id: Option<i64>, name: String) -> CommandResult<()> {
    store(&state)?.save_genre(id, &name).map_err(message)
}

#[tauri::command]
fn save_rule(state: State<'_, Store>, rule: RuleInput) -> CommandResult<()> {
    store(&state)?.save_rule(rule).map_err(message)
}

#[tauri::command]
fn remove_rule(state: State<'_, Store>, id: i64) -> CommandResult<()> {
    store(&state)?.remove_rule(id).map_err(message)
}

#[tauri::command]
fn dry_run(
    state: State<'_, Store>,
    input_revision: Option<i64>,
    candidates: Vec<ModelCandidate>,
) -> CommandResult<Preview> {
    store(&state)?
        .preview(input_revision, candidates)
        .map_err(message)
}

#[tauri::command]
fn classification_inputs(state: State<'_, Store>) -> CommandResult<ModelInputs> {
    store(&state)?.model_inputs().map_err(message)
}

#[tauri::command]
async fn verified_model_path(app: AppHandle) -> CommandResult<Option<String>> {
    let directory = app
        .path()
        .app_local_data_dir()
        .map_err(|_| "モデルの保存先を確認できません")?;
    tauri::async_runtime::spawn_blocking(move || {
        model::validated_path(&directory)
            .map_err(|_| "ローカルモデルのファイルを確認できません".into())
    })
    .await
    .map_err(|_| "ローカルモデルを確認できません".to_string())?
}

#[tauri::command]
fn apply_preview(state: State<'_, Store>, token: String, ids: Vec<i64>) -> CommandResult<usize> {
    store(&state)?.apply(&token, &ids).map_err(message)
}

#[tauri::command]
fn create_backup(state: State<'_, Store>) -> CommandResult<String> {
    store(&state)?.backup(BackupReason::Manual).map_err(message)
}

#[tauri::command]
fn restore_backup(state: State<'_, Store>, id: String) -> CommandResult<()> {
    store(&state)?.restore(&id).map_err(message)
}

#[tauri::command]
fn open_chatgpt(app: AppHandle) -> CommandResult<()> {
    app.opener()
        .open_url("https://chatgpt.com/", None::<&str>)
        .map_err(|_| "ChatGPTを開けませんでした".into())
}

#[tauri::command]
fn record_project_plan(
    state: State<'_, Store>,
    id: i64,
    previous: String,
    destination: String,
    private_confirmed: bool,
) -> CommandResult<()> {
    if !private_confirmed {
        return Err("非共有の移動先を確認してください".into());
    }
    store(&state)?
        .record_project_plan(id, &previous, &destination)
        .map_err(message)
}

#[tauri::command]
fn report_project_move(state: State<'_, Store>, id: i64, status: String) -> CommandResult<()> {
    store(&state)?
        .report_project_move(id, &status)
        .map_err(message)
}

#[tauri::command]
fn open_codex(app: AppHandle, id: String) -> CommandResult<()> {
    let id = Uuid::parse_str(&id).map_err(|_| "Codexの会話IDを確認できません".to_string())?;
    app.opener()
        .open_url(format!("codex://threads/{id}"), None::<&str>)
        .map_err(|_| "Codexを開けませんでした".into())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let directory = app.path().app_local_data_dir()?;
            app.manage(Mutex::new(Catalog::open(&directory)?));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            import_history,
            save_genre,
            save_rule,
            remove_rule,
            dry_run,
            classification_inputs,
            verified_model_path,
            apply_preview,
            create_backup,
            restore_backup,
            open_chatgpt,
            record_project_plan,
            report_project_move,
            open_codex
        ])
        .run(tauri::generate_context!())
        .expect("AI Chat Manager could not start");
}
