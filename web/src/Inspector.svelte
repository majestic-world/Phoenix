<script lang="ts">
  import { untrack } from 'svelte';
  import hljs from 'highlight.js/lib/common';
  import 'highlight.js/styles/github-dark.css';
  import Icon from './Icon.svelte';
  import { fileIcons, type FileIcons } from './fileIcons';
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
  // Status letters and colors of the desktop's Git panel.
  const statuses: Record<string, [string, string]> = {
    '?': ['U', 'added'],
    A: ['A', 'added'],
    D: ['D', 'deleted'],
    R: ['R', 'renamed'],
    C: ['C', 'renamed'],
    U: ['!', 'conflict'],
  };
  let icons = $state.raw<FileIcons>();
  // Generic icons stand in until the pack arrives, or if it cannot.
  fileIcons().then(
    (ready) => (icons = ready),
    () => {},
  );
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
  let sides = $derived.by(() => {
    const groups = new Map<string, Change[]>();
    for (const file of repo?.files.slice(page, page + size) ?? []) {
      const group = groups.get(file.side);
      if (group) group.push(file);
      else groups.set(file.side, [file]);
    }
    return groups;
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

{#snippet fileIcon(name: string, folder = false)}
  {#if icons}<img src={icons(name, folder)} width="16" height="16" alt="" />
  {:else}<Icon name={folder ? 'folder' : 'file'} />{/if}
{/snippet}

<div class="inspect">
  <div class="heading">
    {#if path || dir || sha}
      <button class="ghost icon" title="Voltar" aria-label="Voltar" onclick={back}
        ><Icon name="back" /></button
      >
    {:else if git}<Icon name="branch" />
    {:else}{@render fileIcon(projectName, true)}{/if}
    <strong>{path || dir || sha?.slice(0, 7) || (git && repo?.branch) || projectName}</strong>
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
    <p class="summary">
      Worktree inteira · {repo.files.length}
      {repo.files.length === 1 ? 'alteração' : 'alterações'}
      <span class="added">+{repo.files.reduce((n, f) => n + (f.added || 0), 0)}</span>
      <span class="deleted">−{repo.files.reduce((n, f) => n + (f.deleted || 0), 0)}</span>
    </p>
    {#each sides as [name, files] (name)}
      <h2>{name} <small>{repo.files.filter((f) => f.side === name).length}</small></h2>
      {#each files as file}
        {@const slash = file.path.lastIndexOf('/')}
        {@const [letter, tone] = statuses[file.code] ?? ['M', 'modified']}
        <button
          class="ghost row entry"
          title={file.previous ? `${file.previous} → ${file.path}` : file.path}
          onclick={() => open(file.path, file.side)}
        >
          {@render fileIcon(file.path)}
          <span class="truncate">{file.path.slice(slash + 1)}</span>
          <small class="truncate">{slash < 0 ? '' : file.path.slice(0, slash)}</small>
          {#if file.added !== null}
            <span class="added">+{file.added}</span><span class="deleted">−{file.deleted}</span>
          {/if}
          <strong class={tone}>{letter}</strong>
        </button>
      {/each}
    {/each}
    {#if !sha}
      <button
        class="ghost row commits"
        aria-expanded={history}
        onclick={() => {
          history = !history;
          void load();
        }}><Icon name={history ? 'down' : 'right'} size={13} />Commits</button
      >
      {#each repo.commits as c}<button
          class="row ghost entry"
          title={c.subject}
          onclick={() => {
            sha = c.sha;
            void load();
          }}><span class="truncate">{c.subject}</span><small class="sha">{c.sha.slice(0, 7)}</small></button
        >{/each}
    {/if}
  {:else if !git}
    {#each entries.slice(page, page + size) as [file, name]}
      {@const next = dir ? dir + '/' + name : name}
      <button
        class="row ghost entry"
        onclick={() => {
          if (file) open(next);
          else {
            dir = next;
            void load();
          }
        }}
        >{@render fileIcon(next, !file)}<span class="truncate">{name}</span>
        {#if !file}<small></small><Icon name="right" size={12} />{/if}</button
      >
    {:else}<p>Pasta vazia</p>{/each}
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
    padding: 0 10px 10px;
    font-size: 13px;
  }
  .heading {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 52px;
    padding: 6px 0 6px 6px;
    background: var(--panel);
  }
  .heading strong {
    flex: 1;
    font-size: 14px;
  }
  h2 {
    margin: 14px 6px 6px;
    font-size: 13px;
    color: var(--muted);
  }
  h2 small {
    font-weight: 400;
  }
  .added {
    color: var(--green);
  }
  .deleted {
    color: var(--danger);
  }
  .modified {
    color: var(--warning);
  }
  .renamed {
    color: var(--blue);
  }
  .conflict {
    color: var(--violet);
  }
  [role='status'] {
    display: block;
    padding: 0 6px 8px;
    color: var(--warning);
  }
  .entry {
    color: var(--text);
  }
  .entry small {
    flex: 1 1 0;
    color: var(--faint);
  }
  .entry .sha {
    flex: none;
    margin-left: auto;
    font-family: var(--mono);
  }
  .entry :is(.added, .deleted, strong) {
    flex: none;
  }
  .commits {
    margin-top: 12px;
    font-weight: 600;
  }
  p {
    margin: 0 6px 12px;
    color: var(--muted);
  }
  p.error {
    padding: 0;
    color: var(--danger);
  }
  .actions {
    display: flex;
    gap: 6px;
    margin: 0 0 10px;
    flex-wrap: wrap;
    align-items: center;
  }
  .preview {
    max-width: 100%;
  }
  .code {
    overflow: auto;
    padding: 10px 0;
    border-radius: 10px;
    background: var(--code);
    font: 13px/20px var(--mono);
  }
  .split {
    display: grid;
    grid-template-columns: 1fr 1fr;
  }
  pre {
    font: inherit;
    margin: 0;
    padding: 0 10px;
    width: max-content;
    min-width: 100%;
  }
  .split pre {
    white-space: pre-wrap;
    width: auto;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  pre > span:first-child {
    display: inline-block;
    width: 5ch;
    color: var(--faint);
    user-select: none;
  }
  .add {
    background: color-mix(in srgb, var(--green) 14%, transparent);
  }
  .remove {
    background: color-mix(in srgb, var(--danger) 14%, transparent);
  }
</style>
