<script lang="ts">
  import { onMount } from 'svelte';
  import Workspace from './Workspace.svelte';
  import { identify, request, type Access } from './api';
  let access = $state<Access>(),
    code = $state(''),
    error = $state(''),
    name = $state(navigator.platform || 'Navegador');
  let waiting = $state(false);
  async function connect() {
    try {
      if (!code) await identify();
      access = await request<Access>('status');
      code = '';
      error = '';
    } catch (e) {
      if (code && e instanceof Error && e.message === 'Não autorizado')
        throw Error('Pedido recusado ou expirado.');
      if (!code)
        error =
          e instanceof TypeError
            ? 'Confira o Phoenix no computador e sua conexão com o Tailscale.'
            : e instanceof Error && e.message !== 'Não autorizado'
              ? e.message
              : '';
    }
  }
  async function pair() {
    waiting = true;
    error = '';
    try {
      await identify();
      code = (await request<{ code: string }>('pair', { name })).code;
      const until = Date.now() + 90000;
      while (!access && Date.now() < until) {
        await new Promise((r) => setTimeout(r, 1200));
        await connect();
      }
      if (!access) error = 'Pedido recusado ou expirado. Solicite acesso novamente.';
    } catch (e) {
      error = String(e);
    } finally {
      waiting = false;
      code = '';
    }
  }
  onMount(() => {
    void connect();
    const retry = () => {
      if (!access && !waiting) void connect();
    };
    window.addEventListener('online', retry);
    return () => window.removeEventListener('online', retry);
  });
</script>

{#if access}
  <Workspace
    {access}
    logout={() => {
      access = undefined;
      error = 'Acesso encerrado.';
    }}
  />
{:else}
  <main class="welcome">
    <section>
      <h1><img src="/icon-192.png" width="44" alt="" />Phoenix Web</h1>
      {#if code}<h2>{code}</h2>
        <p>Confira o código em Preferências → Acesso remoto no computador e autorize este dispositivo.</p>
        <p>
          O terminal permite executar comandos com as permissões da sua conta do Windows. Autorize apenas
          dispositivos de confiança.
        </p>
      {:else}
        <p>Conecte este dispositivo à IDE aberta no computador.</p>
        <form
          onsubmit={(e) => {
            e.preventDefault();
            void pair();
          }}
        >
          <label>Nome do dispositivo <input maxlength="40" bind:value={name} /></label>
          <button class="primary" disabled={waiting || !name.trim()}>Solicitar acesso</button>
        </form>
      {/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <details>
        <summary>Instalar na tela inicial</summary>
        <p>
          No Android, use Instalar aplicativo no menu do Chrome. No iPhone, abra no Safari e escolha
          Compartilhar → Adicionar à Tela de Início.
        </p>
      </details>
    </section>
  </main>
{/if}
