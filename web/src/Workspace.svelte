<script lang="ts">
  import { onMount } from 'svelte';
  import { coalesce } from './refresh';
  import { identify, request, token, type Access } from './api';
  import './workspace.css';
  import Chat from './Chat.svelte';
  import Terminal from './Terminal.svelte';
  import Inspector from './Inspector.svelte';
  let inspector = $state('');
  let fileRevision = $state(0);
  let collapsed = $state(false),
    mobile = $state(false),
    viewers = $state(0);
  function show(name: string) {
    screen = name;
    navigation++;
    inspector = ['Arquivos', 'Git'].includes(name) ? name : '';
  }
  let terminal = $state<Terminal>();
  function send(op: string, data: unknown = {}) {
    if (!socket || socket.readyState !== WebSocket.OPEN) return false;
    socket.send(JSON.stringify({ instance: access.instance, op, project, target, data }));
    return true;
  }
  $effect(() => {
    if (online && socket?.readyState === WebSocket.OPEN)
      socket.send(
        JSON.stringify({
          instance: access.instance,
          op: 'watch',
          target: details ? target : '',
          project: inspector ? project : '',
        }),
      );
  });
  let creating = $state(false),
    tool = $state('Oh My Pi'),
    chat = $state(true),
    initial = $state(''),
    sending = $state(false),
    revision = $state(0);
  let drafts = $state<Record<string, string>>({});
  type Creation = { operation: string; projectId: string; text?: string; terminal: boolean };
  let uncertain = $state<Creation>();
  let navigation = 0;
  const pendingKey = () => 'creation:' + access.instance;
  async function create(previous?: Creation) {
    if (sending || !online) return;
    if (
      !previous &&
      uncertain &&
      !confirm('Não foi possível confirmar a criação. Confira as sessões. Criar outra aba mesmo assim?')
    )
      return;
    sending = true;
    const current = navigation;
    const task = previous ?? {
      operation: crypto.randomUUID(),
      projectId: project,
      text: initial,
      terminal: !chat || tool === 'PowerShell',
    };
    uncertain = undefined;
    if (!previous) {
      const { operation, projectId, terminal } = task;
      sessionStorage.setItem(pendingKey(), JSON.stringify({ operation, projectId, terminal }));
      sessionStorage.setItem('last', JSON.stringify([access.instance, projectId, target]));
    }
    try {
      const result = await request<{ id: string; error?: string; prepared?: string }>('command', {
        instance: access.instance,
        project: task.projectId,
        op: previous ? 'result' : 'create',
        data: previous
          ? { operation: task.operation }
          : { tool, chat, text: task.text, operation: task.operation },
      });
      sessionStorage.removeItem(pendingKey());
      const prepared = task.text ?? result.prepared;
      if (prepared && (task.terminal || result.error) && drafts[result.id] === undefined)
        drafts[result.id] = prepared;
      error = result.error || '';
      if (initial === task.text) initial = '';
      await catalog();
      if (
        current === navigation &&
        project === task.projectId &&
        folders[project]?.sessions.some((s) => s.id === result.id)
      ) {
        creating = false;
        choose(task.projectId, result.id);
      }
    } catch (e) {
      if (e instanceof TypeError || String(e).includes('não confirmado') || previous) {
        uncertain = task;
        error = 'Criação não confirmada. Confira as sessões antes de tentar novamente.';
        if (!previous && online) {
          sending = false;
          await create(task);
        }
      } else {
        sessionStorage.removeItem(pendingKey());
        error = String(e);
      }
    } finally {
      sending = false;
    }
  }
  type Session = {
    id: string;
    tab: number;
    name: string;
    chat: boolean;
    state: string;
    attention: string | null;
  };
  type Folder = {
    name: string;
    workspace: string | null;
    branch: string | null;
    pending: boolean;
    sessions: Session[];
  };
  let { access, logout }: { access: Access; logout: () => void } = $props();
  let folders = $state<Record<string, Folder>>({}),
    project = $state(''),
    target = $state('');
  let folder = $derived(folders[project]),
    session = $derived(folder?.sessions.find((s) => s.id === target));
  let screen = $state('Projetos'),
    online = $state(false),
    clients = $state(0),
    error = $state('');
  let socket: WebSocket | undefined;
  let details = $derived(online && !creating && (!mobile || screen === 'Sessões'));
  function choose(p: string, id = '', manual = true) {
    if (manual) navigation++;
    project = p;
    target = id;
    screen = 'Sessões';
    if (mobile) inspector = '';
    sessionStorage.setItem('last', JSON.stringify([access.instance, p, id]));
  }
  function call<T>(op: string, data: unknown = {}) {
    return request<T>('command', { instance: access.instance, op, project, target, data });
  }
  const catalog = coalesce(
    async () => {
      if (!online) return;
      folders = await call<Record<string, Folder>>('catalog');
      if (!Object.keys(folders).length) show('Projetos');
      if (!folders[project]) {
        const [instance, p, id] = JSON.parse(sessionStorage.getItem('last') || '[]');
        if (instance === access.instance && folders[p]) choose(p, id, false);
        else {
          project = Object.keys(folders)[0] || '';
          target = '';
        }
      }
      if (!session) target = '';
    },
    (e) => (error = String(e)),
  );
  onMount(() => {
    const stored = sessionStorage.getItem(pendingKey());
    if (stored) uncertain = JSON.parse(stored);
    let delay = 500,
      timer: number,
      disposed = false,
      attempt = 0;
    const width = matchMedia('(max-width:740px)');
    function layout() {
      mobile = width.matches;
      if (mobile && screen === 'Sessões') inspector = '';
    }
    layout();
    width.addEventListener('change', layout);
    const viewport = window.visualViewport;
    const resize = () =>
      document.documentElement.style.setProperty('--viewport', (viewport?.height ?? innerHeight) + 'px');
    resize();
    viewport?.addEventListener('resize', resize);
    const retry = () => {
      if (!disposed && !document.hidden) {
        timer = window.setTimeout(connect, delay);
        delay = Math.min(15000, 2 * delay);
      }
    };
    async function connect() {
      const n = ++attempt;
      clearTimeout(timer);
      socket?.close();
      online = false;
      if (document.hidden || disposed) return;
      try {
        await identify();
        if (n !== attempt) return;
        const next = await request<Access>('status');
        if (n !== attempt) return;
        if (next.instance !== access.instance) {
          error = 'A instância mudou. Reabra o Phoenix Web.';
          return;
        }
        const ws = (socket = new WebSocket(location.origin.replace(/^http/, 'ws') + '/api/v1/events'));
        ws.onopen = () => ws.send(token);
        let sequence = 0;
        ws.onmessage = (e) => {
          if (n !== attempt) return;
          const event = JSON.parse(e.data);
          if (event.op) {
            if (event.target === target) terminal?.receive(event);
            return;
          }
          const refresh = !online || event.seq !== sequence + 1;
          sequence = event.seq;
          if (event.files) fileRevision++;
          clients = event.clients;
          viewers = event.viewers;
          online = true;
          delay = 500;
          if (refresh && uncertain) void create(uncertain);
          if (refresh || !event.change || String(event.change) === target.split(':')[0]) revision++;
          if (refresh || !event.change) void catalog();
        };
        ws.onclose = () => {
          if (n === attempt) {
            online = false;
            retry();
          }
        };
      } catch (e) {
        if (n === attempt) {
          if (e instanceof Error && e.message === 'Não autorizado') logout();
          else if (e instanceof Error && e.message.startsWith('Atualização')) error = e.message;
          else retry();
        }
      }
    }
    void connect();
    document.addEventListener('visibilitychange', connect);
    window.addEventListener('online', connect);
    return () => {
      width.removeEventListener('change', layout);
      viewport?.removeEventListener('resize', resize);
      disposed = true;
      attempt++;
      clearTimeout(timer);
      socket?.close();
      document.removeEventListener('visibilitychange', connect);
      window.removeEventListener('online', connect);
    };
  });
