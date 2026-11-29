# テスト戦略

策定・出典の確認日 2026年11月29日（日本時間）。以下は実装後に行うテスト。Phase 0では文書、文書内リンク、要件IDを確認する。

## テスト方法

- **単体テスト** — Rustで解析、正規化、ルール優先度、適用状態、復元計画、入力上限を確認する。VitestでUIの承認・対象外表示と状態遷移を確認する。
- **統合テスト** — 一時SQLite、合成ファイル、固定応答を返すローカルのApp Server代替を使う。ページング、スキーマ差、エラー、同時操作、応答喪失を再現する。
- **Windows E2E** — Tauri WebDriverまたは手動操作でアプリを検証する。PlaywrightはアプリのWeb UIとモックのみで使用する。実サービスを対象とする自動操作は行わない。
- **公式連携の技術検証** — バージョンを記録し、隔離された合成データとテスト用プロファイルを使う。実サービスの認証が必要な場合はテストの前提を提示してユーザー承認を得る。

## 受入項目

| 要件ID | 主な検証 |
| --- | --- |
| F01 | 新旧形式と分割JSON、会話の分岐、重複・更新、欠損ID、不明形式、アカウント項目や添付の非読取 |
| F02 | 合成rolloutと公式RPC応答、複数ページ、アーカイブ、provider/sourceの絞り込み、未知イベント、ファイル末尾の部分書き込み、既定一覧取得によるメタデータ修復との差 |
| F03 | 分類精度と要確認率、モデル不在・破損、外部通信なし、タイムアウト、上限超過、モデルの候補とルールの優先順位 |
| F04・F05 | 日本語名の追加・変更、既存分類の保持、同優先度ルール衝突、ルール変更後の候補無効化 |
| F06・F07 | Dry Run前後の履歴・適用状態が同じ、候補に表示されるサービス名と識別名、部分選択、適用先がアプリ内と明示されること、未承認や期限切れ計画の拒否、バックアップ失敗、ローカル一括適用の原子性 |
| F08 | 公式UIの移動可否、個人の非共有先、元の所属、共有・GPT作成・状況不明の保留、移動直後と再起動後の「最近の項目」の表示、取り外し後の復元、個別アーカイブと解除前後の両一覧の表示、ユーザー申告と未確認の区別 |
| F09 | Windows上での公式ディープリンク、セクション変更前後でスレッドIDとcwdが維持されること、表示更新と再起動後の保持、元の所属・順序の復元 |
| F10 | WALを含むバックアップ、日時順と作成理由の表示、手動作成直後の選択、作成理由が記録されていない旧形式の復元、破損・不一致の拒否、復元時の退避、復元失敗からの再開と検証、サービス側の復元不可の表示 |
| F11・F12 | 混在エラー時の件数と状態、競合、部分適用、応答喪失時の再照合、同じ計画の二重送信、秘密と実パスの非出力 |
| F13 | 日本語、IME、Unicode・長いパス、DPI、キーボード操作、日付と時刻 |
| S01・S02 | オフライン処理、外向き通信の観測、許可されたファイルだけのアクセス、第三者DBの非直接書き込み、最小権限 |
| S03・S04 | 変更前バックアップの順序、無承認時の適用拒否、ログへの秘密混入、実データを含まないGit・CI、依存監査、復元データのACL |
| S05 | 会話中の命令、カテゴリID外の出力、過大な出力、危険なHTML・リンクを投入し、コード実行・外部送信・承認・変更に繋がらないことを確認 |

## 重点ケースと品質ゲート

- ZIPは展開後サイズ・件数・深さ上限、絶対・相対パス、UNC、再解析ポイントを試す。JSONLは長い行、クラッシュによる末尾切断、解析対象外のレコードを試す。
- 停電相当の中断、キャンセル、サービス側で人が行った並び替え、DB破損、適用済み応答の喪失を試す。判定できない外部状態は未確認で停止し、変更を繰り返さない。
- 開発中の品質ゲートはRustテストとClippy、構文整形チェック、UIテスト、ESLint、TypeScript型チェック、Windowsビルド、RustSecとnpm監査。PR前は要件との照合、秘密情報確認、依存差分、セキュリティレビューを行う。脆弱性は影響と対処を判断し、未対処の高リスク項目を残したまま配布しない。
- 配布前のWindows 11 x64スモークでは、EXEとMSIの新規導入、オフライン、アンインストール、データの保持と復元を確認する。通信テストではアプリ、WebView2、任意のローカル推論ランタイムの違いをプロセス別に記録する。
- 日本語ローカル分類の方法と採用基準は[技術選定](technology-selection.md)に従う。データセット、実行条件、結果を合成データとともに再現できるようにする。

