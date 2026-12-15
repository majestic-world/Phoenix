import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { copyFile, mkdir, mkdtemp, open, rm, symlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { setTimeout as pause } from 'node:timers/promises';
import { gitEnvironment } from './git-environment.mjs';

async function until(fn) {
  const end = Date.now() + 12000;
  while (Date.now() < end) {
    const value = await fn();
    if (value) return value;
    await pause(80);
  }
  throw Error('Expected control or content not found');
}

// Use a disposable browser tab. Only the test profile is authorized, and only over loopback.
export async function verifyPhoenixWeb(computer, tab, executable) {
  const root = await mkdtemp(join(tmpdir(), 'phoenix-web-test-'));
  const profile = join(root, 'Phoenix IDE'),
    project = join(root, 'web-example'),
    exe = join(root, 'phoenix.exe');
  const trace = join(root, 'wire.jsonl'),
    agent = join(root, 'agent.cmd'),
    terminal = join(root, 'terminal.cmd');
  await Promise.all([mkdir(profile), mkdir(project), copyFile(executable, exe)]);
  await writeFile(agent, '@echo off\r\nnode "' + resolve('tests/fixtures/chat-acp.mjs') + '" %*\r\n');
  await writeFile(terminal, '@echo off\r\nnode "' + join(root, 'bell.cjs') + '"\r\n');
  await writeFile(join(root, 'bell.cjs'), `
    const fs = require('node:fs');
    let next = 1;
    console.log('Terminal pronto');
    setInterval(() => {
      if (fs.existsSync('../ring' + next)) console.log('\\x07Aviso ' + next++);
    }, 30);
  `);
  await writeFile(join(project, 'leitura.txt'), 'versão salva');
  await writeFile(
    join(profile, 'projects.json'),
    JSON.stringify({
      folders: [project],
      current: project,
      programs: [terminal, null, null, agent],
      codex_limits: false,
      claude_limits: false,
    }),
  );
  const env = gitEnvironment(root);
  const git = execFileSync('where.exe', ['git.exe'], { encoding: 'utf8' }).split(/\r?\n/)[0];
  execFileSync(git, ['init', '-q', '-b', 'main'], { cwd: project, env });
  const outside = join(root, 'elsewhere');
  await mkdir(outside);
  await writeFile(join(outside, 'outside.txt'), 'outside the selected project');
  await symlink(outside, join(project, 'junction'), 'junction');
  for (const key of Object.keys(env)) if (/^(path|programfiles)$/i.test(key)) delete env[key];
  Object.assign(env, {
    PHOENIX_WEB_LOCAL_ONLY: '1',
    PATH: [
      dirname(git),
      dirname(execFileSync('node', ['-p', 'process.execPath'], { encoding: 'utf8' }).trim()),
      join(process.env.SystemRoot, 'System32'),
      join(process.env.SystemRoot, 'System32/WindowsPowerShell/v1.0'),
    ].join(';'),
    PHOENIX_CHAT_TRACE: trace,
    PHOENIX_CHAT_ANSWER: 'Resposta do agente local',
  });
  const child = spawn(exe, [], { cwd: project, env, stdio: 'ignore' });
  const exited = new Promise((r) => child.once('exit', r));
  try {
    const win = await until(async () => {
      const found = (await computer.windows({ title: 'Phoenix IDE' })).find((w) => w.pid === child.pid);
      if (found) return computer.window(found.id);
    });
    const desktop = async (name) =>
      (await until(async () => (await win.find({ title: name })).find((e) => e.title === name))).click();
    const see = (text) => until(async () => (await tab.text()).includes(text));
    const click = async (name) => {
      await see(name);
      await tab.click('text/' + name);
    };
    await win.press('ctrl+,');
    await desktop('Acesso remoto');
    await desktop('Ativar Phoenix Web');
    const url = await until(async () => (await win.ax()).match(/http:\/\/127\.0\.0\.1:\d+/)?.[0]);
    for (const [origin, status] of [
      [url, 401],
      ['https://example.org', 403],
    ]) {
      assert.equal(
        (await fetch(url + '/api/v1/status', { method: 'POST', headers: { origin } })).status,
        status,
      );
    }
    await tab.goto(url);
    await click('Solicitar acesso');
    const code = await until(async () => (await tab.text()).match(/[A-F0-9]{8}/)?.[0]);
    await until(async () => (await win.ax()).includes(code));
    await desktop('Autorizar dispositivo');
    await see('web-example');
    await click('Nova sessão');
    await tab.select('form select', 'Oh My Pi');
    await tab.fill('form textarea', 'Revisar a entrada');
    await click('Criar aba');
    await see('sample.txt');
    await writeFile(trace + '.tool', '');
    await see('A leitura começou.');
    await writeFile(trace + '.partial', '');
    await see('Resposta necessária');
    await click('Nova sessão');
    await click('Resposta necessária');
    await see('Recusar teste');
    assert.ok((await tab.text()).includes('Resposta necessária'));
    await click('Recusar teste');
    await see('Resposta do agente local');
    await until(async () => !(await tab.text()).includes('Resposta necessária'));
    await tab.reload();
    await see('Resposta do agente local');
    assert.ok(!(await tab.text()).includes('Atividade concluída'));
    assert.equal((await tab.text()).split('Revisar a entrada').length, 2);

    await click('Nova sessão');
    await tab.select('form select', 'PowerShell');
    await click('Criar aba');
    await see('Terminal pronto');
    for (const n of [1, 2]) {
      await click('Oh My Pi');
      await see('Resposta do agente local');
      assert.ok(!(await tab.text()).includes('Solicitação de atenção'));
      await writeFile(join(root, 'ring' + n), '');
      await click('Solicitação de atenção');
      await see('Aviso ' + n);
      assert.ok(!(await tab.text()).includes('Solicitação de atenção'));
      if (n === 1) {
        await click('Oh My Pi');
        await tab.reload();
        await see('Resposta do agente local');
      }
    }
    await click('Arquivos');
    await see('leitura.txt');
    assert.ok(!(await tab.text()).includes('junction'));
    await click('leitura.txt');
    await see('versão salva');
    const writer = await open(join(project, 'leitura.txt'), 'r+');
    try {
      await click('Git');
      await see('Worktree inteira');
      await see('leitura.txt');
      assert.ok(!(await tab.text()).includes('outside.txt'));
      await click('leitura.txt');
      await see('+versão salva');
    } finally {
      await writer.close();
    }
    await desktop('Revogar');
    await see('Solicitar acesso');
    assert.ok(!(await tab.text()).includes('versão salva'));
    await desktop('Desativar Phoenix Web');
    await until(async () => {
      try {
        await fetch(url);
        return false;
      } catch {
        return true;
      }
    });
    return {
      authorization: true,
      attention: true,
      git: true,
      chat: true,
      reconnection: true,
      file: true,
      revocation: true,
      shutdown: true,
    };
  } finally {
    child.kill();
    await exited;
    await rm(root, { recursive: true, force: true, maxRetries: 5 });
  }
}
