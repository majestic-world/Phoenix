import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { gitEnvironment } from './git-environment.mjs';

async function until(check, label) {
  const end = Date.now() + 10000;
  do { const result = await check(); if (result) return result; await delay(50); } while (Date.now() < end);
  assert.fail(`Not observed: ${label}`);
}

// Two terminals with the same public label must route independently, even when parked.
export async function verifyAttention(computer, executable, inspect) {
  const profile = await mkdtemp(join(tmpdir(), 'Phoenix attention '));
  const alpha = join(profile, 'Alpha'), beta = join(profile, 'Beta'), settings = join(profile, 'Phoenix IDE');
  const isolated = join(profile, 'phoenix.exe'), shim = join(profile, 'bell.cmd'), fixture = join(profile, 'bell.cjs');
  let app;
  try {
    await Promise.all([mkdir(alpha), mkdir(beta), mkdir(settings), copyFile(executable, isolated)]);
    await Promise.all([
      writeFile(fixture, [
        "const fs = require('node:fs');",
        "fs.writeFileSync('ready', 'ready');",
        'let sent = false;',
        "setInterval(() => { if (!sent && fs.existsSync('ring')) { sent = true; process.stdout.write('\\x07'); } }, 30);",
      ].join('\n')),
      writeFile(shim, '@echo off\r\nnode.exe "%PHOENIX_ATTENTION_FIXTURE%"\r\n'),
      writeFile(join(beta, 'notes.txt'), 'Beta document'),
      writeFile(join(settings, 'projects.json'), JSON.stringify({
        folders: [alpha, beta], current: alpha, inspector_mode: 'files', programs: [shim, null, null, null, null],
        claude_limits: false, codex_limits: false,
      })),
    ]);
    app = spawn(isolated, [], { cwd: alpha, env: { ...gitEnvironment(profile), PHOENIX_ATTENTION_FIXTURE: fixture }, stdio: 'ignore' });
    const win = await until(async () => {
      const found = (await computer.windows({ title: 'Phoenix IDE' })).find(window => window.pid === app.pid);
      return found && computer.window(found.id);
    }, 'isolated Phoenix');
    const find = async (title, role) => (await win.find({ title, role })).find(el => el.title === title);
    const click = async (title, role = 'button') => (await until(() => find(title, role), title)).click();
    const ready = folder => until(async () => (await readFile(join(folder, 'ready'), 'utf8').catch(() => '')) === 'ready', folder);
    const route = (id, name, folder) => `PowerShell · Terminal #${id}: Solicitação de atenção. Projeto: ${name}. ${folder}`;
    const routeAlpha = route(1, 'Alpha', alpha), routeBeta = route(2, 'Beta', beta);
    const openBell = state => click(`Notificações: ${state}`);

    await click('Abrir PowerShell'); await ready(alpha);
    await click('Projeto: Beta'); await click('Abrir: Beta');
    await click('Abrir PowerShell'); await ready(beta);
    await click('notes.txt');
    await until(async () => (await win.ax()).includes('Arquivo: notes.txt'), 'foreground document');
    await Promise.all([writeFile(join(alpha, 'ring'), ''), writeFile(join(beta, 'ring'), '')]);

    await openBell('2 sessões solicitam atenção');
    await until(() => find(routeBeta, 'menuitem'), 'Beta route');
    if (inspect) await inspect(win, 'two-pending');
    await click(routeAlpha, 'menuitem');
    await until(() => find('Sessão 1: PowerShell', 'button'), 'return to Alpha terminal');
    await openBell('1 sessão solicita atenção');
    await until(() => find(routeBeta, 'menuitem'), 'remaining Beta route');
    assert.equal(await find(routeAlpha, 'menuitem'), undefined);
    await click(routeBeta, 'menuitem');
    await until(() => find('Sessão 2: PowerShell', 'button'), 'return to Beta terminal');
    await openBell('Nenhuma sessão solicita atenção.');
    assert.equal(await find(routeBeta, 'menuitem'), undefined);
    if (inspect) await inspect(win, 'cleared');
    return 'Two same-tool sessions kept distinct; attention clicks activate the correct project and acknowledge only that session.';
  } finally {
    if (app?.pid && app.exitCode === null && app.signalCode === null) {
      const stopped = new Promise(resolve => app.once('exit', resolve));
      app.kill();
      await stopped;
    }
    await rm(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
  }
}
