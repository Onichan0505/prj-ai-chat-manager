# 技術選定

調査日 2026年11月29日（日本時間）。以下はPhase 0の選定案。実測値、固定する依存バージョン、モデル再配布の可否はPhase 1で確認する。

## Windowsデスクトップ

- **Tauri 2、Rust、React、TypeScript、Viteを選定**。Reactで日本語UIを組み、ファイル読取、入力検証、DB、分類、サービス連携をRust側にまとめる。TauriのWebView2とCapability/CSPで権限を絞り、NSISのEXEとWiXのMSIを同じ構成から検証できる。開発にはMSVC C++ツール、Windows SDK、Rust MSVCターゲット、対応するNode.js、WebView2が必要。対象版の互換表を見てNode.js LTSとnpm、Rustの版を固定する。現環境で導入とビルドは未実施。 [Tauriの前提条件](https://v2.tauri.app/start/prerequisites/) [Windowsインストーラー](https://v2.tauri.app/distribute/windows-installer/) [ReactとTypeScript](https://react.dev/learn/typescript) [Vite](https://vite.dev/guide/)
- **代替のWPF/.NET**はWindowsネイティブの操作性と単一言語で有力。選定案ではEXEとMSIの同時構成とRust側の解析・分類を優先する。Tauriの配布・IME・起動性能に要求を満たせない問題があれば、WPFの配布案も再評価する。 [WPFの概要](https://learn.microsoft.com/en-us/dotnet/desktop/wpf/overview/)
- **CSSを基本にし、Tailwind CSSとshadcn/uiは保留**。最初はインポート、分類ルール、プレビューと承認の画面を小さく作る。画面追加で共通化の効果が見込める時点で再評価する。
- **SQLiteとrusqliteを選定**。アプリ自身のDBに対するトランザクションとバックアップを使う。SQLiteのバンドル版は再現性とWindows配布で有力だが、更新、配布サイズ、ライセンス通知を検証する。全文検索は後続でFTS5と日本語トークナイズを検証する。 [rusqlite](https://github.com/rusqlite/rusqlite) [SQLite Backup API](https://www.sqlite.org/backup.html) [SQLite FTS5](https://sqlite.org/fts5.html)
- **Rust単体・統合テストとVitestを選定**。Playwrightはモック付きの自アプリUIに限定し、WindowsのTauri統合はWebDriverまたは手動スモークを使う。GitHub Actionsはリポジトリ利用承認後にWindows品質ゲートへ採用する。 [Vitest](https://vitest.dev/guide/) [Playwright](https://playwright.dev/docs/intro) [Tauri WebDriver](https://v2.tauri.app/develop/tests/webdriver/) [GitHub Actionsのセキュリティ](https://docs.github.com/en/actions/reference/security/secure-use)

### 配布条件

Windows 11 x64でNSISのユーザー単位EXEを先に検証する。WiXのMSIはWindows上のビルド前提を確認し、両形式で管理者権限を要しないインストールの可否を試す。WebView2は既存ランタイムを利用し、ランタイムなしのオフライン端末では同梱方式のサイズ・導入要件を検証する。署名とタイムスタンプは公開承認後のリリース要件。ARM64、更新サーバー、管理者インストールは初版から外す。 [Tauri Windowsインストーラー](https://v2.tauri.app/distribute/windows-installer/)

## ローカル分類

以下の精度・リソース・速度は公開された機能に基づく相対的な見込み。端末上の実測結果ではない。

| 方式 | 日本語分類への見込み | CPU、メモリ、速度の見込み | 導入・配布 |
| --- | --- | --- | --- |
| 正規化・キーワード・優先順位 | 固有用語と定型表現に強い。言い換え、短い表題、複数話題で漏れやすい | 最小。多件数の基準にする | Rust内で動作。辞書はアプリ設定。まず語句一致から始める |
| 文字n-gramと軽量分類器（TF-IDF＋線形モデル） | 日本語の分かち書きなしで試せる。新規カテゴリや表現の変化にはラベル付き例が必要 | 学習と語彙に依存。推論は軽量の見込み | 外部プロセス不要。合成例による再学習やモデル形式の管理が必要 |
| multilingual-e5-small と ONNX Runtime（Rustの `ort` 候補） | 日本語と英語の表現の違いを吸収できる見込み。カテゴリ説明・例との類似度で候補を作る。短文、近いカテゴリ、分岐会話は評価が必要 | CPU推論。入力長、バッチ、量子化で変動。類似度比較に生成は不要 | モデル、トークナイザー、ランタイムと前処理を版・ハッシュで固定。インポート済みのローカルモデルで動かす |
| llama.cpp ＋ Qwen3-0.6Bの量子化GGUF候補 | 不定形入力やカテゴリ説明に対応し得る。小型モデルの精度と出力形式は要測定 | 量子化と文脈長に依存。逐次生成で遅延とCPU負荷が増えやすい | 固定のローカル実行形式とモデルの配置が必要。モデル取得元と再配布条件を確認 |
| Ollama ＋同系列・同サイズのローカルモデル | モデルの特性に依存。実行基盤の変更だけで精度が上がるとはみなさない | 常駐分を含むメモリ・CPUを計測し、生成方式同士で比較 | 別ランタイム、モデル取得と管理が必要。クラウド無効化とループバック限定を検証する |

根拠は指定モデルのカードと各実行基盤の公式資料。Qwenの公式ウェイト、変換したGGUF、ONNXモデル、ランタイム、辞書を個別に扱い、出所・ライセンス・配布表示・ハッシュを確認する。 [multilingual-e5-small](https://huggingface.co/intfloat/multilingual-e5-small) [ort](https://github.com/pykeio/ort) [Qwen3-0.6B](https://huggingface.co/Qwen/Qwen3-0.6B) [llama.cpp](https://github.com/ggml-org/llama.cpp) [Ollama FAQ](https://docs.ollama.com/faq)

### 推奨構成と評価の判定

ルールを先に適用し、結論が出ない会話にローカル埋め込みモデルを使う構成を第一候補とする。ルールの衝突、低スコア、上位候補の差が小さい場合は要確認。モデルは有効な分類IDの候補を出すだけとする。Ollamaは比較対象とし、必須の導入手順に含めない。該当モデルが評価を通らない場合は、ルール機能を試作版で維持し、軽量分類器または量子化モデルを再評価する。

- 合成した日本語中心の会話を初期目安300件用意する。例は開発、学習、仕事、生活などの合意済みジャンルに割り当て、短文、日英混在、複数話題、分類対象外、注入を含める。類似の会話やテンプレートを学習・調整用と最終評価用にまたがらせない。
- 固定した同一評価データとCPU環境で、macro-F1、カテゴリ別再現率、要確認率、採用した候補の適合率を測る。要確認を含めた成績と、候補確定分の成績を併記する。分類外や人同士で判断が分かれたケースは別集計する。
- 端末のCPU・RAM、モデル版・量子化・最大入力長・スレッド数を記録する。初回起動時間、ウォーム時の中央値とp95、100件バッチの所要時間、ピークメモリ、平均CPU、配布容量と追加手順を測定する。インストーラーに同梱する場合と別配置の場合を比較する。
- 暫定の採用基準は、同じ候補確定率でルール単体よりmacro-F1が5ポイント以上改善、または同等の候補適合率で確定率を10ポイント以上改善すること。CPUのみで100件を120秒以内、分類処理で追加のピークメモリ2 GiB以内、分類中の外向き通信ゼロを初期目標とする。基準と評価端末の確定はユーザーレビュー後とする。
