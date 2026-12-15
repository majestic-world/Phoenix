<script lang="ts">
  import { tick } from 'svelte';
  import Icon from './Icon.svelte';

  type Row = { title: string; detail?: string; value: string };
  type Skill = { start: number; value: string };
  let {
    call,
    online,
    draft = $bindable(),
    skills = $bindable(),
    direct,
    shortcut,
  }: {
    call: <T>(op: string, data?: unknown) => Promise<T>;
    online: boolean;
    draft?: string;
    skills?: Skill[];
    direct?: (text: string) => void;
    shortcut?: (e: KeyboardEvent) => void;
  } = $props();
  const id = $props.id();
  let field: HTMLTextAreaElement;
  let list = $state<HTMLDivElement>();
  let caret = $state(-1),
    selected = $state(0),
    rows = $state<Row[]>([]),
    message = $state('');

  function token(text: string, pos: number) {
    if (pos < 1) return;
    let start = pos;
    while (start && !/\s/.test(text[start - 1])) start--;
    const prefix = text[start];
    if (prefix !== '/' && prefix !== '@') return;
    const word = prefix === '/' ? /[\p{L}\p{N}_.:-]/u : /[^\s",;)\]}]/;
    const query = text.slice(start + 1, pos);
    for (const ch of query) if (!word.test(ch)) return;
    let end = pos;
    while (end < text.length && word.test(text[end])) end++;
    if (prefix === '/' && (text[end] === '/' || text[end] === '\\')) return;
    return { start, end, query, files: prefix === '@' };
  }
  let target = $derived(online && draft ? token(draft, caret) : undefined);
  let native = $derived(!!direct && target && !target.files);
  let title = $derived(target?.files ? 'Arquivos do projeto' : 'Comandos e skills');

  function locate() {
    caret = field.selectionStart === field.selectionEnd ? field.selectionStart : -1;
  }
  // Preserve explicit Codex selections across edits, never promote manually typed $words to skills.
  function edit(text: string) {
    const old = draft ?? '';
    if (skills?.length) {
      let left = 0;
      while (left < old.length && old[left] === text[left]) left++;
      let right = old.length;
      const delta = text.length - old.length;
      while (right > left && right + delta > left && old[right - 1] === text[right + delta - 1]) right--;
      skills = skills.flatMap(({ start, value }) => {
        if (start >= right) start += delta;
        else if (start + value.length > left) return [];
        if ((start && !/\s/.test(text[start - 1])) || /[\p{L}\p{N}_-]/u.test(text[start + value.length] ?? ''))
          return [];
        return [{ start, value }];
      });
    }
    draft = text;
  }
  $effect(() => {
    const current = target;
    selected = 0;
    rows = [];
    if (!current || native) return;
    const { files, start, query } = current;
    message = 'Buscando…';
    let stale = false;
    const timer = setTimeout(async () => {
      try {
        const result = await call<Row[]>(files ? 'mentions' : 'commands', {
          query: !files && !start && query === 'skills' ? '' : query,
          inline: start !== 0,
        });
        if (stale) return;
        rows = result;
        message = files ? 'Nenhum arquivo encontrado' : 'Nenhum comando encontrado';
      } catch (e) {
        if (!stale) message = String(e);
      }
    }, files ? 130 : 70);
    return () => {
      clearTimeout(timer);
      stale = true;
    };
  });
  async function pick(row: Row) {
    if (!target || !draft) return;
    const { start, end } = target;
    const tail = draft.slice(end);
    const text = draft.slice(0, start) + row.value + (/^\s/.test(tail) ? '' : ' ') + tail;
    const pos = start + row.value.length + 1;
    edit(text);
    if (row.value.startsWith('$')) skills = [...(skills ?? []), { start, value: row.value }];
    caret = -1;
    field.focus({ preventScroll: true });
    await tick();
    field.setSelectionRange(pos, pos);
  }
  function keydown(e: KeyboardEvent) {
    if (e.isComposing) return;
    shortcut?.(e);
    if (!target || e.defaultPrevented || e.shiftKey || e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      caret = -1;
    } else if (!native && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
      e.preventDefault();
      if (!rows.length) return;
      selected = (selected + (e.key === 'ArrowDown' ? 1 : -1) + rows.length) % rows.length;
      list?.children[selected]?.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'Tab' || e.key === 'Enter') {
      e.preventDefault();
      if (native && draft) direct?.(draft);
      else if (rows[selected]) void pick(rows[selected]);
    }
  }
</script>

{#if target}
  <div class="suggestions" onpointerdown={(e) => e.preventDefault()} role="presentation">
    {#if native}
      <button class="ghost open" onclick={() => draft && direct?.(draft)}>
        <Icon name="terminal" />Abrir comandos e skills no terminal
      </button>
    {:else}
      <small>{title}</small>
      <div class="matches" role="listbox" aria-label={title} id={id} bind:this={list}>
        {#each rows as row, i}
          <button
            class="ghost"
            id="{id}-{i}"
            role="option"
            aria-selected={selected === i}
            class:selected={selected === i}
            tabindex="-1"
            title={row.detail || row.title}
            onclick={() => pick(row)}
          >
            <span>{row.title}</span>{#if row.detail}<small>{row.detail}</small>{/if}
          </button>
        {:else}<small>{message}</small>{/each}
      </div>
    {/if}
  </div>
{/if}
<textarea
  bind:this={field}
  rows={direct ? 1 : 2}
  aria-label={direct ? 'Comando' : 'Mensagem ao agente'}
  placeholder={direct ? 'Comando…' : 'Mensagem ao agente'}
  aria-autocomplete="list"
  aria-controls={target && !native ? id : undefined}
  aria-activedescendant={rows.length ? `${id}-${selected}` : undefined}
  autocapitalize="off"
  autocorrect="off"
  spellcheck="false"
  value={draft ?? ''}
  onfocus={locate}
  onblur={() => (caret = -1)}
  onclick={locate}
  oninput={(e) => {
    edit(field.value);
    if (e instanceof InputEvent && e.isComposing) caret = -1;
    else locate();
  }}
  oncompositionend={locate}
  onkeydown={keydown}
  onkeyup={(e) => {
    if (['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(e.key)) locate();
  }}
></textarea>

<style>
  .suggestions {
    position: absolute;
    bottom: calc(100% + 5px);
    inset-inline: 0;
    z-index: 1;
    padding: 5px;
    background: var(--raised);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 4px 20px #0006;
  }
  .matches {
    max-height: min(240px, 36cqh);
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  button.ghost {
    display: flex;
    width: 100%;
    justify-content: flex-start;
    text-align: left;
    color: var(--text);
  }
  button.open {
    color: var(--green);
  }
  span {
    overflow-wrap: anywhere;
  }
  button small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex: 1;
  }
  .suggestions > small,
  .matches > small {
    display: block;
    padding: 4px 10px;
  }
</style>
