<script lang="ts">
  import { marked, type Token, type Tokens } from 'marked';
  import hljs from 'highlight.js/lib/common';
  import 'highlight.js/styles/github-dark.css';
  import Icon from './Icon.svelte';

  // Agent output is data: tokens become elements here, and raw HTML stays visible as text.
  let { text }: { text: string } = $props();
  let tokens = $derived(marked.lexer(text));

  function external(href: string) {
    return /^https?:\/\//i.test(href) ? href : undefined;
  }
  function highlighted({ text, lang }: Tokens.Code) {
    const language = lang?.match(/^\S+/)?.[0];
    if (!language || text.length > 65536 || !hljs.getLanguage(language)) return;
    return hljs.highlight(text, { language, ignoreIllegals: true }).value;
  }
</script>

{#snippet inline(tokens: Token[])}
  {#each tokens as token}
    {#if token.type === 'strong'}<strong>{@render inline(token.tokens ?? [])}</strong>
    {:else if token.type === 'em'}<em>{@render inline(token.tokens ?? [])}</em>
    {:else if token.type === 'del'}<del>{@render inline(token.tokens ?? [])}</del>
    {:else if token.type === 'codespan'}<code>{token.text}</code>
    {:else if token.type === 'br'}<br />
    {:else if token.type === 'link' && external(token.href)}<a
        href={token.href}
        target="_blank"
        rel="noopener noreferrer">{@render inline(token.tokens ?? [])}</a
      >{:else if token.type === 'image' && external(token.href)}<a
        href={token.href}
        target="_blank"
        rel="noopener noreferrer">{token.text || token.href}</a
      >{:else if token.type === 'checkbox'}<input type="checkbox" checked={token.checked} disabled />
    {:else if 'tokens' in token && token.tokens}{@render inline(token.tokens)}
    {:else if 'text' in token}{token.text}
    {:else}{token.raw}{/if}
  {/each}
{/snippet}

{#snippet blocks(tokens: Token[])}
  {#each tokens as token}
    {#if token.type === 'heading'}
      <svelte:element this={`h${token.depth}`}>{@render inline(token.tokens ?? [])}</svelte:element>
    {:else if token.type === 'paragraph'}<p>{@render inline(token.tokens ?? [])}</p>
    {:else if token.type === 'code'}
      {@const html = highlighted(token as Tokens.Code)}
      <div class="block">
        <div class="tools">
          {#if token.lang}<small>{token.lang}</small>{/if}
          <button
            class="ghost icon"
            title="Copiar código"
            aria-label="Copiar código"
            onclick={() => navigator.clipboard.writeText(token.text)}><Icon name="copy" size={14} /></button
          >
        </div>
        <pre>{#if html !== undefined}{@html html}{:else}{token.text}{/if}</pre>
      </div>
    {:else if token.type === 'list'}
      <svelte:element this={token.ordered ? 'ol' : 'ul'} start={token.ordered ? token.start : undefined}>
        {#each (token as Tokens.List).items as item}
          <li class:task={item.task}>{@render blocks(item.tokens)}</li>
        {/each}
      </svelte:element>
    {:else if token.type === 'blockquote'}<blockquote>{@render blocks(token.tokens ?? [])}</blockquote>
    {:else if token.type === 'table'}
      {@const table = token as Tokens.Table}
      <div class="table">
        <table>
          <thead>
            <tr>
              {#each table.header as cell}<th style:text-align={cell.align}>{@render inline(cell.tokens)}</th>{/each}
            </tr>
          </thead>
          <tbody>
            {#each table.rows as row}<tr>
                {#each row as cell}<td style:text-align={cell.align}>{@render inline(cell.tokens)}</td>{/each}
              </tr>{/each}
          </tbody>
        </table>
      </div>
    {:else if token.type === 'hr'}<hr />
    {:else if token.type !== 'space' && token.type !== 'def'}{@render inline([token])}{/if}
  {/each}
{/snippet}

<div class="markdown">{@render blocks(tokens)}</div>

<style>
  .markdown {
    line-height: 1.65;
    overflow-wrap: anywhere;
  }
  .markdown > :global(:first-child) {
    margin-top: 0;
  }
  .markdown > :global(:last-child) {
    margin-bottom: 0;
  }
  p,
  ul,
  ol,
  blockquote,
  .block,
  .table {
    margin: 0 0 12px;
  }
  h1,
  h2,
  h3,
  h4,
  h5,
  h6 {
    margin: 20px 0 8px;
    font-size: 15px;
    font-weight: 600;
    line-height: 1.4;
    letter-spacing: 0;
  }
  h1 {
    font-size: 20px;
  }
  h2 {
    font-size: 18px;
  }
  h3 {
    font-size: 16px;
  }
  ul,
  ol {
    padding-left: 24px;
  }
  li {
    margin: 3px 0;
  }
  li :is(p, ul, ol) {
    margin-bottom: 4px;
  }
  li.task {
    list-style: none;
  }
  li input {
    display: inline-block;
    width: auto;
    margin: 0 6px 0 -20px;
    vertical-align: middle;
  }
  strong {
    font-weight: 600;
  }
  a {
    color: var(--blue);
  }
  blockquote {
    padding-left: 14px;
    border-left: 2px solid var(--line);
    color: var(--muted);
  }
  hr {
    border: 0;
    border-top: 1px solid var(--line);
    margin: 18px 0;
  }
  code,
  pre {
    font: 13px/20px var(--mono);
  }
  code {
    background: var(--code);
    border-radius: 5px;
    padding: 1px 4px;
  }
  .block {
    position: relative;
    background: var(--code);
    border-radius: 10px;
  }
  .block .tools {
    position: absolute;
    top: 4px;
    right: 6px;
    display: flex;
    align-items: center;
    gap: 4px;
    background: var(--code);
    border-radius: 6px;
    padding-left: 6px;
  }
  .block .tools button {
    width: 28px;
    height: 28px;
    min-height: 0;
  }
  pre {
    margin: 0;
    padding: 12px 14px;
    overflow-x: auto;
    overflow-wrap: normal;
  }
  .table {
    overflow-x: auto;
  }
  table {
    border-collapse: collapse;
    overflow-wrap: normal;
  }
  th,
  td {
    padding: 7px 12px;
    text-align: left;
    border-bottom: 1px solid var(--soft-line);
  }
  th {
    background: var(--code);
    color: var(--muted);
    font-weight: 500;
  }
</style>
