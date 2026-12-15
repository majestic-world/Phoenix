<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { coalesce } from './refresh';
  import Icon from './Icon.svelte';
  import PromptInput from './PromptInput.svelte';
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
  let {
    call,
    online,
    revision,
    draft = $bindable(),
    skills = $bindable(),
  }: {
    call: <T>(op: string, data?: unknown) => Promise<T>;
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
    };
    const observer = new ResizeObserver(() => {
      if (following && node.clientHeight) node.scrollTop = node.scrollHeight;
    });
    observer.observe(node);
    node.addEventListener('scroll', onScroll);
    return {
      destroy() {
        observer.disconnect();
        node.removeEventListener('scroll', onScroll);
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

<div class="conversation" bind:this={box} use:followResize>
  {#if older[0]?.index ?? snapshot?.page.before}<button disabled={!online || loading} onclick={history}
      >Mensagens anteriores</button
    >{/if}
  {#each [...older, ...(snapshot?.page.items || [])] as item (item.index)}
    <article
      class:user={item.kind === 'User'}
      class:code={item.kind === 'Code' || item.kind === 'Tool'}
      class:error={item.kind === 'Error'}
      class:muted={item.kind === 'Thought' || item.kind === 'Usage'}
    >
      <div class="label">
        <small
          >{item.path ||
            {
              User: 'Você',
              Assistant: 'Agente',
              Thought: 'Raciocínio',
              Tool: 'Ferramenta',
              Code: 'Código',
              Work: 'Atividade',
              Info: 'Informação',
              Error: 'Erro',
              Usage: 'Uso',
            }[item.kind]}</small
        >
        {#if item.kind === 'Assistant'}
          <button
            class="ghost icon"
            aria-label="Copiar"
            title="Copiar"
            onclick={() => navigator.clipboard.writeText(item.text)}
          >
            <Icon name="copy" size={14} />
          </button>
        {/if}
      </div>
      <div class="message">{item.text}</div>
    </article>
  {/each}
</div>
{#if error}<p class="error">{error}</p>{/if}
{#if snapshot}
  <div class="composer">
    <small>{[snapshot.delivery, snapshot.context].filter(Boolean).join(' · ')}</small>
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
    {#if snapshot.queued}<p>Reservada: {snapshot.queued}</p>
      <button disabled={!online || busy} onclick={() => act('unqueue')}>Cancelar reserva</button>{/if}
    {#if snapshot.question}<article>{snapshot.question.text}</article>
      {#each snapshot.question.choices as choice, i}<button
          disabled={!online || busy}
          onclick={() => act('reply', i)}>{choice}</button
        >
      {:else}<input placeholder="Sua resposta" bind:value={response} /><button
          disabled={!online || busy}
          onclick={() => act('reply')}>Responder</button
        >{/each}
    {:else}
      <div class="compose">
        <PromptInput {call} {online} bind:draft bind:skills />
        <button
          class="primary"
          disabled={busy || !online || !draft?.trim() || !snapshot.send}
          onclick={() => snapshot?.send && act(snapshot.send)}
          ><Icon name="send" size={15} />{snapshot.send === 'queue'
            ? 'Enviar após este turno'
            : 'Enviar'}</button
        >
      </div>
    {/if}
    {#if snapshot.interrupt}<button class="error" disabled={!online || busy} onclick={() => act('cancel')}
        >Interromper</button
      >{/if}
  </div>
{/if}

<style>
  .conversation {
    overflow: auto;
    flex: 1;
    padding: 10px 18px;
  }
  .composer {
    margin: 0 auto;
    width: min(100%, 860px);
    padding: 10px 14px;
    max-height: 55%;
    overflow: auto;
  }
  .composer:has(:global(.suggestions)) {
    overflow: visible;
    max-height: none;
  }
  .composer:has(:global(.suggestions)) :is(details, p) {
    max-height: 12cqh;
    overflow: auto;
  }
  .composer > small:not(:empty) {
    display: block;
    margin-bottom: 8px;
  }
  .composer > button,
  details {
    margin: 5px 5px 0 0;
  }
  .composer p {
    overflow-wrap: anywhere;
  }
  .compose button {
    max-width: 45%;
  }
  article {
    overflow-wrap: anywhere;
    margin: 14px auto;
    padding: 8px 14px;
    max-width: 820px;
    content-visibility: auto;
    line-height: 1.6;
  }
  .label {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 4px;
  }
  .message,
  .composer article {
    white-space: pre-wrap;
  }
  .user,
  .code,
  .composer article {
    padding: 12px 14px;
    background: var(--raised);
    border-radius: 10px;
  }
  .user {
    border: 1px solid var(--line);
  }
  .code .message {
    font: 13px/1.55 var(--mono);
  }
  .code small {
    color: var(--warning);
  }
  @media (max-width: 740px) {
    .conversation,
    .composer {
      padding: 8px;
    }
    article {
      margin: 6px auto;
      padding: 8px;
    }
  }
</style>
