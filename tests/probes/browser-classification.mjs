import assert from 'node:assert/strict';
import { createReadStream } from 'node:fs';
import { stat } from 'node:fs/promises';
import { createServer as createHttpServer } from 'node:http';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { createServer as createViteServer } from 'vite';

const [lab, browser] = process.argv.slice(2);
assert.ok(lab && browser, 'Pass the local model lab and Chromium executable path');
const require = createRequire(resolve(lab, 'package.json'));
const { chromium } = require('playwright-core');
const modelRoot = resolve(lab, 'models/Xenova/multilingual-e5-small');
const modelPrefix = '/model-files/Xenova/multilingual-e5-small/';
const modelFiles = new Set([
  'config.json', 'tokenizer.json', 'tokenizer_config.json', 'onnx/model_quantized.onnx',
]);
const vite = await createViteServer({
  server: { middlewareMode: true, hmr: false },
  appType: 'spa',
});
const http = createHttpServer(async (request, response) => {
  if (!request.url?.startsWith(modelPrefix)) {
    vite.middlewares(request, response);
    return;
  }
  const name = request.url.slice(modelPrefix.length);
  if (!modelFiles.has(name)) {
    response.writeHead(404).end();
    return;
  }
  const path = join(modelRoot, name);
  try {
    const { size } = await stat(path);
    response.writeHead(200, {
      'Content-Type': name.endsWith('.json') ? 'application/json' : 'application/octet-stream',
      'Content-Length': size,
    });
    createReadStream(path).pipe(response);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise((ready) => http.listen(0, '127.0.0.1', ready));
const origin = `http://127.0.0.1:${http.address().port}`;
const extraOrigins = [];
const modelRequests = [];
const browserProcess = await chromium.launch({ executablePath: browser, headless: true });
try {
  const page = await browserProcess.newPage();
  await page.route('**/*', (route) => {
    const url = new URL(route.request().url());
    if (url.pathname.includes('model-files') || url.pathname.includes('multilingual-e5-small')) {
      modelRequests.push(url.pathname);
    }
    if (url.origin === origin) return route.continue();
    extraOrigins.push(url.origin);
    return route.abort();
  });
  await page.addInitScript(() => {
    const data = {
      genres: [
        { id: 1, name: '開発' }, { id: 2, name: '学習' }, { id: 3, name: '仕事' },
        { id: 4, name: '生活' }, { id: 5, name: '旅行' }, { id: 6, name: '創作' },
      ],
      rules: [],
      chats: [{ id: 7, title: '合成会話', service: 'chatgpt', scope: 'テスト', sourceId: 'example', genreId: null }],
      backups: [],
      events: [],
      projects: [],
    };
    let prepared;
    window.__TAURI_INTERNALS__ = {
      convertFileSrc: () => location.origin + '/model-files',
      async invoke(command, args) {
        if (command === 'snapshot') return data;
        if (command === 'verified_model_path') return '/synthetic-model-root';
        if (command === 'classification_inputs') {
          return { revision: 1, items: [{ chatId: 7, text: 'TypeScriptのAPIに壊れたユニットテストがあり、コードを修正したい' }] };
        }
        if (command === 'dry_run') {
          prepared = args?.candidates || [];
          return { token: 'token', changes: prepared.map(({ chatId, genreId }) => ({
            chatId, fromGenreId: null, toGenreId: genreId, method: 'model',
          })), conflicts: 0, unresolved: prepared.length ? 0 : 1 };
        }
        if (command === 'apply_preview' && args.token === 'token' && args.ids[0] === 7 && prepared[0]) {
          data.chats[0].genreId = prepared[0].genreId;
          return 1;
        }
        throw new Error('Unknown command');
      },
    };
  });
  await page.goto(origin);
  const directCandidates = await page.evaluate(async () => {
    const { runClassifier } = await import('/src/classification.ts');
    return runClassifier('/synthetic-model-root',
      [{ chatId: 7, text: 'TypeScriptのAPIに壊れたユニットテストがあり、コードを修正したい' }],
      [{ id: 1, name: '開発' }, { id: 2, name: '学習' }, { id: 3, name: '仕事' },
        { id: 4, name: '生活' }, { id: 5, name: '旅行' }, { id: 6, name: '創作' }],
      []);
  });
  assert.deepEqual(directCandidates, [{ chatId: 7, genreId: 1 }]);
  await page.getByRole('button', { name: '分類をプレビュー' }).click();
  await page.getByRole('heading', { name: '分類のプレビュー' }).waitFor({ timeout: 45_000 });
  assert.equal(await page.locator('.preview').getByText('未分類 → 開発').count(), 1,
    await page.getByRole('status').textContent());
  await page.locator('.preview').getByRole('checkbox').check();
  await page.getByRole('button', { name: '1件を承認して適用' }).click();
  await page.getByRole('status').getByText('1件のローカル分類を適用しました').waitFor();
  assert.deepEqual(extraOrigins, []);
  console.log('PASS: browser WASM inference, approval UI and zero external requests with synthetic data');
} catch (error) {
  throw new Error(`Model requests: ${modelRequests.join(', ')}`, { cause: error });
} finally {
  await browserProcess.close();
  await vite.close();
  await new Promise((closed) => http.close(closed));
}
