# 実現可能性調査

調査日 2026年11月29日（日本時間）。公開資料と端末の開発環境を確認した。ログイン、実チャット、エクスポート、認証領域を用いた検証は行っていない。「確認」は資料に記載があることを指す。対応版、実際の入出力、Windows版の表示、通信や書き込みの有無は別途検証する。

## 作業フォルダと開発環境

- `prj-ai-chat-manager` は調査開始時に空。Git 2.55.0.windows.3でリポジトリ外と確認した。Git初期化とリモート設定は未実施。
- Windows x64環境。OSレジストリの表示は26H2、ビルド26300、エディション識別子はCore。PowerShell 5.1。CPUはAMD Ryzen 7 5700X、論理プロセッサ数は16。CIM照会はアクセス拒否のため物理メモリ容量は未取得。
- WebView2 Runtimeのディレクトリに `158.0.4370.45` を確認。Visual Studioの登録は `vswhere` で確認したが、VC x64/x86コンポーネントを条件にすると結果なし。Windows SDKとインストーラービルドの前提は未検証。
- 現シェルでGit、`rg`、`codex.exe`、`msiexec.exe`、`dotnet.exe` を検出。`dotnet --list-sdks` に出力なし。Node.js、npm、pnpm、Rust、Cargo、Ollama、Claude CLI、GitHub CLIはPATH上で未検出。Codexの実行と版の確認は行っていない。
- 出典はワークスペース列挙、OSレジストリ、`Get-Command`、`vswhere`、Git、.NET CLIのローカル出力。確認日 2026年11月29日。

## ChatGPT

### 履歴の取得

