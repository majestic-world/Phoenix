<script lang="ts">
 import {onMount} from 'svelte';
 let online=$state(false);
 onMount(async()=>{ online=await fetch('/version').then(r=>r.ok).catch(()=>false); });
</script>
<main class="welcome"><section>
 <img src="/icon-192.png" width="72" alt="">
 <h1>Phoenix Web</h1>
 <p>{online?'Servidor local disponível.':'Não foi possível conectar. Confira o Phoenix no computador e a conexão do Tailscale.'}</p>
 <details><summary>Instalar na tela inicial</summary><p>No Android, use Instalar aplicativo no menu do Chrome. No iPhone, abra no Safari e escolha Compartilhar → Adicionar à Tela de Início.</p></details>
</section></main>
