#!/usr/bin/env node
// Minimal headless Chrome smoke test: loads the local launcher, waits for the
// Unity runtime and fails on any JS console/exception/HTTP error.
import { spawn } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const chrome =
  process.env.CHROME_PATH ||
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const url = process.argv[2] || 'https://localhost:6768/';
const port = 9350 + Math.floor(Math.random() * 100);
const profile = mkdtempSync(join(tmpdir(), 'sf-smoke-'));
const proc = spawn(
  chrome,
  [
    '--headless=new',
    `--remote-debugging-port=${port}`,
    `--user-data-dir=${profile}`,
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-background-networking',
    '--enable-unsafe-swiftshader',
    '--lang=en-US',
    '--window-size=1024,768',
    'about:blank',
  ],
  { stdio: ['ignore', 'ignore', 'pipe'] },
);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function getWs() {
  for (let i = 0; i < 60; i++) {
    try {
      const res = await fetch(`http://127.0.0.1:${port}/json/list`);
      const list = await res.json();
      const page = list.find((t) => t.type === 'page');
      if (page) return page.webSocketDebuggerUrl;
    } catch {}
    await sleep(250);
  }
  throw new Error('no devtools target');
}

const ws = new WebSocket(await getWs());
await new Promise((resolve, reject) => {
  ws.onopen = resolve;
  ws.onerror = reject;
});
let nextId = 0;
const pending = new Map();
const events = [];
ws.onmessage = (event) => {
  const message = JSON.parse(event.data);
  if (message.id && pending.has(message.id)) {
    pending.get(message.id)(message);
    pending.delete(message.id);
  } else if (message.method) {
    events.push(message);
  }
};
const send = (method, params = {}) => {
  const id = ++nextId;
  ws.send(JSON.stringify({ id, method, params }));
  return new Promise((resolve) => {
    pending.set(id, resolve);
    setTimeout(() => {
      if (pending.has(id)) {
        pending.delete(id);
        resolve({ timeout: true });
      }
    }, 15000);
  });
};
const evaluate = async (expression) => {
  const result = await send('Runtime.evaluate', {
    expression,
    returnByValue: true,
    awaitPromise: true,
  });
  return result.result?.result?.value;
};

await send('Runtime.enable');
await send('Log.enable');
await send('Network.enable');
await send('Page.enable');
await send('Page.navigate', { url });
let loaded = false;
for (let i = 0; i < 100; i++) {
  if (await evaluate('!!window.game')) {
    loaded = true;
    break;
  }
  await sleep(500);
}
await sleep(3000);
console.log(
  await evaluate(
    `JSON.stringify({title:document.title,game:!!window.game,canvas:!!document.querySelector('#canvas')})`,
  ),
);

const errors = [];
for (const event of events) {
  if (
    event.method === 'Runtime.consoleAPICalled' &&
    ['error', 'assert'].includes(event.params.type)
  ) {
    errors.push(
      (event.params.args || [])
        .map((a) => a.value ?? a.description ?? '')
        .join(' '),
    );
  }
  if (
    event.method === 'Log.entryAdded' &&
    event.params.entry.level === 'error'
  ) {
    errors.push(event.params.entry.text);
  }
  if (event.method === 'Runtime.exceptionThrown') {
    errors.push(JSON.stringify(event.params.exceptionDetails));
  }
  if (
    event.method === 'Network.responseReceived' &&
    event.params.response.status >= 400
  ) {
    errors.push(
      `HTTP ${event.params.response.status} ${event.params.response.url}`,
    );
  }
}
proc.kill('SIGKILL');
ws.close();
if (!loaded) {
  console.error('FAIL: window.game not initialized');
  process.exit(2);
}
if (errors.length) {
  console.error('FAIL: browser errors:');
  for (const error of errors.slice(0, 20)) console.error(' ', error);
  process.exit(3);
}
console.log('OK: launcher loaded with no browser errors');
