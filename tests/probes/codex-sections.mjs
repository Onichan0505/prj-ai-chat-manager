import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import { mkdir, mkdtemp, readFile, realpath, rm, writeFile } from 'node:fs/promises';
import { networkInterfaces, tmpdir } from 'node:os';
import { dirname, isAbsolute, join, resolve } from 'node:path';
import { createInterface } from 'node:readline';

const binary = process.argv[2];
const windows = process.platform === 'win32';
if (windows) {
  assert.equal(process.env.GITHUB_ACTIONS, 'true', 'Run the Windows probe on a disposable GitHub Actions runner');
  assert.equal(process.env.ACM_CODEX_OUTBOUND_BLOCKED, 'true', 'Block Codex outbound traffic before starting the Windows probe');
} else {
  assert.equal(process.platform, 'linux', 'Run this probe inside the offline Linux container');
  assert.ok(Object.values(networkInterfaces()).flat().every(({ internal }) => internal),
    'Run this probe with container networking disabled');
}
assert.ok(binary && isAbsolute(binary), 'Pass the absolute path of the isolated Codex binary');

const temporaryDirectory = await realpath(tmpdir());
const root = await mkdtemp(join(temporaryDirectory, 'acm-codex-test-'));
const codexHome = join(root, 'codex-home');
const cwd = join(root, 'project');
const sessionDate = '2026-11-29';
const timestamp = `${sessionDate}T00:00:00.000Z`;
const sessions = join(codexHome, 'sessions', ...sessionDate.split('-'));
const listParams = { currentAccountOnly: false, modelProviders: [], sourceKinds: ['cli'] };

async function fixture(label) {
  const id = randomUUID();
  const file = join(sessions, `rollout-${sessionDate}T00-00-00-${id}.jsonl`);
  const preview = `合成データの会話 ${label}`;
  const records = [
    {
      type: 'session_meta',
      payload: {
        id,
        session_id: id,
        timestamp,
        cwd,
        originator: 'codex',
        cli_version: '0.0.0',
        source: 'cli',
        model_provider: 'openai',
      },
    },
    {
      type: 'response_item',
      payload: { type: 'message', role: 'user', content: [{ type: 'input_text', text: preview }] },
    },
    { type: 'event_msg', payload: { type: 'user_message', message: preview, kind: 'plain' } },
  ];
  await writeFile(file, records.map((record) => JSON.stringify({ timestamp, ...record })).join('\n') + '\n');
  return { id, file, preview };
}

async function checksum({ file }) {
  return createHash('sha256').update(await readFile(file)).digest('hex');
}

async function withServer(run) {
  const windowsEnvironment = windows ? {
    SystemRoot: process.env.SystemRoot,
    USERPROFILE: root,
    APPDATA: root,
    LOCALAPPDATA: root,
    TEMP: root,
    TMP: root,
  } : {};
  const child = spawn(binary, ['app-server', '--listen', 'stdio://'], {
    cwd,
    env: {
      ...windowsEnvironment, PATH: process.env.PATH,
      HOME: root, CODEX_HOME: codexHome, CODEX_SQLITE_HOME: codexHome,
    },
    stdio: ['pipe', 'pipe', 'pipe'],
  });
  let stderr = '';
  child.stderr.setEncoding('utf8').on('data', (data) => { stderr = (stderr + data).slice(-4000); });
  const pending = new Map();
  const notifications = [];
  const lines = createInterface({ input: child.stdout });
  const stopped = new Promise((resolve) => {
    child.once('error', (error) => resolve({ error }));
    child.once('close', (code, signal) => resolve({ code, signal }));
  });
  child.stdin.on('error', () => {});
  lines.on('line', (line) => {
    const message = JSON.parse(line);
    if (message.method && message.id === undefined) notifications.push(message);
    const complete = pending.get(message.id);
    if (complete) complete(message);
  });

  let id = 0;
  async function request(method, params) {
    const requestId = ++id;
    const response = new Promise((resolve) => pending.set(requestId, resolve));
    child.stdin.write(JSON.stringify({ id: requestId, method, params }) + '\n');
    let timer;
    try {
      const timeout = new Promise((resolve) => {
        timer = setTimeout(() => resolve({ error: 'RPC timeout' }), 10_000);
      });
      const result = await Promise.race([response, stopped, timeout]);
      if (result.error || !Object.hasOwn(result, 'result')) {
        throw new Error(`${method}: ${JSON.stringify(result)}\n${stderr}`);
      }
      return result.result;
    } finally {
      clearTimeout(timer);
      pending.delete(requestId);
    }
  }

  try {
    await request('initialize', { clientInfo: { name: 'ai-chat-manager-probe', version: '0.1.0' } });
    child.stdin.write('{"method":"initialized"}\n');
    return await run(request, notifications);
  } finally {
    child.stdin.end();
    const timer = setTimeout(() => child.kill('SIGKILL'), 3000);
    await stopped;
    clearTimeout(timer);
    lines.close();
  }
}

