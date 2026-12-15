<script lang="ts">
  import { flushSync, untrack, onDestroy } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import Icon from './Icon.svelte';
  import PromptInput from './PromptInput.svelte';
  type Run = { fg: number; bg: number; bold: boolean; underline: boolean; text: string };
  type Frame = {
    history: number;
    offset: number;
    columns: number;
    rows: number;
    cursorRow: number;
    fitted: boolean;
    changed: [number, string, Run[]][];
  };
  let {
    send,
    call,
    online,
    revision,
    draft = $bindable(),
  }: {
    send: (op: string, data: unknown) => boolean;
    call: <T>(op: string, data?: unknown) => Promise<T>;
    online: boolean;
    revision: number;
    draft?: string;
  } = $props();
  let rows = $state<Run[][]>([]),
    columns = $state(0),
    fit = $state(sessionStorage.getItem('terminalFit') === 'width'),
    cursorRow = $state(0),
    viewportHeight = $state(0),
    gridHeight = $state(0),
    keyboardOpen = $state(matchMedia('(pointer: coarse), (max-width: 740px)').matches),
    history = $state(0),
    offset = $state(0),
    ctrl = $state(false),
    alt = $state(false),
    error = $state('');
  let viewport: HTMLDivElement;
  let live = $state(false);
  let keyboardField = $state<HTMLTextAreaElement>();
  const phone = new MediaQuery('(max-width: 740px), (pointer: coarse) and (max-height: 740px)');
  let fitted = $state(false);
  let autoFit = $derived(phone.current && fitted);
  let fitMode: 'open' | 'follow' = 'open';
  let desired = $state.raw<{ columns: number; rows: number }>();
  function resize(mode: 'open' | 'follow' | 'take' | 'release') {
    if (!online || !send('resize', { mode, ...desired })) return;
    fitMode = 'follow';
  }
  $effect(() => {
    if (!online) {
      fitMode = 'open';
      desired = undefined;
      fitted = false;
      return;
    }
    if (!phone.current) {
      if (fitMode === 'follow') resize('release');
      fitMode = 'open';
      return;
    }
    let timer = 0;
    // The content box excludes the input, keyboard, safe areas and terminal padding.
    // Measure independently of the incoming grid, so repainting cannot drive a resize loop.
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      clearTimeout(timer);
      if (width < 180 || height < 1) return;
      const columns = Math.min(240, Math.floor(width / 9));
      const rows = Math.max(4, Math.min(120, Math.floor(height / 20)));
      timer = window.setTimeout(() => {
        if (fitMode === 'follow' && desired?.columns === columns && desired.rows === rows) return;
        desired = { columns, rows };
        resize(fitMode);
      }, 100);
    });
    observer.observe(viewport);
    return () => {
      clearTimeout(timer);
      observer.disconnect();
    };
  });

  // Follow vertical cursor moves, not every repaint or manual scroll.
  $effect(() => {
    if (offset || !rows.length || !viewportHeight || gridHeight <= viewportHeight) return;
    const line = gridHeight / rows.length;
    const top = cursorRow * line;
    if (top < viewport.scrollTop) viewport.scrollTop = top;
    else if (top + line > viewport.scrollTop + viewportHeight)
      viewport.scrollTop = top + line - viewportHeight;
  });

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
  function input(text: string, paste = false, enter = false, track = enter) {
    if (new TextEncoder().encode(text).length > 65536) {
      error = 'Cole até 64 KiB por vez.';
      return;
    }
    if (!online || !send('input', { text, paste, enter, receipt: track ? ++receipt : 0 })) {
      error = 'Sem conexão. Entrada não enviada.';
      return false;
    }
    if (track) pending = text;
    error = '';
    if (offset) scroll(0);
    else stopTouchScroll();
    return true;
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
      else stopTouchScroll();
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
  // A terminal agent owns its completion menu. Forward the prefix as typing, never as a
  // bracketed paste or a submitted command. Only switch after an explicit user action.
  function direct(text: string) {
    if (pending || !online) return;
    if (/[\x00-\x1f\x7f]/.test(text)) {
      error = 'Use uma única linha sem caracteres de controle para digitar direto.';
      return;
    }
    if (text && !input(text, false, false, text === draft)) return;
    flushSync(() => {
      live = true;
      keyboardOpen = true;
      ctrl = alt = false;
    });
    keyboardField?.focus({ preventScroll: true });
  }
  function typeDirect(field: HTMLTextAreaElement) {
    const text = field.value;
    field.value = '';
    if (text && !/[\r\n]/.test(text)) {
      if ((ctrl || alt) && text.length === 1) press(text);
      else input(text);
    }
  }
  function beforeDirect(event: InputEvent) {
    if (event.isComposing) return;
    if (event.inputType === 'deleteContentBackward') {
      event.preventDefault();
      press('Backspace');
    } else if (event.inputType === 'insertLineBreak' || event.inputType === 'insertParagraph') {
      event.preventDefault();
      press('Enter');
    }
  }
  function paste(e: ClipboardEvent) {
    e.preventDefault();
    const text = e.clipboardData?.getData('text/plain');
    if (text && !pending) {
      live = false;
      draft = text;
    }
  }
  function scroll(n: number) {
    stopTouchScroll();
    setOffset(n);
  }
  function setOffset(n: number) {
    const next = Math.max(0, Math.min(history, n));
    if (next === offset) return;
    offset = next;
    schedule();
  }
  const historyDragGain = 2;
  const coastDuration = 240;
  let coastFrame = 0;
  let swipe: {
    id: number; x: number; y: number; time: number;
    vertical: boolean; velocity: number; remainder: number;
  } | undefined;
  function stopTouchScroll() {
    swipe = undefined;
    cancelAnimationFrame(coastFrame);
    coastFrame = 0;
  }
  function startSwipe(e: PointerEvent) {
    if (e.pointerType !== 'touch') return;
    stopTouchScroll();
    if (e.isPrimary && online && history && gridHeight) {
      // Incoming frames can remove the span that would implicitly capture the touch.
      viewport.setPointerCapture(e.pointerId);
      swipe = {
        id: e.pointerId, x: e.clientX, y: e.clientY, time: e.timeStamp,
        vertical: false, velocity: 0, remainder: 0,
      };
    }
  }
  function panTouch(dy: number, motion: { remainder: number }) {
    if (!rows.length || !gridHeight) return false;
    // Pan the visible grid 1:1 before applying gain to the server's scrollback.
    if (gridHeight > viewportHeight) {
      const top = viewport.scrollTop;
      viewport.scrollTop = top - dy;
      dy -= top - viewport.scrollTop;
    }
    if (!dy) return true;
    const lineHeight = gridHeight / rows.length;
    const distance = motion.remainder + dy * historyDragGain;
    const lines = Math.trunc(distance / lineHeight);
    motion.remainder = distance % lineHeight;
    if (lines) setOffset(offset + lines);
    const canContinue = dy > 0 ? offset < history : offset > 0;
    if (!canContinue) motion.remainder = 0;
    return canContinue;
  }
  function moveSwipe(e: PointerEvent) {
    if (swipe?.id !== e.pointerId) return;
    const dy = e.clientY - swipe.y;
    if (!swipe.vertical) {
      const dx = Math.abs(e.clientX - swipe.x);
      if (Math.max(dx, Math.abs(dy)) < 8) return;
      if (dx >= Math.abs(dy)) {
        swipe = undefined;
        return;
      }
      swipe.vertical = true;
    }
    const speed = dy / Math.max(8, e.timeStamp - swipe.time);
    swipe.velocity = Math.max(-2, Math.min(2, speed));
    swipe.time = e.timeStamp;
    swipe.y = e.clientY;
    panTouch(dy, swipe);
  }
  function endSwipe(e: PointerEvent) {
    const motion = swipe;
    if (motion?.id !== e.pointerId) return;
    swipe = undefined;
    const { velocity } = motion;
    if (
      e.type !== 'pointerup' || e.timeStamp - motion.time > 80 || Math.abs(velocity) < 0.25 ||
      matchMedia('(prefers-reduced-motion: reduce)').matches
    ) return;
    const start = performance.now();
    let traveled = 0;
    const coast = (now: number) => {
      coastFrame = 0;
      const elapsed = Math.max(0, Math.min(coastDuration, now - start));
      // Integrate linear deceleration so the distance is independent of refresh rate.
      const distance = velocity * elapsed * (1 - elapsed / (2 * coastDuration));
      const more = panTouch(distance - traveled, motion);
      traveled = distance;
      if (more && elapsed < coastDuration) coastFrame = requestAnimationFrame(coast);
    };
    coastFrame = requestAnimationFrame(coast);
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
      live = false;
      waiting = false;
      stopTouchScroll();
      clearTimeout(timer);
      timer = 0;
      if (pending) {
        error = 'Entrega não confirmada. Confira o terminal.';
        pending = '';
      }
    }
  });
  onDestroy(() => {
    clearTimeout(timer);
    stopTouchScroll();
  });
  export function receive(e: { op: string; data: Frame & { receipt: number }; error?: string }) {
    if (e.op === 'resize') {
      if (e.error) error = e.error;
      else if (offset) schedule();
      return;
    }
    if (e.error) {
      error = e.error;
      if (e.op === 'input') {
        live = false;
        pending = '';
      } else waiting = false;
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
    fitted = frame.fitted;
    columns = frame.columns;
    cursorRow = frame.cursorRow;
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

<div
  class="terminal"
  class:phone={phone.current}
  class:scrollback={online && history > 0}
  role="textbox"
  aria-label="Terminal"
  tabindex="0"
  bind:this={viewport}
  bind:clientHeight={viewportHeight}
  onkeydown={keyboard}
  onpaste={paste}
  onpointerdown={startSwipe}
  onpointermove={moveSwipe}
  onpointerup={endSwipe}
  onpointercancel={endSwipe}
  onlostpointercapture={(e) => {
    if (e.target === viewport) endSwipe(e);
  }}
>
  {#if columns && rows.length}
    <div class="grid" class:fit={fit || autoFit} class:mobile={autoFit} style:--cols={columns} bind:offsetHeight={gridHeight}>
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
<div class="dock" class:fit={fit || autoFit || !columns} style:--cols={columns}>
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
    <button
      class="ghost mode"
      class:selected={live}
      aria-pressed={live}
      disabled={!online || !!pending}
      title={live ? 'Voltar ao rascunho' : 'Enviar cada tecla diretamente ao terminal'}
      onclick={() => {
        if (live) live = false;
        else direct('');
      }}>Direto</button
    >
    {#if !live && !draft}
      <button class="ghost trigger" disabled={!online} aria-label="Comandos e skills" onclick={() => direct('/')}>/</button>
      <button class="ghost trigger" disabled={!online} aria-label="Mencionar arquivo" onclick={() => direct('@')}>@</button>
    {/if}
    {#if phone.current}
      <button
        class="ghost icon"
        class:selected={autoFit}
        disabled={!online || !desired}
        aria-label="Ajustar terminal ao celular"
        aria-pressed={autoFit}
        title={autoFit ? 'Restaurar tamanho do desktop' : 'Ajustar terminal ao celular'}
        onclick={() => resize(autoFit ? 'release' : 'take')}
      ><Icon name="phone" size={16} /></button>
    {/if}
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
    {#if !autoFit}
      <button
        class="ghost width"
        class:selected={fit}
        aria-label="Ajustar à largura"
        aria-pressed={fit}
        title={fit ? 'Voltar à fonte nativa de 15 px' : 'Ajustar à largura'}
        onclick={() => {
          fit = !fit;
          sessionStorage.setItem('terminalFit', fit ? 'width' : 'native');
        }}
      >
        <Icon name="width" size={16} /><span>{fit ? 'Voltar a 15 px' : 'Ajustar à largura'}</span>
      </button>
    {/if}
  </div>
  {#if keyboardOpen}
    <div class="keys" role="group" aria-label="Teclas auxiliares" onpointerdown={(e) => e.preventDefault()}>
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
    {#if live}
      <textarea
        bind:this={keyboardField}
        rows="1"
        aria-label="Digitação direta"
        placeholder="Digitando no terminal…"
        autocapitalize="off"
        autocorrect="off"
        spellcheck="false"
        onkeydown={(e) => {
          if (e.key.length !== 1 || e.ctrlKey || e.altKey) keyboard(e);
        }}
        onbeforeinput={beforeDirect}
        oninput={(e) => {
          if (!(e instanceof InputEvent && e.isComposing)) typeDirect(e.currentTarget);
        }}
        oncompositionend={(e) => typeDirect(e.currentTarget)}
        onpaste={paste}
      ></textarea>
    {:else}
      <PromptInput
        {call}
        {online}
        {direct}
        bind:draft
        shortcut={(e) => {
          if ((ctrl || alt) && e.key.length === 1) {
            e.preventDefault();
            press(e.key);
          }
        }}
      />
    {/if}
    <button
      class="primary"
      disabled={!online || !!pending}
      onmousedown={(e) => e.preventDefault()}
      onclick={() => {
        if (live || !draft) press('Enter', live && ctrl, live && alt);
        else if (!/[\n\r]/.test(draft) || confirm('Enviar várias linhas ao terminal?'))
          input(draft, true, true);
      }}
    >
      {#if live || !draft}Enter{:else}<Icon name="send" size={15} />Enviar{/if}
    </button>
  </div>
</div>

<style>
  .terminal {
    flex: 1;
    min-height: 0;
    padding-inline: 12px;
    margin-block: 10px;
    overflow: auto;
    scrollbar-gutter: stable both-edges;
    container-type: inline-size;
    overscroll-behavior: contain;
  }
  .terminal.scrollback {
    touch-action: pan-x pinch-zoom;
  }
  /* Match the desktop's 15 px JetBrains Mono cells and 20 px rows. */
  .grid,
  .dock {
    margin-inline: auto;
    font: 15px/20px var(--mono);
    text-rendering: geometricPrecision;
  }
  .grid {
    width: calc(var(--cols) * 1ch);
    white-space: pre;
    font-variant-ligatures: none;
    font-kerning: none;
  }
  .grid.fit {
    /* JetBrains Mono advances 0.6 em per cell. Never scale from viewport height. */
    font-size: calc(100cqw / var(--cols) / 0.6);
    line-height: 1.333333;
  }
  .terminal.phone {
    scrollbar-gutter: auto;
    scrollbar-width: none;
  }
  .grid.mobile {
    width: 100%;
    line-height: 20px;
    overflow-x: clip;
  }
  .dock {
    width: 100%;
    flex: none;
    container-type: inline-size;
  }
  .dock:not(.fit) {
    max-width: calc(var(--cols) * 1ch + 24px);
  }
  .controls,
  .compose,
  .error {
    font:
      14px/1.45 Inter,
      system-ui,
      sans-serif;
  }
  .controls .width {
    margin-left: auto;
    gap: 6px;
  }
  @container (max-width: 480px) {
    .width span {
      display: none;
    }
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
  .controls .trigger {
    font: 15px var(--mono);
    min-width: 32px;
    color: var(--text);
    background: var(--raised);
  }
  .controls .mode.selected,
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
  .compose :global(textarea) {
    font-family: var(--mono);
  }
  @media (max-width: 740px) {
    .terminal {
      padding-inline: 6px;
      margin-block: 6px;
    }
    .controls,
    .keys {
      padding-inline: 6px;
    }
    .compose {
      margin: 0 6px 6px;
    }
  }
  @container workspace (max-height: 500px) {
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