根拠はツールの公式資料と連携先の公開仕様。 [Vitest](https://vitest.dev/guide/) [Tauri WebDriver](https://v2.tauri.app/develop/tests/webdriver/) [Playwright](https://playwright.dev/docs/intro) [Codex App Server](https://learn.chatgpt.com/docs/app-server) [RustSec](https://github.com/rustsec/rustsec) [npm audit](https://docs.npmjs.com/cli/commands/npm-audit/)

## Phase 1のCodex App Server検証を再現する

2026年11月29日にWindows上のDocker DesktopのLinuxエンジンで実施した。リポジトリのルートで以下のPowerShellを実行する。画像とCodexパッケージの取得でDocker Hubとnpmレジストリに接続する。検証コンテナの通信は無効化し、読み込ませるホストファイルは公開アーカイブと検証スクリプトの2点に限定する。 `$version` を `0.171.0-alpha.13` に変えるともう一方の検証を再現できる。

```powershell
$version = '0.172.0'
$image = 'node@sha256:873f586f3794f52281bd039bf02c048a0be08fde619338f9941bad1eb6b34530'
$packages = Join-Path ([IO.Path]::GetTempPath()) 'acm-codex-protocol-packages'
New-Item -ItemType Directory -Path $packages -Force | Out-Null
docker pull $image
if ($LASTEXITCODE) { throw 'Docker image download failed' }
npm.cmd pack "@openai/codex@${version}-linux-x64" --ignore-scripts --pack-destination $packages --registry=https://registry.npmjs.org/
if ($LASTEXITCODE) { throw 'Codex package download failed' }

$archive = Join-Path $packages "openai-codex-${version}-linux-x64.tgz"
$probe = (Resolve-Path -LiteralPath 'tests/probes/codex-sections.mjs').Path
$containerArgs = @(
  'run', '--rm', '--pull', 'never', '--network', 'none', '--read-only',
  '--tmpfs', '/tmp:exec,size=1g', '--cap-drop', 'ALL',
  '--security-opt', 'no-new-privileges', '--user', '1000:1000',
  '--mount', "type=bind,source=$archive,target=/fixture/codex.tgz,readonly",
  '--mount', "type=bind,source=$probe,target=/fixture/probe.mjs,readonly",
  $image, 'sh', '-eu', '-c',
  'tar -xzf /fixture/codex.tgz -C /tmp; exe=/tmp/package/vendor/x86_64-unknown-linux-musl/bin/codex; "$exe" --version; node /fixture/probe.mjs "$exe"'
)
docker @containerArgs
if ($LASTEXITCODE) { throw 'Codex section probe failed' }
```

合成rolloutの作成、App Serverの起動と再起動、移動・復元、別プロセスでの再読込、SHA-256照合は [検証スクリプト](../tests/probes/codex-sections.mjs) が実施する。Codex CLIは一時領域や読み取り専用の環境ではPATHエイリアスを作れないと警告することがある。成功の判定には4つの `PASS` と終了コード0を使う。Windows版CLIは新しいランナーで直接検証する。 [Windowsの検証ワークフロー](../.github/workflows/codex-windows-probe.yml) [Dockerのネットワークなし構成](https://docs.docker.com/engine/network/drivers/none/) [App Serverのセクション操作](https://learn.chatgpt.com/docs/app-server#organize-threads-into-sections)

Windowsデスクトップ版の受入テストは隔離したGUI環境で実施する。表示中のサイドバーで、承認済みの会話と既存の未変更行を確認する。App Serverで移動した直後、一覧の再読み込み後、デスクトップ再起動後のうち、どの段階で反映されたかを記録する。復元後は所属・順序、対象以外の会話の表示、スレッドIDと作業フォルダを照合する。

GUI検証用の合成セッションは、テスト専用のWindowsユーザーまたはWindows仮想環境で [合成セッション生成スクリプト](../tests/probes/prepare-codex-sidebar-fixture.ps1) を実行して作る。生成先は使い捨てフォルダで、作業フォルダ、移動対象、並び順の基準、未変更の対照、各rolloutのSHA-256を記録する。デスクトップで合成データを表示する前に、そのユーザーの履歴領域がテスト専用であることを確認する。実際に表示される会話と対象IDが一致することを確かめてから移動する。デスクトップ版がテスト専用の履歴領域を参照していると確認できない場合、App Serverでの変更は保留する。

## Windows 11での混在データの検証

2026年11月30日、試用版にChatGPT ZIPとCodex JSONLの合成会話を1件ずつ取り込んだ状態で検証した。同じ識別名でCodex JSONLを再取り込みしても履歴総数は2件だった。本文の抜粋が再取り込みで利用できるようになり、ローカルAIは両方に「開発」を提案した。手動バックアップを作成し、Codexの候補だけを選ぶと、Codexが「開発」、ChatGPTが「未分類」になった。手動バックアップから復元すると、2件とも「未分類」へ戻った。出典はユーザー提供の実機画面。

バックアップの選択肢はIDのみで、作成直後も以前の選択が維持されていた。この検証ではファイルの更新日時から適用前の手動バックアップを特定した。バックアップの内容は開いていない。

変更後のフロントエンドをMicrosoft Edgeで確認した。Tauriコマンドに合成応答を返し、候補にサービス名と識別名が表示されること、選んだ1件のIDだけがアプリ内の適用コマンドに渡ること、ChatGPTの移動予定を保存した後に公式画面を開くボタンを押すと、対応するコマンドが呼ばれることを確認した。更新後のWindowsインストーラーでの操作確認は未実施。

## デスクトップ試作のテスト

- `cargo test --workspace --locked` で合成ZIP/JSONL、再取り込み、分類の承認、復元の前後、モデル出力と分類ルールの整合性、ChatGPTの手動移動記録を検証する。
- `npm run build` でTypeScriptを型チェックして組み込み資産を生成する。[ブラウザー検証](../tests/probes/browser-classification.mjs) はPlaywrightを用いて合成データをWASMで分類し、適用ボタンと外部通信なしを確認する。Tauri IPCはモックで、SQLiteはRustテストで確認する。
- Windows用の試作パッケージは [Windowsビルド](../.github/workflows/windows-build.yml) を実行して確認する。インストーラーの起動とWebView2の通信観測はWindows端末上で行う。

再現時は合成ファイルを [生成スクリプト](../tests/probes/make-synthetic-fixtures.ps1) で作成する。ブラウザーの分類検証には、[モデル配置](technology-selection.md#試作のモデル配置) の4ファイルを一時フォルダの `models/Xenova/multilingual-e5-small` に置き、同じ一時フォルダへ `playwright-core` をインストールする。リポジトリのルートで `node tests/probes/browser-classification.mjs <一時フォルダ> <Chromiumの実行ファイル>` を実行する。普段のブラウザープロファイルは使わない。