async function sectionOrder(request, sectionId) {
  const { data } = await request('thread/list', {
    ...listParams, sectionId, sortKey: 'section_position', sortDirection: 'asc',
  });
  return data.map(({ id }) => id);
}

async function move(request, threadId, sectionId, beforeThreadId) {
  await request('thread/section/move', { threadId, sectionId, beforeThreadId });
}

try {
  await mkdir(sessions, { recursive: true });
  await mkdir(cwd);
  await writeFile(join(codexHome, 'config.toml'), 'cli_auth_credentials_store = "file"\n[analytics]\nenabled = false\n');
  const target = await fixture('移動対象');
  const anchor = await fixture('元の並び順の基準');
  const unassigned = await fixture('未割当から移動する対象');
  const fixtures = [target, anchor, unassigned];
  const originalContent = await Promise.all(fixtures.map(checksum));
  const [originId, destinationId] = await withServer(async (request, notifications) => {
    // This default list call may populate metadata for the synthetic rollouts.
    const initial = await request('thread/list', listParams);
    assert.deepEqual(new Set(initial.data.map(({ id }) => id)), new Set(fixtures.map(({ id }) => id)));
    const indexed = await request('thread/list', { ...listParams, useStateDbOnly: true });
    assert.deepEqual(new Set(indexed.data.map(({ id }) => id)), new Set(fixtures.map(({ id }) => id)));

    const { section: origin } = await request('threadSection/create', { name: '元の分類' });
    const { section: destination } = await request('threadSection/create', { name: '移動先' });
    await move(request, target.id, origin.id);
    await move(request, anchor.id, origin.id);
    assert.deepEqual(await sectionOrder(request, origin.id), [target.id, anchor.id]);
    await move(request, target.id, destination.id);
    await move(request, unassigned.id, destination.id);
    assert.deepEqual(await sectionOrder(request, origin.id), [anchor.id]);
    assert.deepEqual(await sectionOrder(request, destination.id), [target.id, unassigned.id]);
    assert.ok(notifications.some(({ method, params }) =>
      method === 'thread/section/changed' && params.threadId === target.id && params.sectionId === destination.id));
    return [origin.id, destination.id];
  });
  console.log('PASS: synthetic import, indexed read, move, ordering and connected-client notification');

  await withServer(async (request) => {
    assert.deepEqual(await sectionOrder(request, destinationId), [target.id, unassigned.id]);
    const { thread } = await request('thread/read', { threadId: target.id, includeTurns: false });
    assert.equal(thread.id, target.id);
    assert.equal(await realpath(thread.cwd), await realpath(cwd));
    assert.equal(thread.preview, target.preview);
    await move(request, target.id, originId, anchor.id);
    await move(request, unassigned.id, null);
    assert.deepEqual(await sectionOrder(request, originId), [target.id, anchor.id]);
    assert.deepEqual(await sectionOrder(request, destinationId), []);
  });
  console.log('PASS: move persisted across restarts, ID and cwd preserved, original order restored');
  await withServer(async (request) => {
    assert.deepEqual(await sectionOrder(request, originId), [target.id, anchor.id]);
    const { data } = await request('thread/list', { ...listParams, sectionId: null });
    assert.deepEqual(data.map(({ id }) => id), [unassigned.id]);
  });
  await withServer(async (reader, notifications) => {
    assert.deepEqual(await sectionOrder(reader, originId), [target.id, anchor.id]);
    await withServer(async (writer) => {
      await move(writer, target.id, destinationId);
      assert.deepEqual(await sectionOrder(reader, destinationId), [target.id]);
      await move(writer, target.id, originId, anchor.id);
      assert.deepEqual(await sectionOrder(reader, originId), [target.id, anchor.id]);
    });
    const crossProcessNotification = notifications.some(({ method, params }) =>
      method === 'thread/section/changed' && params.threadId === target.id);
    console.log(`PASS: a second server saw the move and restore on refresh; cross-process notification observed: ${crossProcessNotification}`);
  });
  assert.deepEqual(await Promise.all(fixtures.map(checksum)), originalContent);
  console.log('PASS: restored order and unassigned state persisted; rollout content unchanged');
} finally {
  assert.equal(dirname(resolve(root)), temporaryDirectory);
  await rm(root, { recursive: true, force: true });
}
