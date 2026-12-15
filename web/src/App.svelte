<script lang="ts">
 import {onMount} from 'svelte';
 import Workspace from './Workspace.svelte';
 import {request,type Access} from './api';
 let access=$state<Access>(), code=$state(''), error=$state(''), name=$state(navigator.platform || 'Navegador');
 let waiting=$state(false);
 async function connect(){
   try{access=await request<Access>('status');code='';error=''}catch(e){if(!code)error=e instanceof TypeError?'Confira o Phoenix no computador e sua conexão com o Tailscale.':''}
 }
 async function pair(){
   waiting=true;error='';
   try{
     code=(await request<{code:string}>('pair',{name})).code;
     const until=Date.now()+90000;
     while(!access && Date.now()<until){await new Promise(r=>setTimeout(r,1200));await connect()}
     if(!access)error='Pedido recusado ou expirado. Solicite acesso novamente.';
   }catch(e){error=String(e)}finally{waiting=false;code=''}
 }
 onMount(()=>{void connect()});
</script>
{#if access}
 <Workspace {access} logout={()=>{access=undefined;error='Acesso encerrado.'}}/>
{:else}
<main class="welcome"><section>
 <img src="/icon-192.png" width="72" alt="">
 <h1>Phoenix Web</h1>
 {#if code}<h2>{code}</h2><p>Confira o código em Preferências → Acesso remoto no computador e autorize este dispositivo.</p>
 {:else}
 <p>Conecte este dispositivo à IDE aberta no computador.</p>
 <label>Nome do dispositivo <input maxlength="40" bind:value={name}></label>
 <button class="primary" disabled={waiting||!name.trim()} onclick={pair}>Solicitar acesso</button>
 {/if}
 {#if error}<p role="alert">{error}</p>{/if}
 <details><summary>Instalar na tela inicial</summary><p>No Android, use Instalar aplicativo no menu do Chrome. No iPhone, abra no Safari e escolha Compartilhar → Adicionar à Tela de Início.</p></details>
</section></main>
{/if}
