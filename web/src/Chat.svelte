<script lang="ts">
  import { tick, untrack } from 'svelte';
  type Entry = {
    kind: 'User' | 'Assistant' | 'Work' | 'Thought' | 'Tool' | 'Code' | 'Info' | 'Error' | 'Usage';
    text: string;
    index: number;
    path?: string;
  };
  type Snapshot = {
    state: string;
    delivery: string;
    operation: string;
    page: { items: Entry[]; before: number };
    queued: string | null;
    question: { serial: number; choices: string[]; text: string } | null;
    context: string;
    tasks: string[];
  };
  let {
    call,
    online,
    revision,
    draft = $bindable(),
  }: {
    call: <T>(op: string, data?: unknown) => Promise<T>;
    online: boolean;
    revision: number;
    draft?: string;
  } = $props();
  let snapshot = $state<Snapshot>(),
    older = $state<Entry[]>([]),
    error = $state(''),
    response = $state(''),
    busy = $state(false),
    box: HTMLDivElement;
  let requested = '',
    operation = '',
    reading = false,
    dirty = false,
    unknown = $state(false),
    loading = $state(false);
  async function update() {
    dirty = true;
    if (reading) return;
    reading = true;
    try {
      while (dirty) {
        dirty = false;
        const result = await call<Snapshot>('chat');
        const end = !snapshot || box.scrollHeight - box.scrollTop - box.clientHeight < 60;
        if (result.question?.serial !== snapshot?.question?.serial) response = '';
        if (operation && result.operation === operation) {
          unknown = false;
          if (requested && result.delivery === 'Aceito') {
            if (draft === requested) draft = '';
            requested = '';
          }
          if (result.delivery.includes('recusado')) requested = '';
        }
        if (older.length && snapshot) {
          const first = result.page.before;
          older = [...older, ...snapshot.page.items].filter((e) => e.index < first);
        }
        snapshot = result;
        await tick();
        if (end) box.scrollTop = box.scrollHeight;
      }
    } catch (e) {
      error = String(e);
    } finally {
      reading = false;
    }
  }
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
      await call(op, { operation: key, text, serial: snapshot?.question?.serial, choice });
      await update();
    } catch (e) {
      unknown = e instanceof TypeError || String(e).includes('não confirmado');
      error = unknown ? 'Entrega não confirmada. Confira o histórico.' : String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="conversation" bind:this={box}>
  {#if older[0]?.index ?? snapshot?.page.before}<button disabled={!online || loading} onclick={history}
      >Mensagens anteriores</button
    >{/if}
  {#each [...older, ...(snapshot?.page.items || [])] as item (item.index)}
    <article class:user={item.kind === 'User'}>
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
      >{item.text}
      {#if item.kind === 'Assistant'}<button onclick={() => navigator.clipboard.writeText(item.text)}
          >Copiar</button
        >{/if}
    </article>
  {/each}
</div>
{#if error}<p class="error">{error}</p>{/if}
{#if snapshot}
  <div class="composer">
    <small>{snapshot.state} · {snapshot.delivery} · {snapshot.context}</small>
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
    {:else}<textarea placeholder="Mensagem ao agente" bind:value={draft}></textarea>
      <button
        class="primary"
        disabled={busy ||
          !online ||
          !draft?.trim() ||
          !!snapshot.queued ||
          !['Disponível', 'Trabalhando'].includes(snapshot.state)}
        onclick={() => act(snapshot?.state === 'Trabalhando' ? 'queue' : 'send')}
        >{snapshot.state === 'Trabalhando' ? 'Enviar após este turno' : 'Enviar'}</button
      >{/if}
    {#if ['Trabalhando', 'Enviando', 'Aguardando resposta'].includes(snapshot.state)}<button
        disabled={!online || busy}
        onclick={() => act('cancel')}>Interromper</button
      >{/if}
  </div>
{/if}

<style>
  .conversation {
    overflow: auto;
    flex: 1;
    padding: 16px;
  }
  .composer {
    border-top: 1px solid var(--line);
    padding: 12px;
    max-height: 55%;
    overflow: auto;
  }
  .composer textarea {
    display: block;
    width: 100%;
    margin: 8px 0;
  }
  .composer button {
    margin: 3px;
  }
  article {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    margin: 12px auto;
    padding: 10px;
    max-width: 76ch;
    content-visibility: auto;
  }
  .user {
    background: #302d3e;
    border-radius: 10px;
  }
  article button {
    display: block;
    font-size: 0.8em;
    padding: 4px 8px;
  }
  small {
    margin-bottom: 6px;
  }
</style>
