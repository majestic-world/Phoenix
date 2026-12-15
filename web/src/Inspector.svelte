<script lang="ts">
  import { untrack } from 'svelte';
  import hljs from 'highlight.js/lib/common';
  import 'highlight.js/styles/github-dark.css';
  type Change = {
    path: string;
    previous?: string;
    side: string;
    code: string;
    added: number | null;
    deleted: number | null;
  };
  type Repo = { branch: string; files: Change[]; commits: { sha: string; subject: string }[] };
  type Preview = { text?: string; image?: string; dirty?: boolean; truncated?: boolean };
  let {
    git,
    call,
    online,
    fileRevision,
  }: {
    git: boolean;
    call: <T>(op: string, data: unknown) => Promise<T>;
    online: boolean;
    fileRevision: number;
  } = $props();
  let outdated = $state(false);
  $effect(() => {
    if (fileRevision) outdated = true;
  });
  let dir = $state(''),
    entries = $state<[boolean, string][]>([]),
    repo = $state<Repo>(),
    history = $state(false),
    sha = $state<string>();
  let preview = $state<Preview>(),
    path = $state(''),
    side = $state(''),
    split = $state(false),
    error = $state(''),
    loading = $state(false);
  let page = $state(0),
    version = 0;
  const size = 250;
  let lines = $derived(preview?.text?.split('\n') ?? []);
  let lang = $derived(path.split('.').at(-1) || '');
  let pairs = $derived.by(() => {
    const result: [string, string][] = [];
    let minus: string[] = [],
      plus: string[] = [];
    if (!git || !split) return result;
    function flush() {
      for (let i = 0; i < Math.max(minus.length, plus.length); i++)
        result.push([minus[i] || '', plus[i] || '']);
      minus = [];
      plus = [];
    }
    for (const line of lines) {
      if (line.startsWith('-')) minus.push(line);
      else if (line.startsWith('+')) plus.push(line);
      else {
        flush();
        result.push([line, line]);
      }
    }
    flush();
    return result;
  });
  let count = $derived(
    path ? (split ? pairs.length : lines.length) : git ? repo?.files.length || 0 : entries.length,
  );
  async function load(force = false) {
    outdated = false;
    const ticket = ++version;
    loading = true;
    error = '';
    preview = undefined;
    page = 0;
    try {
      const response = await call<Preview & Repo & [boolean, string][]>(
        git ? 'git' : path ? 'file' : 'directory',
        git ? { history, sha, path: path || undefined, side, force } : { path: path || dir, force },
      );
      if (ticket !== version) return;
      if (path) preview = response;
      else if (git) repo = response;
      else entries = response;
    } catch (e) {
      if (ticket === version) error = String(e);
    } finally {
      if (ticket === version) loading = false;
    }
  }
  $effect(() => {
    if (online) untrack(() => void load());
  });
  function open(file: string, category = '') {
    path = file;
    side = category;
    void load();
  }
  function back() {
    if (path) {
      path = '';
      side = '';
    } else if (git) sha = undefined;
    else dir = dir.split('/').slice(0, -1).join('/');
    void load();
  }
</script>

