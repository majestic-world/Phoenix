<script lang="ts">
  import { onMount } from 'svelte';
  import { coalesce } from './refresh';
  import { identify, request, token, type Access } from './api';
  import './workspace.css';
  import Chat from './Chat.svelte';
  import Terminal from './Terminal.svelte';
  import Inspector from './Inspector.svelte';
  import Icon from './Icon.svelte';
  import { tools } from './tools';

  const sections = [
    ['Projetos', 'folder'],
    ['Sessões', 'terminal'],
    ['Arquivos', 'tree'],
    ['Git', 'branch'],
  ] as const;
  let inspector = $state(matchMedia('(min-width: 1200px)').matches ? 'Arquivos' : '');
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
  // A launcher belongs to the project chosen when it opened, not the latest catalog selection.
  let creating = $state(''),
    tool = $state('Oh My Pi'),
    chat = $state(true),
    initial = $state(''),
    sending = $state(false),
    revision = $state(0);
  let drafts = $state<Record<string, string>>({});
  let skills = $state<Record<string, { start: number; value: string }[]>>({});
  type Creation = { operation: string; projectId: string; text?: string; terminal: boolean };
  let uncertain = $state<Creation>();
  let navigation = 0;
  const pendingKey = () => 'creation:' + access.instance;
  async function create(previous?: Creation) {
    if (sending || !online) return;
    if (!previous && (!creating || creating !== project || !folders[creating])) return;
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
      projectId: creating,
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
    alertId: number | null;
  };
  type Folder = {
    root: string;
    name: string;
    workspace: string | null;
    branch: string | null;
    order: number;
    linked: boolean;
    color: number;
    icon: string | null;
    pending: boolean;
    sessions: Session[];
  };
  let { access, logout }: { access: Access; logout: () => void } = $props();
  let folders = $state<Record<string, Folder>>({}),
    project = $state(''),
    target = $state('');
  let folder = $derived(folders[project]),
    session = $derived(folder?.sessions.find((s) => s.id === target));
  // Projects as the desktop rail lists them: workspaces first, then the ones outside any.
  let groups = $derived.by(() => {
    const projects = new Map<string, [string, Folder][]>();
    for (const entry of Object.entries(folders).sort(([, a], [, b]) => a.order - b.order)) {
      const root = entry[1].root;
      const group = projects.get(root);
      if (group) group.push(entry);
      else projects.set(root, [entry]);
    }
    const workspaces: { name: string | null; projects: [string, [string, Folder][]][] }[] = [];
    for (const item of projects) {
      const name = item[1][0][1].workspace;
      if (workspaces.at(-1)?.name !== name || !workspaces.length) workspaces.push({ name, projects: [] });
      workspaces.at(-1)!.projects.push(item);
    }
    return workspaces;
  });
  // Pictures the user gave projects, by file name; each pick has a name of its own.
  let pictures = $state<Record<string, string>>({});
  async function loadPictures() {
    for (const [id, { icon }] of Object.entries(folders)) {
      if (!icon || icon in pictures) continue;
      pictures[icon] = '';
      try {
        const data = await request<string>('command', { instance: access.instance, op: 'icon', project: id });
        pictures[icon] = 'data:image/png;base64,' + data;
      } catch {
        // The initial stays in place; the next catalog tries again.
        delete pictures[icon];
      }
    }
  }
  function ink(color: number) {
    const brightness = 0.299 * (color >> 16) + 0.587 * ((color >> 8) & 255) + 0.114 * (color & 255);
    return brightness > 150 ? '#1a1a1a' : '#fff';
  }
  function startSession() {
    navigation++;
    creating = project;
    screen = 'Sessões';
    if (mobile) inspector = '';
  }
  let strip: HTMLDivElement | undefined = $state();
  $effect(() => {
    if (target && !creating && (!mobile || screen === 'Sessões')) {
      strip?.querySelector('[aria-pressed="true"]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    }
  });
  let screen = $state('Projetos'),
    online = $state(false),
    clients = $state(0),
    error = $state('');
  let socket: WebSocket | undefined;
  let details = $derived(online && !creating && (!mobile || screen === 'Sessões'));
  // Reading a notice is local to this browser tab. Live questions have no alert ID.
  const seenKey = () => 'seen:' + access.instance;
  let seen = $state<Record<string, number>>(JSON.parse(sessionStorage.getItem(seenKey()) || '{}'));
  function unread(s: Session) {
    return s.attention && (s.alertId === null || seen[s.id] !== s.alertId);
  }
  let alerts = $derived.by(() => {
    const pending = [];
    for (const [id, f] of Object.entries(folders)) {
      for (const s of f.sessions) {
        if (unread(s)) pending.push({ id, f, s });
      }
    }
    return pending;
  });
  $effect(() => {
    if (!details || !session?.alertId || !unread(session)) return;
    seen[session.id] = session.alertId;
    sessionStorage.setItem(seenKey(), JSON.stringify(seen));
  });
  function choose(p: string, id = '', manual = true) {
    if (manual) navigation++;
    project = p;
    target = id;
    if (manual) creating = '';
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
      void loadPictures();
      if (creating && !folders[creating]) {
        if (project) {
          project = '';
          target = '';
          show('Projetos');
          error = 'O projeto foi removido. Escolha outro e abra Nova sessão para retomar o rascunho.';
        }
        return;
      }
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
  // Safari can pan the visual viewport after the keyboard has already resized it.
  function fitViewport(node: HTMLElement) {
    const viewport = window.visualViewport;
    if (!viewport) return;
    let frame = 0;
    const sync = () => {
      frame = 0;
      // Leave pinch zoom and panning to the browser.
      const zoomed = viewport.scale !== 1;
      node.style.top = zoomed ? '' : `${viewport.offsetTop}px`;
      node.style.height = zoomed ? '' : `${viewport.height}px`;
    };
    const schedule = () => {
      if (!frame) frame = requestAnimationFrame(sync);
    };
    sync();
    viewport.addEventListener('resize', schedule);
    viewport.addEventListener('scroll', schedule);
    window.addEventListener('resize', schedule);
    return {
      destroy() {
        cancelAnimationFrame(frame);
        viewport.removeEventListener('resize', schedule);
        viewport.removeEventListener('scroll', schedule);
        window.removeEventListener('resize', schedule);
      },
    };
  }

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
      if (mobile && !['Arquivos', 'Git'].includes(screen)) inspector = '';
    }
    layout();
    width.addEventListener('change', layout);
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
      disposed = true;
      attempt++;
      clearTimeout(timer);
      socket?.close();
      document.removeEventListener('visibilitychange', connect);
      window.removeEventListener('online', connect);
    };
  });
