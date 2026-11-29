use std::io::{Cursor, Write};

use chat_import::{ImportError, chatgpt_zip, codex_rollout};
use serde_json::json;
use zip::write::SimpleFileOptions;

fn archive(entries: &[(&str, &str)]) -> Cursor<Vec<u8>> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, contents) in entries {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(contents.as_bytes()).unwrap();
    }
    let mut reader = zip.finish().unwrap();
    reader.set_position(0);
    reader
}

fn chat(id: &str) -> String {
    json!({
        "id": id,
        "title": "合成会話",
        "current_node": "assistant",
        "mapping": {
            "root": {"message": null, "parent": null},
            "user": {"parent": "root", "message": {
                "author": {"role": "user"}, "content": {"parts": ["日本語の質問"]}
            }},
            "assistant": {"parent": "user", "message": {
                "author": {"role": "assistant"}, "content": {"parts": ["回答"]}
            }},
            "alternate": {"parent": "root", "message": {
                "author": {"role": "user"}, "content": {"parts": ["未選択の分岐"]}
            }}
        }
    })
    .to_string()
}

#[test]
fn imports_split_exports_without_reading_non_conversation_payloads() {
    let first = format!("[{},{{}}]", chat("a"));
    let second = format!("[{},{}]", chat("a"), chat("b"));
    let report = chatgpt_zip(archive(&[
        ("conversations.json", &first),
        ("conversations-001.json", &second),
        ("account.json", "{broken JSON"),
        ("chat.html", "<script>var unused = 1</script>"),
    ]))
    .unwrap();

    assert_eq!(report.skipped, 2);
    assert_eq!(report.conversations.len(), 2);
    assert_eq!(report.conversations[0].id, "a");
    assert_eq!(report.conversations[0].user_messages, ["日本語の質問"]);
    assert_eq!(report.conversations[1].id, "b");
}

#[test]
fn detects_unsupported_and_unsafe_archives() {
    assert!(matches!(
        chatgpt_zip(archive(&[("chat.html", "<html></html>")])),
        Err(ImportError::Unsupported)
    ));
    assert!(matches!(
        chatgpt_zip(archive(&[("../conversations.json", "[]")])),
        Err(ImportError::UnsafeEntry)
    ));
}

#[test]
fn rejects_malformed_conversation_payloads_and_skips_cyclic_branches() {
    assert!(matches!(
        chatgpt_zip(archive(&[("conversations.json", "[")])),
        Err(ImportError::Json(_))
    ));
    let cycle = r#"[{"id":"cycle","current_node":"node","mapping":{"node":{"parent":"node"}}}]"#;
    let report = chatgpt_zip(archive(&[("conversations.json", cycle)])).unwrap();
    assert!(report.conversations.is_empty());
    assert_eq!(report.skipped, 1);
}

#[test]
fn imports_codex_messages_and_ignores_unknown_records_and_partial_tail() {
    let rollout = concat!(
        "{\"type\":\"session_meta\",\"payload\":{\"id\":\"synthetic-id\"}}\n",
        "{\"type\":\"unknown\",\"payload\":{}}\n",
        "{\"type\":\"response_item\",\"payload\":{\"type\":\"message\",\"role\":\"user\",\"content\":[{\"type\":\"input_text\",\"text\":\"合成メッセージ\"}]}}\n",
        "{\"type\":\"response_item\",\"payload\":{\"type\":\"message\",\"role\":\"assistant\",\"content\":[{\"type\":\"output_text\",\"text\":\"回答\"}]}}\n",
        "{\"type\":"
    );
    let chat = codex_rollout(Cursor::new(rollout)).unwrap();
    assert_eq!(chat.id, "synthetic-id");
    assert_eq!(chat.user_messages, ["合成メッセージ"]);
}
