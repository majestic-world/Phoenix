<script lang="ts">
  import { onMount } from 'svelte';
  import { coalesce } from './refresh';
  import { identify, request, token, type Access } from './api';
  import './workspace.css';
  import Chat from './Chat.svelte';
  import Terminal from './Terminal.svelte';
  import Inspector from './Inspector.svelte';
  import Icon from './Icon.svelte';
  import powershell from '../../assets/icons/powershell.svg';
  import codex from '../../assets/icons/codex.svg';
  import claude from '../../assets/icons/claude.svg';
  import omp from '../../assets/icons/omp.svg';
  import opencode from '../../assets/icons/opencode.svg';

  const tools: Record<string, string> = {
    PowerShell: powershell,
    Codex: codex,
    'Claude Code': claude,
    'Oh My Pi': omp,
    OpenCode: opencode,
  };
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
    pending: boolean;
    sessions: Session[];
  };
  let { access, logout }: { access: Access; logout: () => void } = $props();
  let folders = $state<Record<string, Folder>>({}),
    project = $state(''),
    target = $state('');
  let folder = $derived(folders[project]),
    session = $derived(folder?.sessions.find((s) => s.id === target));
  let groups = $derived.by(() => {
    const projects = new Map<string, [string, Folder][]>();
    for (const entry of Object.entries(folders)) {
      const root = entry[1].root;
      const group = projects.get(root);
      if (group) group.push(entry);
      else projects.set(root, [entry]);
    }
    return projects;
  });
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

