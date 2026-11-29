import { StrictMode, useEffect, useState, type FormEvent } from 'react';
import { createRoot } from 'react-dom/client';
import { invoke } from '@tauri-apps/api/core';
import type { Candidate, ModelInput } from './classification';
import './styles.css';

type Genre = { id: number; name: string };
type Rule = { id: number; phrase: string; priority: number; genreId: number };
type Chat = {
  id: number;
  title: string | null;
  service: 'chatgpt' | 'codex';
  scope: string;
  sourceId: string;
  genreId: number | null;
};
type Event = { id: number; action: string; count: number; time: string };
type BackupReason = 'manual' | 'beforeApply' | 'beforeRestore' | 'beforeProjectPlan';
type Backup = { id: string; createdAt: number | null; reason: BackupReason | null };
type ProjectMove = { chatId: number; previous: string; destination: string; status: 'planned' | 'confirmed' | 'held' };
type Snapshot = { genres: Genre[]; rules: Rule[]; chats: Chat[]; backups: Backup[]; events: Event[]; projects: ProjectMove[] };
type Proposal = { chatId: number; fromGenreId: number | null; toGenreId: number; method: 'rule' | 'model' };
type Preview = { token: string; changes: Proposal[]; conflicts: number; unresolved: number };
type ImportResult = { count: number; skipped: number };

const empty: Snapshot = { genres: [], rules: [], chats: [], backups: [], events: [], projects: [] };
const serviceName = { chatgpt: 'ChatGPT', codex: 'Codex' };
const actionNames: Record<string, string> = {
  import: '取り込み', genre: 'ジャンルを保存', rule: 'ルールを変更', apply: '分類を適用', restore: '復元',
  project_plan: '移動予定を記録', project_report: 'ChatGPTの申告を記録',
};
const moveStatus = { planned: '移動予定', confirmed: 'ユーザー確認済み', held: '保留' };
const backupReasonNames: Record<BackupReason, string> = {
  manual: '手動作成',
  beforeApply: '分類の適用前',
  beforeRestore: '復元前の退避',
  beforeProjectPlan: 'ChatGPTの移動予定を保存する前',
};

function backupLabel(backup: Backup) {
  const time = backup.createdAt === null ? '日時不明' : new Date(backup.createdAt).toLocaleString('ja-JP');
  const reason = backup.reason === null ? '作成理由不明' : backupReasonNames[backup.reason];
  return `${time} · ${reason} · ${backup.id.slice(0, 8)}`;
}

