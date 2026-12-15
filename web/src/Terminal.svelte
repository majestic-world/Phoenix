<script lang="ts">
  import { untrack, onDestroy } from 'svelte';
  type Run = { fg: number; bg: number; bold: boolean; underline: boolean; text: string };
  type Frame = { history: number; offset: number; rows: number; changed: [number, string, Run[]][] };
  let {
    send,
    online,
    revision,
    draft = $bindable(),
  }: {
    send: (op: string, data: unknown) => boolean;
    online: boolean;
    revision: number;
    draft?: string;
  } = $props();
  let rows = $state<Run[][]>([]),
    history = $state(0),
    offset = $state(0),
    ctrl = $state(false),
    alt = $state(false),
    error = $state('');
  let hashes: string[] = [],
    waiting = false,
    dirty = false,
    timer = 0,
    last = 0;
  let pending = $state(''),
    receipt = 0;
  const keys: Record<string, string> = {
    Escape: '\x1b',
    Tab: '\t',
    Enter: '\r',
    Backspace: '\x7f',
    ArrowUp: '\x1b[A',
    ArrowDown: '\x1b[B',
    ArrowRight: '\x1b[C',
    ArrowLeft: '\x1b[D',
    Delete: '\x1b[3~',
    Home: '\x1b[H',
    End: '\x1b[F',
    'Ctrl+C': '\x03',
  };
  function input(text: string, paste = false, enter = false) {
    if (new TextEncoder().encode(text).length > 65536) {
      error = 'Cole até 64 KiB por vez.';
      return;
    }
    if (!online || !send('input', { text, paste, enter, receipt: enter ? ++receipt : 0 }))
      error = 'Sem conexão. Entrada não enviada.';
    else if (enter) {
      pending = text;
      error = '';
    }
    if (offset) scroll(0);
  }
  function press(key: string, c = ctrl, a = alt, shift = false) {
    let value = shift && key === 'Tab' ? '\x1b[Z' : (keys[key] ?? key);
    if ((c || a || shift) && /^(Arrow(Up|Down|Left|Right)|Home|End)$/.test(key)) {
      const modifier = 1 + Number(shift) + 2 * Number(a) + 4 * Number(c);
      value = '\x1b[1;' + modifier + value.slice(-1);
      a = false;
    }
    if (c && key.length === 1) value = String.fromCharCode(key.toUpperCase().charCodeAt(0) & 31);
    input((a ? '\x1b' : '') + value);
    ctrl = alt = false;
  }
  function keyboard(e: KeyboardEvent) {
    if (
      e.metaKey ||
      e.isComposing ||
      (e.ctrlKey && e.key === 'v') ||
      (e.ctrlKey && e.key === 'c' && window.getSelection()?.toString())
    )
      return;
    if (keys[e.key] || e.key.length === 1) {
      e.preventDefault();
      press(e.key, e.ctrlKey || ctrl, e.altKey || alt, e.shiftKey);
    }
  }
  function paste(e: ClipboardEvent) {
    e.preventDefault();
    const text = e.clipboardData?.getData('text/plain');
    if (text) draft = text;
  }
  function scroll(n: number) {
    offset = Math.max(0, Math.min(history, n));
    schedule();
  }
  function schedule() {
    dirty = true;
    if (timer || waiting || !online) return;
    timer = window.setTimeout(
      () => {
        timer = 0;
        last = performance.now();
        dirty = false;
        waiting = send('frame', { offset, hashes });
      },
      Math.max(0, 34 - performance.now() + last),
    );
  }
  $effect(() => {
    revision;
    if (online)
      untrack(() => {
        if (!offset || !rows.length) schedule();
      });
    else {
      waiting = false;
      clearTimeout(timer);
      timer = 0;
      if (pending) {
        error = 'Entrega não confirmada. Confira o terminal.';
        pending = '';
      }
    }
  });
  onDestroy(() => clearTimeout(timer));
  export function receive(e: { op: string; data: Frame & { receipt: number }; error?: string }) {
    if (e.error) {
      error = e.error;
      if (e.op === 'input') pending = '';
      else waiting = false;
      return;
    }
    if (e.op === 'input') {
      if (e.data.receipt === receipt && pending) {
        if (draft === pending) draft = '';
        pending = '';
      }
      return;
    }
    waiting = false;
    const frame = e.data;
    history = frame.history;
    if (!dirty) offset = frame.offset;
    rows.length = hashes.length = frame.rows;
    for (const [y, hash, runs] of frame.changed) {
      rows[y] = runs;
      hashes[y] = hash;
    }
    if (dirty) schedule();
  }
  const color = (value: number) => '#' + value.toString(16).padStart(6, '0');
</script>

{#if history}<div>
    <button onclick={() => scroll(offset + rows.length)}>Histórico ↑</button><button
      onclick={() => scroll(offset - rows.length)}>↓</button
    ><button onclick={() => scroll(0)}>Ao vivo</button>
    {offset}
  </div>{/if}
<div class="terminal" role="textbox" aria-label="Terminal" tabindex="0" onkeydown={keyboard} onpaste={paste}>
  {#each rows as row}<div>
      {#each row || [] as r}<span
          style:color={color(r.fg)}
          style:background-color={color(r.bg)}
          style:font-weight={r.bold ? 'bold' : 'normal'}
          style:text-decoration={r.underline ? 'underline' : 'none'}>{r.text}</span
        >{/each}
    </div>{/each}
</div>
{#if error}<p class="error">{error}</p>{/if}
<div class="keys">
  <button class:selected={ctrl} onclick={() => (ctrl = !ctrl)}>Ctrl</button><button
    class:selected={alt}
    onclick={() => (alt = !alt)}>Alt</button
  >
  {#each Object.entries( { Escape: 'Esc', Tab: 'Tab', 'Ctrl+C': 'Ctrl+C', ArrowLeft: '←', ArrowUp: '↑', ArrowDown: '↓', ArrowRight: '→', Enter: 'Enter', Backspace: '⌫' } ) as [key, label]}<button
      disabled={!online}
      onclick={() => press(key)}>{label}</button
    >{/each}
</div>
<div class="toolbar">
  <textarea
    aria-label="Comando"
    placeholder="Digite ou cole um comando"
    bind:value={draft}
    onkeydown={(e) => {
      if ((ctrl || alt) && e.key.length === 1) {
        e.preventDefault();
        press(e.key);
      }
    }}
  ></textarea><button
    class="primary"
    disabled={!online || !draft || !!pending}
    onclick={() => {
      if (draft && (!/[\n\r]/.test(draft) || confirm('Enviar várias linhas ao terminal?')))
        input(draft, true, true);
    }}>Enviar</button
  >
</div>

<style>
  .terminal {
    flex: 1;
    overflow: auto;
    white-space: pre;
    font:
      14px/1.3 JetBrains,
      monospace;
    font-variant-ligatures: none;
    min-height: 0;
    padding: 6px;
  }
  .keys {
    display: flex;
    gap: 4px;
    overflow: auto;
    flex: none;
    padding: 4px;
  }
  .keys button {
    white-space: nowrap;
  }
  textarea {
    flex: 1;
    min-width: 0;
  }
</style>