<div class="inspect">
  <div class="actions">
    {#if path || dir || sha}<button onclick={back}>‹ Voltar</button>{/if}<button
      onclick={() => load(true)}
      disabled={!online || loading}>Atualizar</button
    >
    {#if path}<button onclick={() => navigator.clipboard.writeText(path)}>Copiar caminho</button>{/if}
  </div>
  {#if outdated}<small role="status">Há mudanças no projeto. Atualize para conferir.</small>{/if}
  {#if loading}<p>Carregando…</p>{:else if error}<p class="error">{error}</p>
  {:else if path && preview}
    <strong>{path}</strong>
    {#if preview.dirty}<p>Versão salva no disco. Há um rascunho no computador.</p>{/if}
    {#if preview.truncated}<p>Prévia dos primeiros 16 KiB.</p>{/if}
    {#if preview.image}<img alt={path} src={'data:image/png;base64,' + preview.image} />
    {:else}
      <div class="actions">
        <button onclick={() => navigator.clipboard.writeText(preview?.text || '')}>Copiar conteúdo</button>
        {#if git}<button
            onclick={() => {
              split = !split;
              page = 0;
            }}>{split ? 'Unificado' : 'Lado a lado'}</button
          >{/if}
      </div>
      <div class="code" class:split>
        {#if split}
          {#each pairs.slice(page, page + size) as pair}{#each pair as line}<pre
                class:add={line.startsWith('+')}
                class:remove={line.startsWith('-')}>{line}</pre>{/each}{/each}
        {:else}
          {#each lines.slice(page, page + size) as line, i}<pre
              class:add={git && line.startsWith('+')}
              class:remove={git && line.startsWith('-')}><span>{page + i + 1}</span
              >{#if !git && hljs.getLanguage(lang) && line.length < 4096}{@html hljs.highlight(line, {
                  language: lang,
                  ignoreIllegals: true,
                }).value}{:else}{line}{/if}</pre>{/each}
        {/if}
      </div>
    {/if}
  {:else if git && repo}
    <h2>{repo.branch} · Worktree inteira</h2>
    <small
      >{repo.files.length}
      {repo.files.length === 1 ? 'alteração' : 'alterações'} · +{repo.files.reduce(
        (n, f) => n + (f.added || 0),
        0,
      )} −{repo.files.reduce((n, f) => n + (f.deleted || 0), 0)}</small
    >
    {#each repo.files.slice(page, page + size) as file}
      <button class="row" onclick={() => open(file.path, file.side)}
        ><small
          >{file.side} · {file.code}{file.added !== null
            ? ' · +' + file.added + ' −' + file.deleted
            : ''}</small
        >{file.previous ? file.previous + ' → ' : ''}{file.path}</button
      >
    {/each}
    {#if !sha}<button
        onclick={() => {
          history = !history;
          void load();
        }}>{history ? 'Ocultar commits' : 'Ver commits'}</button
      >
      {#each repo.commits as c}<button
          class="row"
          onclick={() => {
            sha = c.sha;
            void load();
          }}>{c.sha.slice(0, 7)} · {c.subject}</button
        >{/each}{/if}
  {:else if !git}
    <h2>{dir || 'Arquivos'}</h2>
    {#each entries.slice(page, page + size) as [file, name]}<button
        class="row"
        onclick={() => {
          const next = dir ? dir + '/' + name : name;
          if (file) open(next);
          else {
            dir = next;
            void load();
          }
        }}>{file ? '' : '› '}{name}</button
      >{:else}<p>Pasta vazia</p>{/each}
  {/if}
  {#if count > size}<div class="actions">
      <button disabled={!page} onclick={() => (page -= size)}>Anterior</button>{page + 1}–{Math.min(
        count,
        page + size,
      )} / {count}<button disabled={page + size >= count} onclick={() => (page += size)}>Próxima</button>
    </div>{/if}
</div>

<style>
  .inspect {
    padding: 10px;
    overflow-wrap: anywhere;
  }
  .actions {
    display: flex;
    gap: 6px;
    margin: 8px 0;
    flex-wrap: wrap;
    align-items: center;
  }
  .actions button {
    padding: 7px;
    font-size: 0.86rem;
  }
  img {
    max-width: 100%;
  }
  .code {
    overflow: auto;
    max-height: 65dvh;
    font:
      13px/1.55 JetBrains,
      monospace;
  }
  .split {
    display: grid;
    grid-template-columns: 1fr 1fr;
  }
  .split pre {
    white-space: pre-wrap;
    border-right: 1px solid var(--line);
  }
  pre {
    font: inherit;
    margin: 0;
    width: max-content;
    min-width: 100%;
  }
  .split pre {
    width: auto;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  pre span {
    display: inline-block;
    width: 6ch;
    color: var(--muted);
    user-select: none;
  }
  .add {
    background: #1b4034;
    color: #a3f3bd;
  }
  .remove {
    background: #45252d;
    color: #ffbabc;
  }
</style>