</script>

{#snippet link()}
  <span class="link" class:connected={online} role="status">
    {online ? 'Conectado' : 'Reconectando…'}{clients > 1 ? ' · ' + clients + ' conexões' : ''}
  </span>
{/snippet}

{#snippet tile(f: Folder)}
  {#if f.icon && pictures[f.icon]}<img class="tile" src={pictures[f.icon]} alt="" />
  {:else}<span
      class="tile"
      aria-hidden="true"
      style:background={'#' + f.color.toString(16).padStart(6, '0')}
      style:color={ink(f.color)}>{f.name.match(/[\p{L}\p{N}]/u)?.[0].toUpperCase() ?? ''}</span
    >{/if}
{/snippet}

{#snippet counts(id: string, f: Folder)}
  {@const live = f.sessions.filter((s) => s.state !== 'Encerrada').length}
  {@const waiting = alerts.filter((a) => a.id === id).length}
  {#if f.pending}<span title="Retomada pendente"><Icon name="history" size={14} /></span>{/if}
  {#if live}<span class="running" title={live === 1 ? '1 sessão em execução' : `${live} sessões em execução`}
      >{live}</span
    >{/if}
  {#if waiting}<span class="attention"><Icon name="bell" size={13} />{waiting}</span>{/if}
{/snippet}

<div class="workspace" use:fitViewport>
  <header class:ios-standalone={'standalone' in navigator && navigator.standalone === true}>
    <span class="brand"><img src="/icon-192.png" width="24" alt="" />Phoenix</span>
    {@render link()}
  </header>
  {#if error}<button class="error" onclick={() => (error = '')}>{error}<Icon name="close" /></button>{/if}
  {#if uncertain}<button disabled={!online || sending} onclick={() => create(uncertain)}
      >Consultar criação sem reenviar</button
    >{/if}
  <div class="layout" class:collapsed>
    <aside class:visible={screen === 'Projetos'}>
      <div class="brand"><img src="/icon-192.png" width="22" alt="" />Phoenix</div>
      <div class="commands">
        <button class="row ghost" disabled={!folder} onclick={startSession}
          ><Icon name="newSession" />Nova sessão</button
        >
      </div>
      <div class="scroll">
        <h2>Projetos</h2>
        {#each groups as group, index}
          {#if index}<hr />{/if}
          {#if group.name}
            <div class="project-name">
              <Icon name="layers" size={14} /><span class="truncate">{group.name}</span>
              <small>{group.projects.length}</small>
            </div>
          {/if}
          {#each group.projects as [root, entries] (root)}
            {@const [id, first] = entries[0]}
            <section class="project" class:member={!!group.name}>
              {#if entries.length === 1}
                <button
                  class="row ghost"
                  class:selected={project === id}
                  aria-pressed={project === id}
                  onclick={() => choose(id, project === id ? target : '')}
                >
                  {@render tile(first)}
                  <span class="name truncate">{first.name}</span>
                  {@render counts(id, first)}
                  {#if first.branch}<span class="branch truncate">{first.branch}</span>{/if}
                </button>
              {:else}
                <div class="project-name" class:active={entries.some(([id]) => id === project)}>
                  {@render tile(first)}<span class="truncate">{first.name}</span>
                </div>
                {#each entries as [id, f] (id)}
                  <button
                    class="row ghost worktree"
                    class:selected={project === id}
                    aria-pressed={project === id}
                    onclick={() => choose(id, project === id ? target : '')}
                  >
                    <Icon name={f.linked ? 'fork' : f.branch ? 'branch' : 'folder'} size={13} />
                    <span class="name truncate">{f.branch || f.name}</span>
                    {@render counts(id, f)}
                  </button>
                {/each}
              {/if}
            </section>
          {/each}
        {:else}<p class="muted">Nenhum projeto aberto</p>{/each}
        {#if alerts.length}
          <h2 class="attention"><Icon name="bell" size={14} />Atenção</h2>
          {#each alerts as { id, f, s }}
            <button class="row ghost alert" onclick={() => choose(id, s.id)}>
              <span class="truncate">{f.name}{f.branch ? ' / ' + f.branch : ''} · {s.name} #{s.tab}</span>
              <small>{s.attention}</small>
            </button>
          {/each}
        {/if}
      </div>
      <div class="status">{@render link()}<small title="Processo do Phoenix">#{access.pid}</small></div>
    </aside>
    <main class:visible={screen === 'Sessões'}>
      <div class="toolbar">
        <button
          class="ghost icon toggle"
          title={collapsed ? 'Mostrar projetos' : 'Ocultar projetos'}
          aria-label={collapsed ? 'Mostrar projetos' : 'Ocultar projetos'}
          aria-expanded={!collapsed}
          onclick={() => (collapsed = !collapsed)}><Icon name="leftPanel" /></button
        >
        <div class="tabs" bind:this={strip}>
          {#each folder?.sessions ?? [] as s, index (s.id)}
            {@const split =
              !s.chat &&
              (folder.sessions[index - 1]?.tab === s.tab || folder.sessions[index + 1]?.tab === s.tab)}
            <button
              class="ghost tab"
              class:selected={!creating && s.id === target}
              aria-pressed={!creating && s.id === target}
              title={`${s.name} #${s.tab} · ${s.state}`}
              onclick={() => choose(project, s.id)}
            >
              {#if tools[s.name]}<img src={tools[s.name].logo} width="16" height="16" alt="" />
              {:else}<Icon name="terminal" />{/if}
              {s.name}{s.chat ? ' · Chat' : ''}
              <small>#{s.tab}{split ? ' / painel ' + s.id.split(':')[0] : ''}</small>
              {#if unread(s)}<span class="attention"><Icon name="bell" size={14} /></span>{/if}
            </button>
          {/each}
        </div>
        {#if folder}
          <button
            class="ghost icon"
            title={creating ? 'Voltar' : 'Nova sessão'}
            aria-label={creating ? 'Voltar' : 'Nova sessão'}
            onclick={() => {
              if (!creating) return startSession();
              navigation++;
              creating = '';
            }}><Icon name={creating ? 'close' : 'plus'} size={18} /></button
          >
        {/if}
      </div>
      {#if details && viewers > 1}<small class="notice" role="status">{viewers} conexões nesta sessão</small
        >{/if}
      {#if folder}
        {#if creating}
          <div class="launcher">
            <form
              class="new start"
              onsubmit={(e) => {
                e.preventDefault();
                void create();
              }}
            >
              <div class="greeting">
                <img src={tools[tool].logo} width="32" height="32" alt="" />
                <h1>O que vamos criar em {folder.name}?</h1>
              </div>
              <div class="card">
                <textarea
                  rows="4"
                  aria-label="Mensagem inicial opcional"
                  placeholder="Mensagem inicial opcional"
                  bind:value={initial}
                ></textarea>
                <div class="options">
                  <select aria-label="Ferramenta" bind:value={tool}>
                    {#each Object.keys(tools) as t}<option>{t}</option>{/each}
                  </select>
                  {#if tool !== 'PowerShell'}<select aria-label="Interface" bind:value={chat}
                      ><option value={true}>Chat</option><option value={false}>Terminal</option></select
                    >{/if}
                  <button class="primary" disabled={!online || sending || creating !== project}
                    >Criar aba</button
                  >
                </div>
              </div>
              {#if tool === 'PowerShell' || !chat}<p>
                  No terminal, confirme o envio quando o programa estiver pronto.
                </p>{/if}
            </form>
          </div>
        {:else if session?.chat}
          {#key target}<Chat
              {call}
              name={session.name}
              online={details}
              {revision}
              bind:draft={drafts[target]}
              bind:skills={skills[target]}
            />{/key}
        {:else if session}
          {#key target}<Terminal
              bind:this={terminal}
              {call}
              online={details}
              {revision}
              {send}
              bind:draft={drafts[target]}
            />{/key}
        {:else}
          <div class="launcher">
            <div class="start">
              <div class="greeting">
                <img src="/icon-192.png" width="36" alt="" />
                <h1>O que vamos criar em {folder.name}?</h1>
                <p>
                  {folder.sessions.length
                    ? 'Escolha uma sessão nas abas ou abra uma nova.'
                    : 'Escolha o terminal ou agente.'}
                </p>
              </div>
              <div class="choices">
                {#each Object.entries(tools) as [name, { logo, command }]}
                  <button
                    class="ghost"
                    onclick={() => {
                      tool = name;
                      startSession();
                    }}
                  >
                    <img src={logo} width="18" height="18" alt="" />{name}<small>{command}</small>
                    <Icon name="right" size={14} />
                  </button>
                {/each}
              </div>
            </div>
          </div>
        {/if}
        <footer>
          <Icon name="folder" size={14} /><span class="truncate">{folder.name}</span>
          {#if folder.branch}<Icon name="right" size={11} /><Icon name="branch" size={13} /><span
              class="truncate">{folder.branch}</span
            >{/if}
          {#if session && !creating}<span class="state"
              ><Icon name="activity" size={14} />{session.state}</span
            >{/if}
          {@render link()}
        </footer>
      {:else}
        <div class="empty">{online ? 'Nenhum projeto aberto' : 'Conectando…'}</div>
      {/if}
    </main>
    {#if folder && inspector}
      <div class="inspector" class:visible={screen === 'Arquivos' || screen === 'Git'}>
        {#key project + inspector}
          <Inspector git={inspector === 'Git'} projectName={folder.name} {call} {online} {fileRevision} />
        {/key}
      </div>
    {/if}
    {#if folder}
      <div class="rail" role="group" aria-label="Painéis laterais">
        {#each sections.slice(2) as [item, icon]}
          <button
            class="ghost icon"
            class:selected={inspector === item}
            title={item}
            aria-label={item}
            aria-expanded={inspector === item}
            onclick={() => show(inspector === item ? 'Sessões' : item)}><Icon name={icon} size={18} /></button
          >
        {/each}
      </div>
    {/if}
  </div>
  <nav>
    {#each sections as [item, icon]}
      <button
        class="ghost"
        disabled={!folder && item !== 'Projetos'}
        class:selected={screen === item}
        aria-pressed={screen === item}
        onclick={() => show(item)}><Icon name={icon} size={18} />{item}</button
      >
    {/each}
  </nav>
</div>
