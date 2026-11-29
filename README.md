# AI Chat Manager

ChatGPT、Codex、将来のClaude Code対応を対象に、チャットをWindows 11上で分類・整理するデスクトップアプリの計画です。履歴の分類は端末内で行い、確認できた公式手段を使ってサービス本体への反映を支援します。

## 現在地

2026年11月29日に、取り込み、分類プレビューと承認、バックアップ・復元を行うデスクトップ試用版をビルドしました。Windows Server 2022の使い捨てランナーで、EXEとMSIのインストール、起動、アンインストールを確認しました。Windows 11では合成データで、取り込み、分類の適用、復元を確認しました。

- **ChatGPT** — 公式エクスポートを取り込み、承認済み候補から公式画面での個別移動を支援します。Windows版の検証では、プロジェクトに移動した会話は「最近の項目」にも残りました。個別アーカイブでは両方の一覧から消え、解除で両方に戻りました。 [検証記録](docs/feasibility-study.md#公式プロジェクトへの移動)
- **Codex** — 選択したローカル履歴を読み取り、公式の再表示手段へ案内します。Windows版でピン留めと解除を確認しました。App Serverで作ったカスタムセクションのデスクトップ表示は未検証です。 [検証記録](docs/feasibility-study.md#windowsデスクトップ版-codex-のサイドバー)
- **分類と適用** — 編集可能なジャンルとルール、ローカルAI候補、プレビューとDry Run、承認後のアプリ内一括適用、バックアップ・復元を計画しています。
- **配布** — Windows 11 x64を最初の対象とし、ユーザー単位のセットアップEXEとMSIのビルドを検証します。

## 試作を起動する

Windows x64の未署名セットアップEXEとMSIは、非公開リポジトリのGitHub Actionsにあります。どちらか一方を使います。成果物の保持期間は7日です。 [インストーラーのZIP](https://github.com/Onichan0505/prj-ai-chat-manager/actions/runs/46260477642/artifacts/15310636580)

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
