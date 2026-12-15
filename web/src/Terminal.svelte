<script lang="ts">
  import { untrack, onDestroy } from 'svelte';
  import Icon from './Icon.svelte';
  type Run = { fg: number; bg: number; bold: boolean; underline: boolean; text: string };
  type Frame = {
    history: number;
    offset: number;
    columns: number;
    rows: number;
    changed: [number, string, Run[]][];
  };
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
    columns = $state(0),
    keyboardOpen = $state(matchMedia('(pointer: coarse), (max-width: 740px)').matches),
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
  const keys = new Set([
    'Escape',
    'Tab',
    'Enter',
    'Backspace',
    'ArrowUp',
    'ArrowDown',
    'ArrowRight',
    'ArrowLeft',
    'Delete',
    'Insert',
    'Home',
    'End',
    'PageUp',
    'PageDown',
  ]);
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
    if (key === 'Ctrl+C') {
      key = 'c';
      c = true;
      a = false;
    }
    if (key.length === 1 && !c && !a) input(key);
    else {
      const physical = key === ' ' ? 'space' : key.replace(/^Arrow/, '').toLowerCase();
      if (!online || !send('input', { key: physical, ctrl: c, alt: a, shift }))
        error = 'Sem conexão. Entrada não enviada.';
      if (offset) scroll(0);
    }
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
    if (keys.has(e.key) || /^F([1-9]|1[0-9]|2[0-4])$/.test(e.key) || e.key.length === 1) {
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
    columns = frame.columns;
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

<div class="terminal" role="textbox" aria-label="Terminal" tabindex="0" onkeydown={keyboard} onpaste={paste}>
  {#if columns && rows.length}
    <div class="grid" style:--cols={columns} style:--rows={rows.length}>
      {#each rows as row}<div>
          {#each row || [] as r}<span
              style:color={color(r.fg)}
              style:background-color={color(r.bg)}
              style:font-weight={r.bold ? 'bold' : 'normal'}
              style:text-decoration={r.underline ? 'underline' : 'none'}>{r.text}</span
            >{/each}
        </div>{/each}
    </div>
  {/if}
</div>
{#if error}<p class="error">{error}</p>{/if}
<div class="controls">
  <button
    class="ghost icon"
    aria-label="Teclas auxiliares"
    title="Teclas auxiliares"
    aria-expanded={keyboardOpen}
    class:selected={keyboardOpen}
    onclick={() => {
      keyboardOpen = !keyboardOpen;
      ctrl = alt = false;
    }}><Icon name="keyboard" size={18} /></button
  >
  {#if history}
    <button class="ghost" disabled={offset === history} onclick={() => scroll(offset + rows.length)}>
      <Icon name="history" size={14} />Histórico <Icon name="up" size={13} />
    </button>
    <button
      class="ghost icon"
      aria-label="Avançar no histórico"
      disabled={!offset}
      onclick={() => scroll(offset - rows.length)}><Icon name="down" size={13} /></button
    >
    <button class="ghost" class:live={!offset} onclick={() => scroll(0)}>
      {#if offset}<small>−{offset}</small>{:else}<Icon name="activity" size={14} />{/if}Ao vivo
    </button>
  {/if}
</div>
{#if keyboardOpen}
  <div class="keys">
    <button aria-pressed={ctrl} class:selected={ctrl} onclick={() => (ctrl = !ctrl)}>Ctrl</button><button
      aria-pressed={alt}
      class:selected={alt}
      onclick={() => (alt = !alt)}>Alt</button
    >
    {#each Object.entries( { Escape: 'Esc', Tab: 'Tab', 'Ctrl+C': 'Ctrl+C', ArrowLeft: '←', ArrowUp: '↑', ArrowDown: '↓', ArrowRight: '→', Enter: 'Enter', Backspace: '⌫' } ) as [key, label]}<button
        disabled={!online}
        onclick={() => press(key)}>{label}</button
      >{/each}
  </div>
{/if}
<div class="compose">
  <Icon name="terminal" />
  <textarea
    rows="1"
    aria-label="Comando"
    placeholder="Comando…"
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
    }}><Icon name="send" size={15} />Enviar</button
  >
</div>

<style>
  .terminal {
    flex: 1;
    min-height: 0;
    padding: 10px 12px;
    overflow: auto;
    container-type: size;
    overscroll-behavior: contain;
  }
  /* Fit the host grid locally. Small screens pan instead of shrinking text indefinitely. */
  .grid {
    width: max-content;
    white-space: pre;
    font: 14px/1.28 var(--mono);
    font-size: clamp(12px, min(166cqw / var(--cols), 78cqh / var(--rows)), 19px);
    font-variant-ligatures: none;
  }
  .grid > div {
    height: 1.28em;
  }
  .controls,
  .keys {
    display: flex;
    flex: none;
    gap: 4px;
    overflow-x: auto;
    padding: 0 12px 6px;
  }
  .controls button,
  .keys button {
    white-space: nowrap;
    flex: none;
    font-size: 12px;
  }
  .controls button {
    padding: 4px;
  }
  .controls .live {
    color: var(--green);
  }
  .keys button {
    font-family: var(--mono);
    padding-inline: 9px;
  }
  .keys button.selected {
    background: var(--accent);
    color: var(--panel);
  }
  .compose {
    margin: 0 12px 10px;
  }
  .compose > :global(svg) {
    align-self: center;
    margin-left: 4px;
    color: var(--muted);
  }
  .compose textarea {
    font-family: var(--mono);
  }
  @media (max-width: 740px) {
    .terminal {
      padding: 6px;
    }
    .controls,
    .keys {
      padding-inline: 6px;
    }
    .compose {
      margin: 0 6px 6px;
    }
  }
  @media (max-height: 500px) {
    .controls,
    .keys {
      padding-bottom: 2px;
    }
    .controls button,
    .keys button {
      min-height: 30px;
      height: 30px;
      padding-block: 2px;
    }
    .compose {
      margin-bottom: 3px;
    }
  }
</style>
