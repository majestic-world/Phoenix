<script lang="ts">
  import Icon from './Icon.svelte';
  import Markdown from './Markdown.svelte';
  import { toolHeader } from './tools';

  // One line per tool, thought or code change; the rest opens on demand, as on the desktop.
  let {
    kind,
    text,
    path,
    live,
  }: { kind: 'Tool' | 'Thought' | 'Code'; text: string; path?: string; live: boolean } = $props();
  const id = $props.id();
  let chosen = $state<boolean>();
  let expanded = $derived(chosen ?? (live && kind === 'Thought'));
  let header = $derived.by(() => {
    if (kind === 'Code') return { title: path || 'Alteração de código', icon: 'file' as const, state: undefined };
    if (kind === 'Tool') return toolHeader(text.split('\n', 1)[0]);
    const last = text.trimEnd().split('\n').at(-1)!.trim().replace(/^#+\s*/, '').replace(/\*\*|`/g, '');
    return { title: expanded || !last ? 'Raciocínio' : last, icon: 'brain' as const, state: undefined };
  });
  let status = $derived(header.state?.open && !live ? undefined : header.state);
  let body = $derived(kind === 'Tool' ? text.slice(text.split('\n', 1)[0].length + 1).trimEnd() : text);
  const changed = (line: string) => /^[+-]/.test(line) && !/^(--- |\+\+\+ )/.test(line);
  let lines = $derived.by(() => {
    if (kind !== 'Code') return [];
    const all = text.trimEnd().split('\n');
    if (expanded) return all;
    const first = Math.max(0, all.findIndex(changed));
    return all.slice(first, first + 3);
  });
</script>

<div class="activity" class:patch={kind === 'Code'}>
  <button
    class="ghost"
    aria-expanded={expanded}
    aria-controls={id}
    disabled={!body}
    onclick={() => (chosen = !expanded)}
  >
    <Icon name={header.icon} size={14} />
    <span class="truncate">{header.title}</span>
    {#if live && kind !== 'Tool'}<small>Ao vivo</small>{/if}
    {#if status?.label}<small class:failed={status.failed}>{status.label}</small>{/if}
    {#if body}<Icon name={expanded ? 'down' : 'right'} size={12} />{/if}
  </button>
  {#if kind === 'Code'}
    <div class="lines" {id} class:compact={!expanded}>
      {#each lines as line}
        <div class:add={changed(line) && line[0] === '+'} class:remove={changed(line) && line[0] === '-'}>{line || ' '}</div>
      {/each}
    </div>
  {:else if expanded}
    <div class="body" {id}>
      {#if kind === 'Tool'}<pre>{body}</pre>{:else}<Markdown text={body} />{/if}
    </div>
  {/if}
</div>

<style>
  button {
    max-width: 100%;
    justify-content: flex-start;
    gap: 8px;
    padding: 4px 6px;
    min-height: 28px;
    line-height: 20px;
  }
  button:disabled {
    opacity: 1;
  }
  small {
    flex: none;
    font-size: 13px;
    color: var(--accent);
  }
  .failed {
    color: var(--danger);
  }
  .body {
    margin-left: 12px;
    padding: 2px 0 6px 15px;
    border-left: 1px solid var(--line);
    color: var(--muted);
    font-size: 13px;
  }
  pre,
  .lines {
    margin: 0;
    font: 13px/20px var(--mono);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .patch {
    background: var(--code);
    border-radius: 10px;
    padding-bottom: 6px;
    overflow: hidden;
  }
  .patch button {
    width: 100%;
    color: var(--text);
    padding: 6px 10px;
    border-radius: 0;
  }
  .lines > div {
    padding: 0 10px;
  }
  .compact > div {
    overflow: hidden;
    white-space: pre;
    text-overflow: ellipsis;
  }
  .add {
    background: color-mix(in srgb, var(--green) 9%, transparent);
  }
  .remove {
    background: color-mix(in srgb, var(--danger) 9%, transparent);
  }
  @media (pointer: coarse) {
    button {
      min-height: 36px;
    }
  }
</style>