</script>

<div class="workspace">
  <header>
    <button class="toggle" aria-expanded={!collapsed} onclick={() => (collapsed = !collapsed)}
      >Projetos</button
    ><img src="/icon-192.png" width="30" alt="" /><strong>Phoenix Web</strong><span>#{access.pid}</span><span
      class="link"
      class:connected={online}
      >{online ? 'Conectado' : 'Reconectando…'} {clients > 1 ? ' · ' + clients + ' conexões' : ''}</span
    >
  </header>
  {#if error}<button class="error" onclick={() => (error = '')}>{error} ×</button>{/if}
  {#if uncertain}<button disabled={!online || sending} onclick={() => create(uncertain)}
      >Consultar criação sem reenviar</button
    >{/if}
  <div class="layout" class:collapsed>
    <aside class:visible={screen === 'Projetos'}>
      <h2>Projetos</h2>
      {#each Object.entries(folders) as [id, f]}
        <button class="row" class:selected={project === id} onclick={() => choose(id)}
          ><small>{f.workspace ?? ''}</small><strong>{f.name}</strong>
          {f.branch || ''}<small
            >{f.sessions.length}
            {f.sessions.length === 1 ? 'sessão' : 'sessões'}{f.pending ? ' · Retomada pendente' : ''}</small
          ></button
        >
      {:else}<p>Nenhum projeto aberto</p>{/each}
      {#if Object.values(folders).some((f) => f.sessions.some((s) => s.attention))}<h2>Atenção</h2>
        {#each Object.entries(folders) as [id, f]}{#each f.sessions.filter((s) => s.attention) as s}
            <button class="row" onclick={() => choose(id, s.id)}
              >{f.name} · {s.name}<small>{s.attention}</small></button
            >
          {/each}{/each}
      {/if}
    </aside>
    <main class:visible={screen === 'Sessões'}>
      {#if details && viewers > 1}<small role="status">{viewers} conexões nesta sessão</small>{/if}
      {#if folder}<div class="tabs">
          {#each folder.sessions as s}<button
              class:selected={s.id === target}
              onclick={() => choose(project, s.id)}
              >{s.name} · {s.tab}{s.chat ? '' : ' / painel ' + s.id.split(':')[0]}<small>{s.state}</small
              ></button
            >{/each}
        </div>
        <div class="toolbar">
          <strong>{folder.name} {folder.branch || ''}</strong><button onclick={() => (creating = !creating)}
            >{creating ? 'Voltar' : '+ Nova sessão'}</button
          >
        </div>
        {#if creating}
          <form
            class="new"
            onsubmit={(e) => {
              e.preventDefault();
              void create();
            }}
          >
            <label
              >Ferramenta <select bind:value={tool}
                >{#each ['PowerShell', 'Codex', 'Claude Code', 'Oh My Pi', 'OpenCode'] as t}<option
                    >{t}</option
                  >{/each}</select
              ></label
            >
            {#if tool !== 'PowerShell'}<label
                >Interface <select bind:value={chat}
                  ><option value={true}>Chat</option><option value={false}>Terminal</option></select
                ></label
              >{/if}
            <textarea rows="4" placeholder="Mensagem inicial opcional" bind:value={initial}></textarea>
            {#if tool === 'PowerShell' || !chat}<p>
                No terminal, confirme o envio quando o programa estiver pronto.
              </p>{/if}
            <button class="primary" disabled={!online || sending}>Criar aba</button>
          </form>
        {:else if session?.chat}
          {#key target}<Chat {call} online={details} {revision} bind:draft={drafts[target]} />{/key}
        {:else if session}
          {#key target}<Terminal
              bind:this={terminal}
              online={details}
              {revision}
              {send}
              bind:draft={drafts[target]}
            />{/key}
        {:else}<div class="empty">
            <h1>{folder.name}</h1>
            <p>{folder.sessions.length ? 'Escolha uma sessão' : 'Nenhuma sessão aberta'}</p>
          </div>{/if}
      {/if}
    </main>
    {#if folder}
      <div class="inspector" class:expanded={inspector} class:visible={['Arquivos', 'Git'].includes(screen)}>
        <div class="toolbar">
          {#each ['Arquivos', 'Git'] as item}<button
              class:selected={inspector === item}
              onclick={() => show(inspector === item ? 'Sessões' : item)}>{item}</button
            >{/each}
        </div>
        {#if inspector}{#key project + inspector}<Inspector
              git={inspector === 'Git'}
              {call}
              {online}
              {fileRevision}
            />{/key}{/if}
      </div>
    {/if}
  </div>
  <nav>
    {#each ['Projetos', 'Sessões', 'Arquivos', 'Git'] as item}<button
        disabled={!folder && item !== 'Projetos'}
        class:selected={screen === item}
        onclick={() => show(item)}>{item}</button
      >{/each}
  </nav>
</div>