公式のデータエクスポートを設定またはPrivacy Portalでユーザー自身が要求し、ダウンロードしたZIPをアプリで選択する。現行案内は会話JSONと閲覧用 `index.html` を説明し、旧版の `chat.html` にも言及する。別の公式案内には `conversations.json` や分割ファイルの記載がある。ファイル名、JSONの内部スキーマ、分岐表現、所属プロジェクト、アーカイブ状態、プラン別の収録範囲は実データで未検証のため、入力形式を一つに固定しない。エクスポート到着は最大7日、設定経由のダウンロードリンクは受信後24時間。定期分類は再インポート済みの範囲に限る。Temporary Chatは保存しなければ通常の履歴に表示されない。 [データエクスポート](https://help.openai.com/en/articles/7260999-exporting-your-chatgpt-history-and-data) [会話データ移行](https://help.openai.com/en/articles/9106926-transfer-exported-conversations-between-chatgpt-accounts) [履歴とファイルの保持](https://help.openai.com/en/articles/8983778-chat-and-file-retention-in-chatgpt)

公式設定からのエクスポートはFree、Go、Plus、Proと対象のEduワークスペースで利用できる。Business、Enterprise、Healthcareにはセルフサービスの経路が提供されておらず、組織の管理者に確認する。MVPの検証対象は個人ワークスペースとする。 [エクスポートの対応範囲](https://help.openai.com/en/articles/7260999-exporting-your-chatgpt-history-and-data)

### 公式プロジェクトへの移動

Webのチャットメニューの「Move to project」かドラッグ操作で、既存チャットを個別移動できる。GPTで作成したチャットは移動不可。共有、メモリ、ワークスペース設定に応じて対象が制限される。移動したチャットには移動先の指示やファイルの文脈が適用される。個人利用のMVPでは非共有の移動先だけを案内し、共有状態が不明な場合は保留する。「Remove from project」が表示されれば履歴に戻せる。元の所属を再現できるかは対象ごとに確かめる。APIによる復元や、ZIPで元のサイドバーを再構築する経路は確認できなかった。 [公式プロジェクト](https://help.openai.com/en/articles/10169521-projects-in-chatgpt) [会話データ移行](https://help.openai.com/en/articles/9106926-transfer-exported-conversations-between-chatgpt-accounts)

2026年11月29日、Windows 11のChatGPTデスクトップ版で、ユーザーが検証用の会話1件を公式UIからプロジェクトに移動した。移動直後はプロジェクト内とサイドバーの「最近の項目」の両方に表示され、アプリを開き直した後も「最近の項目」に残った。ユーザーは、その後のプロジェクトからの取り外しと元の状態への復元ができたと報告した。デスクトップ版のビルド番号は未確認。出典はユーザー提供の画面と操作報告。

2026年11月30日、同じ検証用の会話をプロジェクトに入れた状態で個別にアーカイブした。ユーザーの報告では、「最近の項目」とプロジェクト内の一覧の両方から消えた。Windows版の設定にある「アーカイブ済みチャット」では「プロジェクトなし」に表示されたが、解除後は元のプロジェクト内と「最近の項目」の両方に再表示された。出典はユーザーの操作報告と解除前後の画面。 [公式のアーカイブ・解除手順](https://help.openai.com/ja-jp/articles/8809935-deleting-and-archiving-chats-in-chatgpt)

同日、Windows版のサイドバーを「優先度」と日付別の表示に切り替えると、検証用の会話は「今日」にプロジェクト名付きで表示された。「表示」メニューで確認できた切り替えは「優先セクション」「Work」「Chat」「ピン留め」「予定済み」。プロジェクト所属の会話だけを除外する項目は表示されなかった。出典はユーザー提供の操作画面。

### 方式の比較

- **公式ZIP＋公式画面で手動移動** — 採用。認証は公式クライアント内で完結。アプリは承認済み作業リストを表示し、移動はユーザーが行う。規模が大きいほど手作業が増え、完了はユーザー申告として記録する。
- **個人向け公式APIによる同期・一括移動** — 調査した公開資料では確認できなかった。Compliance Platformと共有プロジェクトの管理系機能はEnterprise/Eduの要件があり、個人向け経路の根拠にはできない。 [Compliance Platform](https://help.openai.com/en/articles/9261474-openai-compliance-platform-for-enterprise-and-edu-customers) [公式プロジェクト](https://help.openai.com/en/articles/10169521-projects-in-chatgpt)
- **Playwright等のブラウザー操作や非公開API** — 採用しない。OpenAIの個人向け利用規約は自動化・プログラムによるデータやアウトプットの抽出を制限している。抽出を伴わない画面自動操作も公式の許可・安定性が確認できていない。DOMやログイン状態への依存、誤適用や認証領域への接触がある。ビジネス・管理アカウントでは契約と組織ポリシーを別途確認する。 [OpenAI利用規約](https://openai.com/ja-JP/policies/terms-of-use/) [サービス利用規約](https://openai.com/ja-JP/policies/service-terms/) [サービス契約](https://openai.com/ja-JP/policies/services-agreement/)

## Codex

### ローカル保存の構造

公開コードでは通常 `CODEX_HOME`（既定はユーザーホームの `.codex`）の `sessions/YYYY/MM/DD/rollout-*.jsonl` にイベントが追記され、アーカイブは `archived_sessions/` に格納される。公開コードには `session_index.jsonl` とSQLiteの状態・メタデータ層も存在し、SQLiteの場所は設定で変更可能。ここで示す保存構造は公開実装の観察であり、互換性契約には使わない。デスクトップ・CLI・IDE・WSL・クラウドの保存先や見える履歴は版や環境で異なり得る。Windowsネイティブの選択済みローカル履歴を最初の対象とする。 [公式設定](https://learn.chatgpt.com/docs/config-file/config-basic) [環境変数](https://learn.chatgpt.com/docs/config-file/environment-variables) [rollout実装](https://github.com/openai/codex/blob/main/codex-rs/rollout/src/recorder.rs) [索引実装](https://github.com/openai/codex/blob/main/codex-rs/rollout/src/session_index.rs) [状態管理実装](https://github.com/openai/codex/blob/main/codex-rs/state/src/lib.rs)

### 読み取りと本体連携の比較

- **公式App Serverのstdio** — 優先検証。公開仕様の `thread/list`、`thread/read`、`thread/turns/list` は履歴を読む経路候補。既定の一覧取得はJSONLを走査してメタデータを修復する場合があるため、`useStateDbOnly: true` がある版で検証する。既定のソース／プロバイダー絞り込み、アーカイブ、ページング、状態DBに未登録の履歴も確認する。このフラグはプロセス全体の読み取り専用を保証しない。初期化を含めて認証領域へのアクセス、外向き通信、ソース変更が生じないことを確かめるまで実データには接続しない。 [App Server](https://learn.chatgpt.com/docs/app-server)
- **選択したrolloutの読み取り専用取り込み** — App Serverが安全要件を満たさない場合のMVP経路。ユーザー指定のJSONLコピーまたは `sessions` / `archived_sessions` に対象を限定する。内部形式変更の負担があり、対応版とフィクスチャを維持する。SQLite・索引・認証ディレクトリは読まず、未知のレコードは安全に保留・スキップする。 [rollout実装](https://github.com/openai/codex/blob/main/codex-rs/rollout/src/recorder.rs)
- **本体のセクションに移動** — App Serverの `threadSection/list`、`threadSection/create`、`thread/section/move` が公式資料に記載されている。既存スレッドのIDを保った分類先として有力。Windowsデスクトップ版と同じ保存領域を安全に利用できるか、稼働中に表示が更新されるか、再起動後に保持されるか、元の所属と順序を復元できるか、対象版で検証する。版ごとのスキーマを用い、失敗時はローカル分類と公式の再表示案内を提供する。 [App Serverのセクション操作](https://learn.chatgpt.com/docs/app-server#organize-threads-into-sections) [変更履歴](https://learn.chatgpt.com/docs/changelog) [公開リリース](https://github.com/openai/codex/releases)
- **ローカルプロジェクトの変更** — Codexのプロジェクトは作業フォルダに紐づく。スレッドのセクション移動は `cwd` の変更を意味しない。既存IDを維持して別の作業フォルダのプロジェクトへ安全に再割り当てできる管理経路は資料から確認できなかった。`codex resume` は再開時の作業先を選べる場合がある。`codex fork` は別スレッドを作る。いずれも一括移動の手段には使わない。再表示は公式の `codex://threads/<thread-id>` や、ユーザー操作によるID指定の再開を案内する。アーカイブは子スレッドにも波及し得るためジャンル分類には用いない。 [Projects and chats](https://learn.chatgpt.com/docs/projects) [CLIコマンド](https://learn.chatgpt.com/docs/developer-commands?surface=cli) [公式ディープリンク](https://learn.chatgpt.com/docs/reference/commands) [App Server](https://learn.chatgpt.com/docs/app-server)

## Claude Code

CLIの履歴は `cleanupPeriodDays`（公式の既定値は30日）の影響を受ける。Claude DesktopやCoworkで最後に開始・継続したセッションには版や設定による例外がある。後続フェーズでは取得時点で残っている履歴のみを扱い、保持設定は自動変更しない。 [保持設定リファレンス](https://code.claude.com/docs/en/settings-reference#cleanupperioddays)

- **取得** — 公式Cookbookは `~/.claude/projects/<encoded-cwd>/<session-id>.jsonl` とCLIとSDKの共有を説明する。Windowsでは `%USERPROFILE%\.claude` が既定で、`CLAUDE_CONFIG_DIR` で変更可能。公式SDKの `listSessions()` と `getSessionMessages()` はローカル読取の候補。依存の追加、ローカル読取時のネットワーク・認証非接触、ページング、worktree、保持設定をWindowsで検証する。代替はユーザーが選んだJSONLコピーを読み取る。設定・認証ファイルやクラウドセッションは対象外。 [公式Cookbook](https://platform.claude.com/cookbook/claude-agent-sdk-05-building-a-session-browser) [TypeScript SDK](https://code.claude.com/docs/en/agent-sdk/typescript) [設定](https://code.claude.com/docs/en/settings)
- **管理** — `claude --resume <IDまたは名前>`、`--continue`、`--fork-session` は公式。SDKに `renameSession()` がある。再開対象の探索範囲には版差があり、本体のジャンルセクションや既存セッションを別プロジェクトに移す公開経路は確認できなかった。追加フェーズではローカル分類とユーザーによる公式再開を先に実装する。 [CLIリファレンス](https://code.claude.com/docs/en/cli-reference) [TypeScript SDK](https://code.claude.com/docs/en/agent-sdk/typescript)
- **規約** — Anthropicの消費者向け規約はAPIキー利用や明示許可の例外を除き、サービスの自動アクセスを制限する。ローカルファイルのみの操作と、クラウドへの `query()` やサービス操作を区別する。後者は本計画の分類に使用しない。商用環境の条件も公開前に再確認する。 [Consumer Terms](https://www.anthropic.com/legal/consumer-terms) [Commercial Terms](https://www.anthropic.com/legal/commercial-terms)

## 関連OSS

- OmnilogueはCodex、Claude Codeなどの履歴を閲覧・検索するオフライン構成を掲げる。取り込みと表示の比較対象。 [Omnilogue](https://github.com/jhlee0409/omnilogue)
- Codex Session ExplorerはCodex履歴の読み取り専用CLIを掲げる。読み取りと復旧責務を分ける参考。 [Codex Session Explorer](https://github.com/AugurCognito/codex-session-explorer)
- Codex本体の公開ソースとClaudeの公式SDKサンプルを機能検証に優先する。第三者OSSの取得・実行・コード転用は行っていない。採用を検討する場合は版、ライセンス、更新状況、通信、認証領域への接触を確認する。 [Codex](https://github.com/openai/codex) [Claude Cookbook](https://platform.claude.com/cookbook/claude-agent-sdk-05-building-a-session-browser)

## Phase 1の実機記録

確認日 2026年11月29日（日本時間）。以下はPhase 0時点の環境記録に対する追記。

### Windows版CLIのスキーマ

- Windowsの現在のシェルでNode.js `v24.22.3` とnpm `11.19.1` を確認。RustとCargoはPATH上で未検出。出典は `node --version`、`npm.cmd --version`、`Get-Command` のローカル出力。
- インストール済みのCodex CLI `0.171.0-alpha.13.2` で、`CODEX_HOME` と `CODEX_SQLITE_HOME` を同じ空の一時ディレクトリへ向け、`codex app-server generate-json-schema --out <dir>` を通常版と `--experimental` 付きで実行した。どちらの生成も成功し、指定したプロファイル内のファイル件数は終了時に0件だった。本番プロファイルやチャットは使っていない。出典はローカルCLIの版情報、ヘルプ、生成スキーマ。 [公式のスキーマ生成手順](https://learn.chatgpt.com/docs/app-server)
- 通常版スキーマに `thread/list`、`thread/read`、`thread/turns/list`、`threadSection/list`、`threadSection/create`、`thread/section/move` が存在する。 `ThreadListParams` に `useStateDbOnly`、`ThreadSectionMoveParams` に `threadId`、`sectionId`、`beforeThreadId` がある。 `thread/metadata/update` の更新対象はGit情報（ブランチ、リモートURL、SHA）。一覧の `cwd` は取得時の絞り込み項目で、移動パラメーターには含まれない。出典はこの版が生成した `ClientRequest.json` と各パラメータースキーマ。
- Windows版はスキーマ生成まで。RPCの起動時副作用、認証領域への非接触、外向き通信、サイドバーへの反映と復元は未検証。

### ネットワークなしのLinux環境での操作と復元

- Linux x64のCodex CLI `0.172.0`（安定版）と `0.171.0-alpha.13` の両方で、公式App Serverを起動して検証した。公開パッケージと検証スクリプトだけを読み取り専用でコンテナに渡し、ネットワークは無効化した。セッション3件と空のプロファイルをコンテナ内で生成した。 [公式App Server](https://learn.chatgpt.com/docs/app-server) [Codex公式npmパッケージ](https://www.npmjs.com/package/@openai/codex) [Dockerのネットワークなし構成](https://docs.docker.com/engine/network/drivers/none/)
- 3件の一覧取得、登録後の `useStateDbOnly` での一覧取得、既存IDのままセクション移動、操作を行った接続での変更通知を確認。再起動後も移動結果が保持され、元のセクションと順序、セクション未割当の状態に復元できた。再度の再起動後も復元結果を確認し、対象ID・作業フォルダと3件のrolloutのSHA-256が一致した。手順は [テスト戦略](test-strategy.md) に記載。 [公式のセクション操作](https://learn.chatgpt.com/docs/app-server#organize-threads-into-sections) [合成rollout形式の参考にしたCodexテスト](https://github.com/openai/codex/blob/main/codex-rs/app-server/tests/common/rollout.rs)
- 初回の一覧取得は合成プロファイルへのメタデータ登録を許容した。結果が示すのは隔離したLinux環境で操作と復元が成立することまで。Windows側の実行での読取副作用、別プロセスで動くWindowsデスクトップ版での表示と通知、同時編集は引き続き確認する。

### Windows App Serverでのセクション移動

確認日 2026年11月29日（日本時間）。Windows Server 2022の使い捨てランナーで、配布版のCodex CLI `0.172.0` を合成プロファイルから実行した。公式パッケージを取得した後、Windows Firewallで検証用Codex実行ファイルの外向き通信を遮断した。検証には合成セッション3件を使用した。 [Windowsの実行ログ](https://github.com/Onichan0505/prj-ai-chat-manager/actions/runs/46270411381/job/141369850406)

- セクション移動、同じApp Server接続への変更通知、再起動後の保持、元の所属と並び順への復元、未割当への復元を確認した。スレッドID、作業フォルダの実パス、rolloutのSHA-256が一致した。
- 同じ合成プロファイルで別のApp Serverプロセスを起動し、改めて一覧を取得すると移動と復元が見えた。別プロセスには自動通知が届かなかった。公式仕様の通知対象は操作を処理したApp Serverに接続中のクライアント。 [App Serverの通知仕様](https://github.com/openai/codex/blob/main/codex-rs/app-server/README.md#thread-section-moves)
- 実機に入っているWindowsデスクトップ版のパッケージは `OpenAI.Codex 26.1120.6357.0`。パッケージ情報だけを確認した。Windowsデスクトップ版が分類先を表示する条件、表示中の再読み込みや再起動が必要か、同時編集時に状態を守れるかは、実履歴から隔離したデスクトップ環境で検証するまで未確定。

### Windowsデスクトップ版 Codex のサイドバー

2026年11月30日、Windows 11のChatGPTデスクトップアプリでCodexに切り替え、検証用の空フォルダーで会話1件を作成した。会話は作業フォルダー配下と「最近の項目」の両方に表示された。会話の右上メニューでピン留めとアーカイブを確認したが、セクションを指定して移動する項目は表示されなかった。出典はユーザー提供の操作画面。App Serverのカスタムセクションをデスクトップ版が表示するかは未確認。 [デスクトップ版の整理機能](https://learn.chatgpt.com/docs/projects?surface=app#organize-projects-and-chats) [App Serverのセクション操作](https://learn.chatgpt.com/docs/app-server#organize-threads-into-sections)

同日、公式UIで検証用の会話をピン留めすると、直後に「ピン留め」へ表示され、作業フォルダー配下と「最近の項目」からは表示が消えた。解除後は両方に再表示され、「最近の項目」では操作前の先頭から2番目に表示位置が変わった。Codexモードのコマンドメニューでも「アクション」を対象に検索したが、セクションを作成・移動する操作は表示されなかった。出典はユーザー提供の操作画面と操作報告。表示順が変わった原因と作業フォルダーの実パスは未確認。

同日、普段のWindowsアカウントで履歴を隔離してデスクトップ表示を検証できる経路を調査した。公開環境変数の適用先にはCLIとApp Serverが含まれるが、Windowsデスクトップ版を別プロファイルで並行起動する公開手順は確認できなかった。公式のSSH接続手順は接続先でのCodex認証が前提で、Windowsネイティブのローカル履歴の表示を検証する経路とは異なる。ネイティブ画面へのカスタムセクション反映は未確認のままとする。 [公開環境変数](https://learn.chatgpt.com/docs/config-file/environment-variables#core-locations) [Windowsアプリ](https://learn.chatgpt.com/docs/app/windows) [SSH接続](https://learn.chatgpt.com/docs/remote-connections#connect-to-an-ssh-host)

2026年11月30日、実機の `OpenAI.Codex 26.1120.6357.0` に同梱されている `codex.exe`（CLI `0.171.0-alpha.13.2`）で公開スキーマを生成した。`CODEX_HOME` と `CODEX_SQLITE_HOME` は空の一時フォルダーに設定し、終了時も0件だった。通常版スキーマに `threadSection/list`、`threadSection/create`、`thread/section/move` が含まれることを確認した。出典はインストール済みパッケージの版情報、同梱CLIの版情報と生成スキーマ。デスクトップ画面でのカスタムセクションの表示は未確認。 [公式のスキーマ生成手順](https://learn.chatgpt.com/docs/app-server)

### 合成エクスポートの取り込みとWindows配布

- 合成ファイルでChatGPTの分割会話JSON、選択された分岐、ID重複、対応外入力と不正なZIP名、Codex JSONLの未知イベントと末尾の書きかけを確認した。対応ファイル名とフィールドは試作で確認した形式に限られる。実エクスポートの網羅性は未検証。 [合成データのテスト](../crates/chat-import/tests/synthetic.rs) [公式エクスポート](https://help.openai.com/en/articles/7260999-exporting-your-chatgpt-history-and-data)
- 現端末はWindows Homeで、Windows Sandboxを使えない。Visual Studio Communityは登録されているが、必要なMSVC C++コンポーネントとWindows SDKは確認できなかった。TauriビルドはGitHub ActionsのWindowsランナーでも確認できる構成を追加した。Windows版Codexを別プロファイルで動かすGUI検証環境と、インストール・アンインストールの実機テストが残る。 [Windows Sandboxの対応範囲](https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/) [Tauriのビルド要件](https://v2.tauri.app/start/prerequisites/)
- GitHub ActionsのWindows x64ランナーで、WebView2を同梱したNSISのEXE（296.59 MiB）とWiXのMSI（294.35 MiB）を生成した。ランナー上で同じビルドのアプリを起動し、SQLiteカタログが作成されることを確認した。Windows 11端末でのインストール、アンインストール、WebView2の通信、サイドバー動作はこれとは別の検証。 [ビルドと起動検証](https://github.com/Onichan0505/prj-ai-chat-manager/actions/runs/46260477642)
- 同じ成果物をWindows Server 2022の新しいランナーにダウンロードし、セットアップEXEとMSIをそれぞれインストールした。インストール先からアプリを起動し、アンインストール後に実行ファイルが残らないことを両方で確認した。 [インストーラー動作検証](https://github.com/Onichan0505/prj-ai-chat-manager/actions/runs/46262155602)
