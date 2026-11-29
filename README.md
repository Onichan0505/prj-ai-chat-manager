# AI Chat Manager

ChatGPT、Codex、将来のClaude Code対応を対象に、チャットをWindows 11上で分類・整理するデスクトップアプリの計画です。履歴の分類は端末内で行い、確認できた公式手段を使ってサービス本体への反映を支援します。

## 現在地

2026年11月29日にPhase 0のレビューが完了し、Phase 1の技術検証を開始しました。Codex App Serverのセクション移動と復元を、ネットワークなしのLinuxコンテナで合成データを使って確認しました。Windows版のサイドバーへの反映、アプリ実装、インストーラー生成は未実施です。

- **ChatGPT** — ユーザーが取得した公式エクスポートを取り込みます。承認済み候補から公式画面での個別移動を支援します。公式の個人向け一括移動経路は確認できていません。
- **Codex** — ローカル履歴を読み取り、公式の再表示手段へ案内します。App Serverによるセクション移動のWindows版への反映を、独立した実機検証で確認します。
- **分類と適用** — 編集可能なジャンルとルール、ローカルAI候補、プレビューとDry Run、承認後のアプリ内一括適用、バックアップ・復元を計画しています。
- **配布** — Windows 11 x64を最初の対象とし、ユーザー単位のセットアップEXEとMSIのビルドを検証します。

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
