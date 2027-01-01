<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { coalesce } from './refresh';
  import Icon from './Icon.svelte';
  import PromptInput from './PromptInput.svelte';
  import Activity from './Activity.svelte';
  import Markdown from './Markdown.svelte';
  import { tools } from './tools';
  type Entry = {
    kind: 'User' | 'Assistant' | 'Work' | 'Thought' | 'Tool' | 'Code' | 'Info' | 'Error' | 'Usage';
    text: string;
    index: number;
    path?: string;
  };
  type Snapshot = {
    state: string;
    send: 'queue' | 'send' | null;
    interrupt: boolean;
    accepted: boolean;
    delivery: string;
    operation: string;
    page: { items: Entry[]; before: number };
    queued: string | null;
    recovery: string | null;
    question: { serial: number; choices: string[]; text: string } | null;
    context: string;
    tasks: string[];
  };
  const labels = {
    User: 'Sua mensagem',
    Assistant: 'Mensagem do agente',
    Work: 'Atividade',
    Thought: 'Raciocínio',
    Tool: 'Ferramenta',
    Code: 'Alteração de código',
    Info: 'Informação',
    Error: 'Erro',
    Usage: 'Uso de tokens',
  };
  // The desktop's suggestions for a new conversation: they fill the box and send nothing.
  const starters = [
    ['search', 'Entender o projeto', 'Explique o que este projeto faz e como o código está organizado.'],
    ['branch', 'Revisar alterações', 'Revise as alterações ainda não commitadas e aponte problemas.'],
    ['wrench', 'Corrigir um erro', 'Investigue e corrija este erro: '],
  ] as const;
  let {
    call,
    name,
    online,
    revision,
    draft = $bindable(),
    skills = $bindable(),
  }: {
    call: <T>(op: string, data?: unknown) => Promise<T>;
    name: string;
    online: boolean;
    revision: number;
    draft?: string;
    skills?: { start: number; value: string }[];
  } = $props();
  let snapshot = $state<Snapshot>(),
    older = $state<Entry[]>([]),
    error = $state(''),
    response = $state(''),
    busy = $state(false),
    box: HTMLDivElement;
  let items = $derived([...older, ...(snapshot?.page.items ?? [])]);
  let before = $derived(older[0]?.index ?? snapshot?.page.before);
  let empty = $derived(!!snapshot && !items.length && !before);
  let away = $state(false);
  let requested = '',
    operation = '',
    unknown = $state(false),
    loading = $state(false);
  function nearEnd() {
    return box.scrollHeight - box.scrollTop - box.clientHeight < 60;
  }
  function followResize(node: HTMLDivElement) {
    let following = true;
    const onScroll = () => {
      following = nearEnd();
      away = !following;
    };
    const observer = new ResizeObserver(() => {
      if (following && node.clientHeight) node.scrollTop = node.scrollHeight;
    });
    // Rows off screen only get their real height once drawn, so follow the content too.
    for (const element of [node, ...node.children]) observer.observe(element);
    // Opening a row keeps the reader at it.
    const onClick = (e: MouseEvent) => {
      if (e.target instanceof Element && e.target.closest('[aria-expanded]')) following = false;
    };
    node.addEventListener('scroll', onScroll);
    node.addEventListener('click', onClick);
    return {
      destroy() {
        observer.disconnect();
        node.removeEventListener('scroll', onScroll);
        node.removeEventListener('click', onClick);
      },
    };
  }
  const update = coalesce(
    async () => {
      if (!online) return;
      const result = await call<Snapshot>('chat');
      if (!box) return;
      if (result.recovery && draft === undefined) draft = result.recovery;
      const end = !snapshot || nearEnd();
      if (result.question?.serial !== snapshot?.question?.serial) response = '';
      if (operation && result.operation === operation) {
        unknown = false;
        if (requested && result.accepted) {
          if (draft === requested) {
            draft = '';
            skills = [];
          }
          requested = '';
        }
      }
      if (older.length && snapshot) {
        const first = result.page.before;
        older = [...older, ...snapshot.page.items].filter((e) => e.index < first);
      }
      snapshot = result;
      await tick();
      if (end && box) box.scrollTop = box.scrollHeight;
    },
    (e) => (error = String(e)),
  );
  $effect(() => {
    revision;
    if (online) untrack(() => void update());
  });
  async function history() {
    if (loading || !online) return;
    loading = true;
    try {
      const page = (await call<Snapshot>('chat', { before: older[0]?.index ?? snapshot?.page.before })).page;
      const height = box.scrollHeight;
      older = [...page.items, ...older.filter((e) => e.index > (page.items.at(-1)?.index ?? -1))];
      await tick();
      box.scrollTop += box.scrollHeight - height;
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }
  async function act(op: string, choice?: number) {
    if (busy || !online) return;
    if (unknown && !confirm('Envio sem confirmação. Confira o histórico. Deseja enviar outra ação?')) return;
    busy = true;
    error = '';
    unknown = false;
    const text = op === 'reply' ? response : draft;
    const key = crypto.randomUUID();
    if (op === 'send' || op === 'queue') {
      operation = key;
      requested = text || '';
    }
    try {
      await call(op, {
        operation: key,
        text,
        serial: snapshot?.question?.serial,
        choice,
        skills: op === 'send' || op === 'queue' ? skills?.map((s) => s.value) : undefined,
      });
      await update();
    } catch (e) {
      unknown = e instanceof TypeError || String(e).includes('não confirmado');
      error = unknown ? 'Entrega não confirmada. Confira o histórico.' : String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="chat" class:fresh={empty}>
  <div class="conversation" bind:this={box} use:followResize>
    <div class="entries">
      {#if before}<button class="ghost earlier" disabled={!online || loading} onclick={history}
          ><Icon name="up" size={13} />Mensagens anteriores</button
        >{/if}
      {#if empty}
        <div class="greeting">
          {#if tools[name]}<img src={tools[name].logo} width="32" height="32" alt="" />{/if}
          <h1>Conversa com {name}</h1>
          {#if !draft}
            <div class="starters">
              {#each starters as [icon, label, text]}
                <button class="ghost" onclick={() => (draft = text)}><Icon name={icon} size={15} />{label}</button>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
      {#each items as item, i (item.index)}
        <article class={item.kind.toLowerCase()} aria-label={labels[item.kind]}>
          {#if item.kind === 'Tool' || item.kind === 'Thought' || item.kind === 'Code'}
            <Activity
              kind={item.kind}
              text={item.text}
              path={item.path}
              live={!!snapshot?.interrupt && i === items.length - 1}
            />
          {:else if item.kind === 'Assistant'}
            <Markdown text={item.text} />
            <button
              class="ghost icon copy"
              aria-label="Copiar"
              title="Copiar"
              onclick={() => navigator.clipboard.writeText(item.text)}><Icon name="copy" size={14} /></button
            >
          {:else}
            {#if item.kind === 'Usage'}<Icon name="activity" size={12} />
            {:else if item.kind === 'Info'}<Icon name="info" size={13} />
            {:else if item.kind === 'Error'}<Icon name="alert" size={13} />{/if}
            <div class="message">{item.text}</div>
          {/if}
        </article>
      {/each}
    </div>
  </div>
  {#if away && !empty}
    <div class="end">
      <button
        class="icon round"
        title="Ir para o fim da conversa"
        aria-label="Ir para o fim da conversa"
        onclick={() => (box.scrollTop = box.scrollHeight)}><Icon name="end" /></button
      >
    </div>
  {/if}
  {#if error}<p class="error">{error}</p>{/if}
  {#if snapshot}
    <div class="composer">
      {#if snapshot.recovery}
        {@const original = snapshot.recovery}
        <details>
          <summary>Mensagem inicial sem aceite</summary>
          <p>{original}</p>
          <button onclick={() => navigator.clipboard.writeText(original)}>Copiar mensagem inicial</button>
        </details>
      {/if}
      {#if snapshot.tasks.length}<details>
          <summary>Tarefas e subagentes</summary>{#each snapshot.tasks as task}<p>{task}</p>{/each}
        </details>{/if}
      {#if snapshot.queued}
        <div class="queued">
          <p>Reservada: {snapshot.queued}</p>
          <button class="ghost" disabled={!online || busy} onclick={() => act('unqueue')}>Cancelar reserva</button>
        </div>
      {/if}
      {#if snapshot.question}
        <div class="question">
          <p>{snapshot.question.text}</p>
          {#each snapshot.question.choices as choice, i}<button
              disabled={!online || busy}
              onclick={() => act('reply', i)}>{choice}</button
            >
          {:else}<input placeholder="Sua resposta" bind:value={response} /><button
              class="primary"
              disabled={!online || busy}
              onclick={() => act('reply')}>Responder</button
            >{/each}
          {#if snapshot.interrupt}<div class="bar">{@render stop()}</div>{/if}
        </div>
      {:else}
        <div class="compose">
          <PromptInput {call} {online} bind:draft bind:skills />
          <div class="bar">
            <small class="truncate">{[snapshot.delivery, snapshot.context].filter(Boolean).join(' · ')}</small>
            {#if snapshot.send === 'queue'}
              <button
                class="primary queue"
                disabled={busy || !online || !draft?.trim()}
                onclick={() => act('queue')}>Enviar após este turno</button
              >
            {/if}
            {#if snapshot.interrupt}{@render stop()}
            {:else if snapshot.send !== 'queue'}
              <button
                class="primary icon round"
                title="Enviar"
                aria-label="Enviar"
                disabled={busy || !online || !draft?.trim() || !snapshot.send}
                onclick={() => act('send')}><Icon name="send" /></button
              >
            {/if}
          </div>
        </div>
      {/if}
    </div>
  {/if}
</div>

{#snippet stop()}
  <button
    class="icon round stop"
    title="Interromper"
    aria-label="Interromper"
    disabled={!online || busy}
    onclick={() => act('cancel')}><span></span></button
  >
{/snippet}

<style>
  .chat {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .conversation {
    overflow: auto;
    flex: 1;
    padding: 4px 16px 12px;
  }
  /* A new conversation lifts its message box; the first message docks it. */
  .fresh .conversation {
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    padding-bottom: 18px;
  }
  .fresh::after {
    content: '';
    flex: 0 1 35%;
  }
  .starters {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 4px;
  }
  .starters button {
    font-size: 14px;
  }
  .earlier {
    display: flex;
    margin: 0 auto;
  }
  article,
  .composer {
    width: 100%;
    max-width: 1120px;
    margin-inline: auto;
  }
  article {
    position: relative;
    overflow-wrap: anywhere;
    content-visibility: auto;
  }
  .message {
    white-space: pre-wrap;
    min-width: 0;
  }
  .user {
    display: flex;
    justify-content: flex-end;
    padding-top: 24px;
  }
  .user .message {
    max-width: 82%;
    padding: 9px 14px;
    line-height: 22px;
    background: var(--raised);
    border-radius: 16px;
  }
  .assistant {
    padding: 12px 36px 12px 0;
  }
  .assistant .copy {
    position: absolute;
    top: 8px;
    right: 0;
  }
  @media (hover: hover) {
    .assistant .copy:not(:focus-visible) {
      opacity: 0;
    }
    .assistant:hover .copy {
      opacity: 1;
    }
  }
  .work {
    padding: 12px 6px 4px;
    color: var(--muted);
    font-size: 13px;
    font-weight: 500;
  }
  .code {
    padding-block: 4px;
  }
  .usage,
  .info,
  .error:is(article) {
    display: flex;
    gap: 7px;
    padding: 8px 6px 0;
    font-size: 13px;
    line-height: 20px;
  }
  .usage,
  .info {
    color: var(--muted);
  }
  article > :global(svg) {
    margin-top: 4px;
  }
  .end {
    position: relative;
  }
  .end button {
    position: absolute;
    left: 50%;
    bottom: 10px;
    translate: -50%;
    box-shadow: 0 4px 14px #0006;
  }
  .composer {
    flex: none;
    padding: 6px 16px 10px;
    max-height: 60%;
    overflow: auto;
  }
  .composer:has(:global(.suggestions)) {
    overflow: visible;
    max-height: none;
  }
  .composer:has(:global(.suggestions)) :is(details, .queued) {
    max-height: 12cqh;
    overflow: auto;
  }
  .composer p {
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
  details,
  .queued {
    margin-bottom: 8px;
    padding: 8px 14px;
    border-radius: 12px;
    background: var(--code);
    font-size: 13px;
  }
  .queued {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .compose {
    flex-direction: column;
    align-items: stretch;
    gap: 4px;
    padding: 9px 12px;
  }
  .compose :global(textarea) {
    flex: none;
    padding: 4px;
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
  }
  .bar small {
    flex: 1;
    padding-left: 4px;
  }
  .queue {
    border-radius: 999px;
  }
  .stop {
    background: var(--selected);
  }
  .stop span {
    width: 10px;
    height: 10px;
    border-radius: 2px;
    background: var(--text);
  }
  .question {
    display: grid;
    gap: 6px;
    padding: 14px;
    border-radius: 20px;
    background: var(--raised);
  }
  .question p {
    margin-bottom: 6px;
  }
  .question button:not(.icon, .primary) {
    justify-content: flex-start;
    text-align: left;
    background: var(--selected);
    min-height: 38px;
    overflow-wrap: anywhere;
  }
  .question button:not(.icon, .primary):enabled:hover {
    background: var(--focus);
  }
  .question input {
    background: var(--selected);
  }
  @media (max-width: 740px) {
    .conversation {
      padding: 4px 12px 8px;
    }
    .composer {
      padding: 4px 8px 6px;
    }
    .assistant {
      padding-right: 0;
    }
    .assistant .copy {
      position: static;
      margin: 2px 0 0 -10px;
    }
  }
</style>
