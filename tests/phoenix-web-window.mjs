import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { copyFile, mkdir, mkdtemp, open, readFile, rm, symlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { setTimeout as pause } from 'node:timers/promises';
import { gitEnvironment } from './git-environment.mjs';
import { verifyTerminalScrollback } from './terminal-scrollback.mjs';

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
    other = join(root, 'web-other'),
    exe = join(root, 'phoenix.exe');
  const trace = join(root, 'wire.jsonl'),
    agent = join(root, 'agent.cmd'),
    terminal = join(root, 'terminal.cmd');
  await Promise.all([mkdir(profile), mkdir(project), mkdir(other), copyFile(executable, exe)]);
  await writeFile(agent, '@echo off\r\nnode "' + resolve('tests/fixtures/chat-acp.mjs') + '" %*\r\n');
  await writeFile(terminal, '@echo off\r\nnode "' + join(root, 'bell.cjs') + '"\r\n');
  await writeFile(join(root, 'bell.cjs'), `
    const fs = require('node:fs');
    let next = 1, seeded = false;
    process.stdin.setRawMode(true);
    let typed = '';
    process.stdin.on('data', chunk => {
      typed += chunk;
      console.log('Entrada: ' + JSON.stringify(typed));
    });
    console.log('Terminal pronto');
    process.stdout.on('resize', () => {
      console.log('Grade: ' + process.stdout.columns + 'x' + process.stdout.rows);
    });
    setInterval(() => {
      if (fs.existsSync('../ring' + next)) console.log('\\x07Aviso ' + next++);
      if (!seeded && fs.existsSync('../scrollback')) {
        seeded = true;
        console.log(Array.from({ length: 900 }, (_, i) => 'historico-' + i).join('\\n'));
      }
    }, 30);
  `);
  await writeFile(join(project, 'leitura.txt'), 'versão salva');
  await writeFile(join(project, 'uma nota.txt'), 'nota');
  await writeFile(
    join(profile, 'projects.json'),
    JSON.stringify({
      folders: [project, other],
      current: project,
      programs: [terminal, join(root, 'missing.exe'), null, agent],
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
    await desktop('Preferências');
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
    await desktop('Fechar preferências');
    await see('web-example');
    await tab.waitFor('.project button .branch');
    await tab.click('.project button .branch');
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
    assert.ok(!(await tab.text()).includes('Resultado do exemplo.'));
    await click('Ler sample.txt');
    await see('Resultado do exemplo.');
    assert.ok(!(await tab.text()).includes('Atividade concluída'));
    assert.equal((await tab.text()).split('Revisar a entrada').length, 2);
    const chat = 'textarea[aria-label="Mensagem ao agente"]';
    await tab.fill(chat, 'ver /rev');
    await tab.waitFor('[role="option"]');
    await tab.press('Tab', { selector: chat });
    assert.equal(await tab.value(chat), 'ver skill://revisar ');
    await tab.fill(chat, '/rev');
    await tab.waitFor('[role="option"]');
    await tab.click('[role="option"]');
    assert.equal(await tab.value(chat), '/skill:revisar ');
    await tab.type(chat, '@uma');
    await tab.waitFor('[role="option"]');
    await tab.press('Enter', { selector: chat });
    const prompt = '/skill:revisar @"uma nota.txt" ';
    assert.equal(await tab.value(chat), prompt);

    await click('Nova sessão');
    await tab.select('form select', 'PowerShell');
    await click('Criar aba');
    await see('Terminal pronto');
    const command = 'textarea[aria-label="Comando"]';
    await tab.fill(command, 'ler @leitu');
    await tab.waitFor('[role="option"]');
    await tab.click('[role="option"]');
    assert.equal(await tab.value(command), 'ler @leitura.txt ');
    await tab.fill(command, '/');
    await click('Abrir comandos e skills no terminal');
    await see('Entrada: "/"');
    for (const key of 'rev') await tab.press(key);
    await see('Entrada: "/rev"');
    await tab.click('button[title="Voltar ao rascunho"]');
    await tab.click('button[aria-label="Mencionar arquivo"]');
    await see('Entrada: "/rev@"');
    await tab.click('button[title="Voltar ao rascunho"]');
    await click('Tab');
    await see('Entrada: "/rev@\\t"');
    assert.equal(await tab.value(command), '');
    await tab.click('.dock .compose .primary');
    await see('Entrada: "/rev@\\t\\r"');
    await tab.fill(command, 'outro');
    await tab.click('.dock .compose .primary');
    await see('Entrada: "/rev@\\t\\routro\\r"');
    await click('Oh My Pi');
    await tab.waitFor(chat);
    assert.equal(await tab.value(chat), prompt);
    await tab.click('.compose .primary');
    await until(async () => (await readFile(trace, 'utf8')).split('\n').some((line) => {
      if (!line) return false;
      const frame = JSON.parse(line);
      return frame.method === 'session/prompt' && frame.params.prompt.some((p) => p.text === prompt);
    }));
    await click('PowerShell');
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
    await see('leitura.txt');
    assert.ok(!(await tab.text()).includes('junction'));
    await click('leitura.txt');
    await see('versão salva');
    const writer = await open(join(project, 'leitura.txt'), 'r+');
    try {
      await tab.click('.rail button[aria-label="Git"]');
      await see('Worktree inteira');
      await see('leitura.txt');
      assert.ok(!(await tab.text()).includes('outside.txt'));
      await click('leitura.txt');
      await see('+versão salva');
    } finally {
      await writer.close();
    }
    await tab.click('.rail button[aria-label="Git"]');
    await desktop('Sessão 2: PowerShell');
    const viewport = (width, height) =>
      tab.run(({ page }, width, height) => page.setViewport({ width, height }), { args: [width, height] });
    const geometry = () => tab.evaluate(() => {
      const grid = document.querySelector('.terminal .grid');
      if (!grid) return;
      const box = grid.closest('.terminal');
      return {
        cols: Number(grid.style.getPropertyValue('--cols')),
        rows: grid.children.length,
        mobile: grid.classList.contains('mobile'),
        fits: box.scrollWidth === box.clientWidth && box.clientHeight - grid.offsetHeight < 20
          && grid.offsetHeight <= box.clientHeight,
      };
    });
    const local = await until(async () => {
      const g = await geometry();
      return g && (await tab.text()).includes(`Grade: ${g.cols}x${g.rows}`) && g;
    });
    await viewport(390, 844);
    const phone = await until(async () => {
      const g = await geometry();
      return g?.mobile && g.fits && g.cols < local.cols && g;
    });
    await see(`Grade: ${phone.cols}x${phone.rows}`);
    await writeFile(join(root, 'scrollback'), '');
    await see('historico-899');
    await verifyTerminalScrollback(tab);
    await viewport(390, 460);
    await until(async () => {
      const g = await geometry();
      return g?.mobile && g.fits && g.cols === phone.cols && g.rows < phone.rows;
    });
    await desktop('Restaurar desktop');
    await until(async () => {
      const g = await geometry();
      return g && !g.mobile && g.cols === local.cols && g.rows === local.rows;
    });
    await viewport(390, 844);
    await tab.click('button[aria-label="Ajustar terminal ao celular"]');
    await until(async () => (await geometry())?.mobile);
    await tab.click('nav button:first-child');
    await until(async () => !(await win.ax()).includes('Restaurar desktop'));
    await viewport(1280, 800);

    await click('web-other');
    await click('Nova sessão');
    await tab.fill('form textarea', 'Manter o rascunho');
    const row = await until(async () => (await win.find({ title: 'Abrir: web-other' }))[0]);
    await row.click({ button: 'right' });
    await desktop('Remover da lista');
    await see('O projeto foi removido');
    assert.equal(await tab.count('form.new'), 0);
    await tab.click('.project button');
    await tab.click('button[aria-label="Nova sessão"]');
    await tab.waitFor('form textarea');
    assert.equal(await tab.value('form textarea'), 'Manter o rascunho');
    await tab.select('form select', 'Codex');
    await click('Criar aba');
    await see('Mensagem inicial não enviada');
    assert.equal(await tab.value(chat), 'Manter o rascunho');

    await tab.click('button[aria-label="Nova sessão"]');
    await tab.select('form select', 'Oh My Pi');
    await tab.fill('form textarea', 'Recusar a mensagem inicial');
    await click('Criar aba');
    await see('Envio recusado');
    assert.equal(await tab.value(chat), 'Recusar a mensagem inicial');
    await tab.reload();
    await see('Envio recusado');
    assert.equal(await tab.value(chat), 'Recusar a mensagem inicial');

    await tab.fill(chat, 'Transmitir até interrupção');
    await tab.run(({ page }) => page.emulateNetworkConditions({ latency: 120, download: 1000000, upload: 1000000 }));
    try {
      await tab.click('.compose .primary');
      await see('atividade atividade');
      await until(() => tab.isEnabled('.composer button.stop'));
      await tab.fill(chat, 'Não enviar após interrupção');
      await until(() => tab.isEnabled('.compose .primary'));
      await click('Enviar após este turno');
      await see('Reservada: Não enviar após interrupção');
      await writeFile(trace + '.interrupt', '');
      await see('Reserva cancelada');
      assert.ok(!(await tab.text()).includes('Reservada:'));
    } finally {
      await tab.run(({ page }) => page.emulateNetworkConditions(null));
    }
    await tab.fill(chat, 'Começar outro turno');
    await tab.click('.compose .primary');
    await see('Recusar teste');
    await click('Recusar teste');
    await see('Resposta do agente local');
    await see('Disponível');
    assert.ok(!(await readFile(trace, 'utf8')).includes('Não enviar após interrupção'));

    await desktop('Preferências');
    await desktop('Acesso remoto');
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
      projectRemoval: true,
      initialDraftRecovery: true,
      streamingControls: true,
      interruptedReservation: true,
      foldedHistory: true,
      attention: true,
      git: true,
      chat: true,
      completions: true,
      directInput: true,
      mobileResize: true,
      terminalScrollback: true,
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