<div class="workspace" use:fitViewport>
  <header class:ios-standalone={'standalone' in navigator && navigator.standalone === true}>
    <img src="/icon-192.png" width="26" alt="" />
    <strong>Phoenix Web</strong>
    <small title="Processo do Phoenix">#{access.pid}</small>
    <span class="link" class:connected={online} role="status">
      {online ? 'Conectado' : 'Reconectando…'}{clients > 1 ? ' · ' + clients + ' conexões' : ''}
    </span>
  </header>
  {#if error}<button class="error" onclick={() => (error = '')}>{error}<Icon name="close" /></button>{/if}
  {#if uncertain}<button disabled={!online || sending} onclick={() => create(uncertain)}
      >Consultar criação sem reenviar</button
    >{/if}
  <div class="layout" class:collapsed>
    <aside class="dotted" class:visible={screen === 'Projetos'}>
      <h2>Projetos</h2>
      {#each groups as [root, entries] (root)}
        {@const first = entries[0][1]}
        {@const branches = entries.length > 1 || !!first.branch}
        <section class="project">
          {#if first.workspace}<small>{first.workspace}</small>{/if}
          {#if branches}
            <div class="project-name">
              <span class="initial">{first.name.slice(0, 1).toUpperCase()}</span>{first.name}
            </div>
          {/if}
          {#each entries as [id, f] (id)}
            <button
              class="row ghost"
              class:branch={branches}
              class:selected={project === id}
              aria-pressed={project === id}
              onclick={() => choose(id, project === id ? target : '')}
            >
              {#if branches}<Icon name="branch" size={14} />
              {:else}<span class="initial">{f.name.slice(0, 1).toUpperCase()}</span>{/if}
              <span class="truncate">{branches ? f.branch || f.name : f.name}</span>
              {#if f.pending}<Icon name="history" size={14} />{/if}
              <small title={f.sessions.length === 1 ? '1 sessão' : `${f.sessions.length} sessões`}>
                <Icon name="terminal" size={13} />{f.sessions.length}
              </small>
            </button>
            {#if f.pending}<small>Retomada pendente</small>{/if}
          {/each}
        </section>
      {:else}<p class="muted">Nenhum projeto aberto</p>{/each}
      {#if alerts.length}
        <h2 class="attention"><Icon name="bell" />Atenção</h2>
        {#each alerts as { id, f, s }}
          <button class="row ghost alert" onclick={() => choose(id, s.id)}>
            {f.name}{f.branch ? ' / ' + f.branch : ''} · {s.name} #{s.tab}
            <small>{s.attention}</small>
          </button>
        {/each}
      {/if}
    </aside>
    <main class:visible={screen === 'Sessões'}>
      <div class="toolbar">
        <button
          class="ghost icon toggle"
          class:selected={!collapsed}
          title="Projetos"
          aria-label="Projetos"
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
              {#if s.chat}<Icon name="chat" size={15} />
              {:else if tools[s.name]}<img src={tools[s.name]} width="16" height="16" alt="" />
              {:else}<Icon name="terminal" />{/if}
              {s.name}{s.chat ? ' · Chat' : ''}
              <small>#{s.tab}{split ? ' / painel ' + s.id.split(':')[0] : ''}</small>
              {#if unread(s)}<span class="attention"><Icon name="bell" size={14} /></span>{/if}
            </button>
          {/each}
        </div>
        {#if folder}
          <button
            class="ghost new-session"
            title={creating ? 'Voltar' : 'Nova sessão'}
            aria-label={creating ? 'Voltar' : 'Nova sessão'}
            onclick={() => {
              navigation++;
              creating = creating ? '' : project;
            }}
          >
            <Icon name={creating ? 'close' : 'plus'} size={18} /><span
              >{creating ? 'Voltar' : 'Nova sessão'}</span
            >
          </button>
          <button
            class="ghost icon toggle"
            class:selected={!!inspector}
            aria-expanded={!!inspector}
            aria-label="Arquivos e Git"
            title="Arquivos e Git"
            onclick={() => show(inspector ? 'Sessões' : 'Arquivos')}><Icon name="rightPanel" /></button
          >
        {/if}
      </div>
      {#if details && viewers > 1}<small class="notice" role="status">{viewers} conexões nesta sessão</small
        >{/if}
      {#if folder}
        {#if creating}
          <div class="launcher">
            <form
              class="new"
              onsubmit={(e) => {
                e.preventDefault();
                void create();
              }}
            >
              <h2>Nova sessão</h2>
              <label
                >Ferramenta
                <select bind:value={tool}>
                  {#each Object.keys(tools) as t}<option>{t}</option>{/each}
                </select>
              </label>
              {#if tool !== 'PowerShell'}<label
                  >Interface <select bind:value={chat}
                    ><option value={true}>Chat</option><option value={false}>Terminal</option></select
                  ></label
                >{/if}
              <textarea
                rows="4"
                aria-label="Mensagem inicial opcional"
                placeholder="Mensagem inicial opcional"
                bind:value={initial}
              ></textarea>
              {#if tool === 'PowerShell' || !chat}<p>
                  No terminal, confirme o envio quando o programa estiver pronto.
                </p>{/if}
              <button class="primary" disabled={!online || sending || creating !== project}>Criar aba</button>
            </form>
          </div>
        {:else if session?.chat}
          {#key target}<Chat
              {call}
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
            <div class="empty">
              <h1>{folder.name}</h1>
              <p>
                {folder.sessions.length
                  ? 'Escolha uma sessão nas abas ou abra uma nova.'
                  : 'Escolha uma ferramenta para abrir uma sessão.'}
              </p>
              <div class="tools">
                {#each Object.entries(tools) as [name, logo]}
                  <button
                    class="ghost"
                    onclick={() => {
                      tool = name;
                      navigation++;
                      creating = project;
                    }}
                  >
                    <img src={logo} width="32" height="32" alt="" />{name}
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
        </footer>
      {:else}
        <div class="empty">{online ? 'Nenhum projeto aberto' : 'Conectando…'}</div>
      {/if}
    </main>
    {#if folder && inspector}
      <div class="inspector" class:visible={screen === 'Arquivos' || screen === 'Git'}>
        <div class="segments">
          {#each sections.slice(2) as [item, icon]}
            <button
              class="ghost"
              class:selected={inspector === item}
              aria-pressed={inspector === item}
              onclick={() => show(item)}><Icon name={icon} />{item}</button
            >
          {/each}
          <button
            class="ghost icon"
            aria-label="Fechar inspetor"
            title="Fechar inspetor"
            onclick={() => show('Sessões')}
          >
            <Icon name="close" />
          </button>
        </div>
        {#key project + inspector}
          <Inspector git={inspector === 'Git'} projectName={folder.name} {call} {online} {fileRevision} />
        {/key}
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