function App() {
  const [snapshot, setSnapshot] = useState(empty);
  const [notice, setNotice] = useState('');
  const [busy, setBusy] = useState(false);
  const [scope, setScope] = useState('個人');
  const [genreId, editGenreId] = useState<number | null>(null);
  const [genreName, setGenreName] = useState('');
  const [ruleInput, setRuleInput] = useState<Omit<Rule, 'id'> & { id: number | null }>({
    id: null, phrase: '', priority: 10, genreId: 0,
  });
  const [preview, setPreview] = useState<Preview | null>(null);
  const [selected, setSelected] = useState<number[]>([]);
  const [backup, setBackup] = useState('');
  const [restoreReady, setRestoreReady] = useState(false);
  const [filter, setFilter] = useState('all');
  const [query, setQuery] = useState('');
  const [useModel, setUseModel] = useState(true);
  const [projectChat, setProjectChat] = useState<number | null>(null);
  const [previous, setPrevious] = useState('');
  const [destination, setDestination] = useState('');
  const [privateConfirmed, setPrivateConfirmed] = useState(false);
  const selectedBackup = snapshot.backups.find(({ id }) => id === backup);

  async function refresh() {
    setSnapshot(await invoke<Snapshot>('snapshot'));
  }

  useEffect(() => {
    void refresh().catch(() => setNotice('ローカルデータベースを開けませんでした'));
  }, []);

  async function run(work: () => Promise<void>) {
    setBusy(true);
    setNotice('');
    try {
      await work();
    } catch (error) {
      setNotice(typeof error === 'string' ? error : '処理を完了できませんでした');
    } finally {
      setBusy(false);
    }
  }

  function clearPlan() {
    setPreview(null);
    setSelected([]);
  }

  async function makePreview() {
    let inputRevision: number | null = null;
    let candidates: Candidate[] = [];
    if (useModel) {
      try {
        const path = await invoke<string | null>('verified_model_path');
        if (path) {
          const input = await invoke<{ revision: number; items: ModelInput[] }>('classification_inputs');
          const { runClassifier } = await import('./classification');
          candidates = await runClassifier(path, input.items, snapshot.genres, snapshot.rules);
          inputRevision = input.revision;
        } else {
          setNotice('ローカルモデルが未配置のためルールで分類しました');
        }
      } catch {
        setNotice('ローカルモデルを実行できなかったためルールで分類しました');
      }
    }
    setPreview(await invoke<Preview>('dry_run', { inputRevision, candidates }));
    setSelected([]);
  }

  function importSource(source: Chat['service']) {
    void run(async () => {
      const result = await invoke<ImportResult | null>('import_history', { source, scope });
      if (!result) return;
      clearPlan();
      await refresh();
      setNotice(`${result.count}件を取り込みました。スキップ ${result.skipped}件。`);
    });
  }

  function openChatGpt() {
    void run(async () => {
      await invoke('open_chatgpt');
      setNotice('ChatGPTの会話メニューから「プロジェクトに移動」を選んでください');
    });
  }

  function submitGenre(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void run(async () => {
      await invoke('save_genre', { id: genreId, name: genreName });
      editGenreId(null);
      setGenreName('');
      clearPlan();
      await refresh();
      setNotice('ジャンルを保存しました');
    });
  }

  function submitRule(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void run(async () => {
      await invoke('save_rule', { rule: { ...ruleInput, genreId: ruleInput.genreId || snapshot.genres[0]?.id } });
      setRuleInput({ id: null, phrase: '', priority: 10, genreId: 0 });
      clearPlan();
      await refresh();
      setNotice('ルールを保存しました');
    });
  }

  const genreLabel = (id: number | null) =>
    snapshot.genres.find((genre) => genre.id === id)?.name ?? '未分類';
  const chatTitle = (chat: Chat | undefined) => chat?.title || chat?.sourceId || '会話';
  const chatted = new Map(snapshot.chats.map((chat) => [chat.id, chat]));
  const projectMoves = new Map(snapshot.projects.map((move) => [move.chatId, move]));
  const selectedProject = projectChat === null ? undefined : projectMoves.get(projectChat);
  const matches = snapshot.chats.filter((chat) =>
    (filter === 'all' || (filter === 'unassigned' ? chat.genreId === null : chat.genreId === Number(filter)))
    && `${chat.title ?? ''} ${chat.sourceId}`.toLowerCase().includes(query.trim().toLowerCase()));

  return (
    <div className="shell">
      <header className="header">
        <div>
          <div className="app-name">AI Chat Manager</div>
          <p>履歴のローカル整理</p>
        </div>
        <div className="preview-actions">
          <label><input checked={useModel} type="checkbox" onChange={(event) => setUseModel(event.target.checked)} /> ローカルAIを使用</label>
          <button className="primary" disabled={busy || !snapshot.chats.length}
            onClick={() => void run(makePreview)}>アプリ内の分類をプレビュー</button>
        </div>
      </header>
      <div className="status" role="status" aria-live="polite">{busy ? '処理中…' : notice}</div>
      <main>
        <aside aria-label="取り込みと分類設定">
          <section className="card">
            <h2>履歴の取り込み</h2>
            <label>取り込み元の識別名
              <input value={scope} maxLength={80} onChange={(event) => setScope(event.target.value)} />
            </label>
            <div className="actions">
              <button disabled={busy || !scope.trim()} onClick={() => importSource('chatgpt')}>ChatGPT ZIP</button>
              <button disabled={busy || !scope.trim()} onClick={() => importSource('codex')}>Codex JSONL</button>
            </div>
            <p>ChatGPTの公式エクスポート、またはCodexのセッションファイルを選びます。</p>
          </section>
          <section className="card">
            <h2>ジャンル</h2>
            <ul className="editable">
              {snapshot.genres.map((genre) => <li key={genre.id}>
                <button type="button" onClick={() => { editGenreId(genre.id); setGenreName(genre.name); }}>
                  {genre.name}<span>編集</span>
                </button>
              </li>)}
            </ul>
            <form onSubmit={submitGenre}>
              <label>{genreId ? 'ジャンル名を変更' : 'ジャンルを追加'}
                <input value={genreName} required maxLength={40} onChange={(event) => setGenreName(event.target.value)} />
              </label>
              <div className="actions">
                <button disabled={busy || !genreName.trim()}>保存</button>
                {genreId && <button type="button" onClick={() => { editGenreId(null); setGenreName(''); }}>キャンセル</button>}
              </div>
            </form>
          </section>
          <section className="card">
            <h2>キーワードルール</h2>
            <p>タイトルと取り込み時の本文の一部に適用します。大きい優先度が先です。</p>
            <ul className="editable">
              {snapshot.rules.map((rule) => <li key={rule.id} className="rule">
                <button type="button" onClick={() => setRuleInput(rule)}>
                  {rule.phrase}<span>{genreLabel(rule.genreId)} / {rule.priority}</span>
                </button>
              </li>)}
            </ul>
            <form onSubmit={submitRule}>
              <label>一致する語句
                <input value={ruleInput.phrase} maxLength={120} required onChange={(event) => setRuleInput({ ...ruleInput, phrase: event.target.value })} />
              </label>
              <div className="fields">
                <label>割り当て先
                  <select value={ruleInput.genreId || snapshot.genres[0]?.id || ''} onChange={(event) => setRuleInput({ ...ruleInput, genreId: Number(event.target.value) })}>
                    {snapshot.genres.map((genre) => <option key={genre.id} value={genre.id}>{genre.name}</option>)}
                  </select>
                </label>
                <label>優先度
                  <input type="number" min="-1000" max="1000" required value={ruleInput.priority} onChange={(event) => setRuleInput({ ...ruleInput, priority: Number(event.target.value) })} />
                </label>
              </div>
              <div className="actions">
                <button disabled={busy || !ruleInput.phrase.trim()}>保存</button>
                {ruleInput.id && <button type="button" disabled={busy} onClick={() => {
                  if (!window.confirm('このルールを削除しますか？')) return;
                  void run(async () => {
                    await invoke('remove_rule', { id: ruleInput.id });
                    setRuleInput({ id: null, phrase: '', priority: 10, genreId: 0 });
                    clearPlan();
                    await refresh();
                  });
                }}>削除</button>}
              </div>
            </form>
          </section>
        </aside>
        <div className="workspace">
          {preview && <section className="card preview">
            <h2>アプリ内の分類プレビュー</h2>
            <p>変更 {preview.changes.length}件、ルール衝突 {preview.conflicts}件、候補なし {preview.unresolved}件</p>
            {preview.changes.length > 0 && <>
              <button onClick={() => setSelected(selected.length ? [] : preview.changes.map(({ chatId }) => chatId))}>
                {selected.length ? '選択を解除' : '全件を選択'}
              </button>
              <ul className="result-list">
                {preview.changes.map((change) => {
                  const chat = chatted.get(change.chatId);
                  return <li key={change.chatId}>
                    <label>
                      <input type="checkbox" checked={selected.includes(change.chatId)}
                        onChange={(event) => setSelected(event.target.checked ? [...selected, change.chatId] : selected.filter((id) => id !== change.chatId))} />
                      <span className="preview-chat">
                        {chatTitle(chat)}
                        {chat && <small>{serviceName[chat.service]}・{chat.scope}</small>}
                      </span>
                      <span className="transition">
                        {genreLabel(change.fromGenreId)} → {genreLabel(change.toGenreId)}
                        <small>{change.method === 'model' ? 'ローカルAI' : 'キーワード'}</small>
                      </span>
                    </label>
                  </li>;
                })}
              </ul>
            </>}
            <div className="actions">
              <button className="primary" disabled={busy || !selected.length} onClick={() => void run(async () => {
                const count = await invoke<number>('apply_preview', { token: preview.token, ids: selected });
                clearPlan();
                await refresh();
                setNotice(`${count}件をAI Chat Manager内で分類しました`);
              })}>{selected.length}件を承認してアプリ内に適用</button>
              <button onClick={clearPlan}>閉じる</button>
            </div>
          </section>}
          <section className="card history">
            <div className="section-top">
              <h1>チャット履歴 <span>{matches.length}件</span></h1>
              <button disabled={busy} onClick={openChatGpt}>ChatGPT公式画面を開く</button>
            </div>
            <div className="fields filters">
              <label>タイトルまたは会話ID
                <input value={query} type="search" onChange={(event) => setQuery(event.target.value)} />
              </label>
              <label>ジャンル
                <select value={filter} onChange={(event) => setFilter(event.target.value)}>
                  <option value="all">すべて</option>
                  <option value="unassigned">未分類</option>
                  {snapshot.genres.map((genre) => <option key={genre.id} value={genre.id}>{genre.name}</option>)}
                </select>
              </label>
            </div>
            {!matches.length ? <p className="empty">表示する会話がありません。</p> :
              <ul className="result-list">
                {matches.slice(0, 300).map((chat) => <li key={chat.id} className="chat-row">
                  <div>
                    <strong>{chatTitle(chat)}</strong>
                    <small>{serviceName[chat.service]}・{chat.scope}</small>
                  </div>
                  <span>{genreLabel(chat.genreId)}</span>
                  {chat.service === 'codex' && <button disabled={busy} onClick={() => void run(async () => {
                    await invoke('open_codex', { id: chat.sourceId });
                  })}>Codexで開く</button>}
                  {chat.service === 'chatgpt' && chat.genreId !== null &&
                    <button disabled={busy} onClick={() => {
                      const move = projectMoves.get(chat.id);
                      setProjectChat(chat.id);
                      setPrevious(move?.previous ?? '');
                      setDestination(move?.destination ?? genreLabel(chat.genreId));
                      setPrivateConfirmed(false);
                    }}>{projectMoves.has(chat.id) ? `ChatGPT移動（${moveStatus[projectMoves.get(chat.id)!.status]}）` : 'ChatGPTの移動を準備'}</button>}
                </li>)}
              </ul>}
            {matches.length > 300 && <p>先頭300件を表示しています。絞り込むと残りを確認できます。</p>}
          </section>
          {projectChat !== null && <section className="card">
            <h2>ChatGPT公式プロジェクトへの手動移動</h2>
            <p>{chatTitle(chatted.get(projectChat))}</p>
            {selectedProject && <p>{selectedProject.previous} → {selectedProject.destination}・{moveStatus[selectedProject.status]}</p>}
            <p>ChatGPTで現在の所属と非共有の移動先を確認してください。ここで予定を保存した後、ChatGPT公式画面の会話メニューから「プロジェクトに移動」を選びます。</p>
            <div className="fields">
              <label>現在の所属（なければ「所属なし」）
                <input maxLength={140} value={previous} onChange={(event) => setPrevious(event.target.value)} />
              </label>
              <label>移動先プロジェクト
                <input maxLength={140} value={destination} onChange={(event) => setDestination(event.target.value)} />
              </label>
            </div>
            <label className="checkline">
              <input type="checkbox" checked={privateConfirmed} onChange={(event) => setPrivateConfirmed(event.target.checked)} />
              移動先が非共有で、現在の所属を確認しました
            </label>
            <div className="actions">
              <button disabled={busy || !privateConfirmed || !previous.trim() || !destination.trim()}
                onClick={() => void run(async () => {
                  await invoke('record_project_plan', { id: projectChat, previous, destination, privateConfirmed });
                  clearPlan();
                  await refresh();
                  setNotice('移動予定を保存しました。ChatGPT公式画面で手動移動してください');
                })}>承認して移動予定を保存</button>
              {selectedProject && <button disabled={busy} onClick={openChatGpt}>ChatGPT公式画面を開く</button>}
              {selectedProject && selectedProject.status !== 'confirmed' &&
                (['confirmed', 'held'] as const).map((status) => <button key={status} disabled={busy}
                  onClick={() => void run(async () => {
                    await invoke('report_project_move', { id: projectChat, status });
                    clearPlan();
                    await refresh();
                  })}>{status === 'confirmed' ? '移動できたと記録' : '保留にする'}</button>)}
              <button onClick={() => setProjectChat(null)}>閉じる</button>
            </div>
          </section>}
          <section className="card">
            <h2>バックアップと処理ログ</h2>
            <div className="actions">
              <button disabled={busy} onClick={() => void run(async () => {
                const id = await invoke<string>('create_backup');
                await refresh();
                setBackup(id);
                setRestoreReady(false);
                setNotice('ローカルバックアップを作成しました');
              })}>バックアップを作成</button>
              <select className="backup-selector" aria-label="復元するバックアップ" value={selectedBackup?.id ?? ''} disabled={busy} onChange={(event) => {
                setBackup(event.target.value);
                setRestoreReady(false);
              }}>
                <option value="">復元するバックアップを選択</option>
                {snapshot.backups.map((entry) => <option key={entry.id} value={entry.id}>{backupLabel(entry)}</option>)}
              </select>
              <button disabled={busy || !selectedBackup} onClick={() => setRestoreReady(true)}>復元を確認</button>
            </div>
            {restoreReady && selectedBackup && <div className="restore">
              <p>現在のローカルデータを退避し、選んだバックアップから復元します。</p>
              <p>{backupLabel(selectedBackup)}</p>
              <div className="actions">
                <button className="primary" disabled={busy} onClick={() => void run(async () => {
                  await invoke('restore_backup', { id: selectedBackup.id });
                  clearPlan();
                  setRestoreReady(false);
                  await refresh();
                  setNotice('ローカルデータを復元しました。本文を再分類する場合は履歴を再取り込みしてください');
                })}>承認して復元</button>
                <button onClick={() => setRestoreReady(false)}>キャンセル</button>
              </div>
            </div>}
            <ul className="events">
              {snapshot.events.map((event) => <li key={event.id}>
                <time>{new Date(event.time.replace(' ', 'T') + 'Z').toLocaleString('ja-JP')}</time>
                <span>{actionNames[event.action] ?? event.action}</span><span>{event.count}件</span>
              </li>)}
            </ul>
          </section>
        </div>
      </main>
    </div>
  );
}

const root = document.getElementById('root');
if (root) createRoot(root).render(<StrictMode><App /></StrictMode>);
