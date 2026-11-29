# AI Chat Manager

ChatGPT、Codex、将来のClaude Code対応を対象に、チャットをWindows 11上で分類・整理するデスクトップアプリの計画です。履歴の分類は端末内で行い、確認できた公式手段を使ってサービス本体への反映を支援します。

## 現在地

2026年11月30日にWindows向けの試用版を更新しました。バックアップに作成日時と理由を表示し、分類プレビューでは適用先がアプリ内であることと、会話ごとのサービス名を確認できます。Windows Server 2022のランナーで、更新後のEXEとMSIのインストール、起動、アンインストールを確認しました。 [ビルドと検証結果](https://github.com/Onichan0505/prj-ai-chat-manager/actions/runs/46297182999)

- **ChatGPT** — 公式エクスポートを取り込み、承認済み候補から公式画面での個別移動を支援します。Windows版の検証では、プロジェクトに移動した会話は「最近の項目」にも残りました。個別アーカイブでは両方の一覧から消え、解除で両方に戻りました。 [検証記録](docs/feasibility-study.md#公式プロジェクトへの移動)
- **Codex** — 選択したローカル履歴を読み取り、公式の再表示手段へ案内します。Windows版でピン留めと解除を確認しました。App Serverで作ったカスタムセクションのデスクトップ表示は未検証です。 [検証記録](docs/feasibility-study.md#windowsデスクトップ版-codex-のサイドバー)
- **分類と適用** — 編集可能なジャンルとルール、ローカルAI候補、プレビューとDry Run、承認後のアプリ内一括適用、バックアップ・復元を計画しています。
- **配布** — Windows 11 x64を最初の対象とし、ユーザー単位のセットアップEXEとMSIのビルドを検証します。

## 試作を起動する

Windows x64向けの未署名セットアップEXEとMSIが同じZIPに入っています。どちらか一方を使います。GitHubへのサインインが必要です。成果物の保持期間は7日です。 [インストーラーのZIP](https://github.com/Onichan0505/prj-ai-chat-manager/actions/runs/46297182999/artifacts/15325230163)

### ソースから起動する

WindowsではNode.js 24、Rust 1.100.0 MSVC、Visual Studio C++ Build Tools、Windows SDK、WebView2を用意します。合成データで取り込みを確認してください。

```powershell
npm.cmd ci --ignore-scripts
npm.cmd run tauri -- dev
```

合成ファイルはPowerShellで `./tests/probes/make-synthetic-fixtures.ps1` を実行すると生成できます。

取り込み対象はChatGPTの会話JSONを含むZIP、またはユーザーが選択したCodexのrollout JSONLです。分類の適用先はアプリ内で、ChatGPTへの移動は承認した予定をもとに公式画面で手動操作します。

キーワードルールは追加モデルなしで使えます。ローカルAIのモデルを用意する場合は、[モデルの配置手順](docs/technology-selection.md#試作のモデル配置)を参照してください。

## 文書

- [要件定義と受入条件](docs/requirements.md)
- [実現可能性調査と開発環境](docs/feasibility-study.md)
- [アーキテクチャ](docs/architecture.md)
- [技術選定とローカル分類の評価計画](docs/technology-selection.md)
- [セキュリティ設計](docs/security-design.md)
- [開発ロードマップ](docs/development-roadmap.md)
- [テスト戦略](docs/test-strategy.md)
- [開発ルール](AGENTS.md)
- [脆弱性の取り扱い](SECURITY.md)
