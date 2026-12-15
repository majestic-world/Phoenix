<script lang="ts">
  import { untrack } from 'svelte';
  import hljs from 'highlight.js/lib/common';
  import 'highlight.js/styles/github-dark.css';
  import Icon from './Icon.svelte';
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
    projectName,
    call,
    online,
    fileRevision,
  }: {
    git: boolean;
    projectName: string;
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
  <div class="actions heading">
    {#if path || dir || sha}
      <button class="ghost icon" title="Voltar" aria-label="Voltar" onclick={back}
        ><Icon name="back" /></button
      >
    {:else}<Icon name={git ? 'branch' : 'folder'} />{/if}
    <strong>{path || dir || sha?.slice(0, 7) || projectName}</strong>
    {#if path}
      <button
        class="ghost icon"
        title="Copiar caminho"
        aria-label="Copiar caminho"
        onclick={() => navigator.clipboard.writeText(path)}><Icon name="copy" size={14} /></button
      >
    {/if}
    <button
      class="ghost icon"
      title="Atualizar"
      aria-label="Atualizar"
      onclick={() => load(true)}
      disabled={!online || loading}><Icon name="refresh" size={15} /></button
    >
  </div>
  {#if outdated}<small role="status">Há mudanças no projeto. Atualize para conferir.</small>{/if}
  {#if loading}<p>Carregando…</p>{:else if error}<p class="error">{error}</p>
  {:else if path && preview}
    {#if preview.dirty}<p>Versão salva no disco. Há um rascunho no computador.</p>{/if}
    {#if preview.truncated}<p>Prévia dos primeiros 16 KiB.</p>{/if}
    {#if preview.image}<img class="preview" alt={path} src={'data:image/png;base64,' + preview.image} />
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
    <div class="summary">
      <strong>{repo.branch} · Worktree inteira</strong>
      <small
        >{repo.files.length}
        {repo.files.length === 1 ? 'alteração' : 'alterações'}
        <span class="added">+{repo.files.reduce((n, f) => n + (f.added || 0), 0)}</span>
        <span class="deleted">−{repo.files.reduce((n, f) => n + (f.deleted || 0), 0)}</span>
      </small>
    </div>
    {#each repo.files.slice(page, page + size) as file}
      <button class="ghost row change" onclick={() => open(file.path, file.side)}>
        <span>{file.previous ? file.previous + ' → ' : ''}{file.path}</span>
        <small
          >{file.side} · {file.code}
          {#if file.added !== null}
            <span class="added">+{file.added}</span> <span class="deleted">−{file.deleted}</span>
          {/if}
        </small>
      </button>
    {/each}
    {#if !sha}<button
        onclick={() => {
          history = !history;
          void load();
        }}>{history ? 'Ocultar commits' : 'Ver commits'}</button
      >
      {#each repo.commits as c}<button
          class="row ghost"
          onclick={() => {
            sha = c.sha;
            void load();
          }}>{c.sha.slice(0, 7)} · {c.subject}</button
        >{/each}{/if}
  {:else if !git}
    {#each entries.slice(page, page + size) as [file, name]}<button
        class="row ghost entry"
        class:folder={!file}
        onclick={() => {
          const next = dir ? dir + '/' + name : name;
          if (file) open(next);
          else {
            dir = next;
            void load();
          }
        }}><Icon name={file ? 'file' : 'folder'} size={15} /><span>{name}</span></button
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
    overflow: auto;
    overflow-wrap: anywhere;
    padding: 4px;
    font-size: 13px;
  }
  .heading {
    border-bottom: 1px solid var(--line);
    padding: 0 2px 6px;
  }
  .heading strong {
    flex: 1;
  }
  .summary,
  .change {
    display: grid;
    gap: 3px;
    padding: 7px;
  }
  .summary {
    margin-bottom: 6px;
  }
  .added {
    color: var(--green);
  }
  .deleted {
    color: var(--danger);
  }
  [role='status'] {
    color: var(--warning);
  }
  .entry {
    padding: 4px 8px;
  }
  .entry span {
    color: var(--text);
  }
  .entry.folder {
    color: #80bbff;
  }
  .inspect p {
    margin: 12px 4px;
  }
  .actions {
    display: flex;
    gap: 6px;
    margin: 8px 0;
    flex-wrap: wrap;
    align-items: center;
  }
  .actions button:not(.icon) {
    padding: 7px;
    font-size: 0.86rem;
  }
  img {
    max-width: 100%;
  }
  .code {
    overflow: auto;
    max-height: 65dvh;
    font: 13px/1.55 var(--mono);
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
  pre > span:first-child {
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
