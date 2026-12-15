<script lang="ts">
 import {onMount} from 'svelte';
 import {request,token,type Access} from './api';
 import './workspace.css';
 import Chat from './Chat.svelte';
 import Terminal from './Terminal.svelte';
 import Inspector from './Inspector.svelte';
 let inspector=$state('');
 function show(name:string){screen=name;inspector=['Arquivos','Git'].includes(name)?name:''}
 let terminal:Terminal|undefined;
 function send(op:string,data:unknown={}){
   if(!socket||socket.readyState!==WebSocket.OPEN)return false;
   socket.send(JSON.stringify({instance:access.instance,op,project,target,data}));return true;
 }
 $effect(()=>{if(online){target;send('watch')}});
 let creating=$state(false),tool=$state('Oh My Pi'),chat=$state(true),initial=$state(''),sending=$state(false),revision=$state(0);
 let drafts=$state<Record<string,string>>({});
 async function create(){
   if(sending||!online)return;
   sending=true;
   const p=project;
   try{
     const result=await call<{id:string,error?:string}>('create',{tool,chat,text:initial,operation:crypto.randomUUID()});
     if(!chat||tool==='PowerShell'||result.error)drafts[result.id]=initial;
     error=result.error||'';initial='';creating=false;await catalog();choose(p,result.id);
   }catch(e){error=String(e)}finally{sending=false}
 }
 type Session={id:string,tab:number,name:string,chat:boolean,state:string,attention:string|null};
 type Folder={name:string,workspace:string|null,branch:string|null,pending:boolean,sessions:Session[]};
 let {access,logout}:{access:Access,logout:()=>void}=$props();
 let folders=$state<Record<string,Folder>>({}), project=$state(''), target=$state('');
 let folder=$derived(folders[project]), session=$derived(folder?.sessions.find(s=>s.id===target));
 let screen=$state('Projetos'),online=$state(false),clients=$state(0),error=$state('');
 let socket:WebSocket|undefined;
 function choose(p:string,id=''){
   project=p;target=id;screen='Sessões';
   sessionStorage.setItem('last',JSON.stringify([access.instance,p,id]));
 }
 function call<T>(op:string,data:unknown={}){return request<T>('command',{instance:access.instance,op,project,target,data})}
 let reading=false,dirty=false;
 async function catalog(){
   dirty=true;if(reading)return;reading=true;
   try{while(dirty){
     dirty=false;folders=await call<Record<string,Folder>>('catalog');
     if(!folders[project]){
       const [instance,p,id]=JSON.parse(sessionStorage.getItem('last')||'[]');
       if(instance===access.instance&&folders[p])choose(p,id);
       else {project=Object.keys(folders)[0]||'';target=''}
     }
     if(!session)target='';
   }}catch(e){error=String(e)}finally{reading=false}
 }
 onMount(()=>{
   let delay=500,timer:number,disposed=false,attempt=0;
   const retry=()=>{if(!disposed&&!document.hidden){timer=window.setTimeout(connect,delay);delay=Math.min(15000,2*delay)}};
   async function connect(){
     const n=++attempt;clearTimeout(timer);socket?.close();online=false;
     if(document.hidden||disposed)return;
     try{
       const next=await request<Access>('status');if(n!==attempt)return;
       if(next.instance!==access.instance){error='A instância mudou. Reabra o Phoenix Web.';return}
       const ws=socket=new WebSocket(location.origin.replace(/^http/,'ws')+'/api/v1/events');
       ws.onopen=()=>ws.send(token);
       ws.onmessage=e=>{
         if(n!==attempt)return;
         const event=JSON.parse(e.data);
         if(event.op){if(event.target===target)terminal?.receive(event);return}
         clients=event.clients;online=true;delay=500;
         if(!event.change||String(event.change)===target.split(':')[0])revision++;
         if(!event.change||session?.chat)void catalog();
       };
       ws.onclose=()=>{if(n===attempt){online=false;retry()}};
     }catch(e){if(n===attempt){if(e instanceof Error&&e.message==='Não autorizado')logout();else retry()}}
   }
   void connect();document.addEventListener('visibilitychange',connect);window.addEventListener('online',connect);
   return ()=>{disposed=true;attempt++;clearTimeout(timer);socket?.close();document.removeEventListener('visibilitychange',connect);window.removeEventListener('online',connect)};
 });
</script>
<div class="workspace">
<header><img src="/icon-192.png" width="30" alt=""><strong>Phoenix Web</strong><span>#{access.pid}</span><span class="link" class:connected={online}>{online?'Conectado':'Reconectando…'} {clients>1?' · '+clients+' conexões':''}</span></header>
{#if error}<button class="error" onclick={()=>error=''}>{error} ×</button>{/if}
<div class="layout">
<aside class:visible={screen==='Projetos'}><h2>Projetos</h2>
{#each Object.entries(folders) as [id,f]}
 <button class="row" class:selected={project===id} onclick={()=>choose(id)}><small>{f.workspace??''}</small><strong>{f.name}</strong> {f.branch||''}<small>{f.sessions.length} {f.sessions.length===1?'sessão':'sessões'}{f.pending?' · Retomada pendente':''}</small></button>
{:else}<p>Nenhum projeto aberto</p>{/each}
{#if Object.values(folders).some(f=>f.sessions.some(s=>s.attention))}<h2>Atenção</h2>
 {#each Object.entries(folders) as [id,f]}{#each f.sessions.filter(s=>s.attention) as s}
 <button class="row" onclick={()=>choose(id,s.id)}>{f.name} · {s.name}<small>{s.attention}</small></button>
 {/each}{/each}
{/if}</aside>
<main class:visible={screen==='Sessões'}>
{#if folder}<div class="tabs">{#each folder.sessions as s}<button class:selected={s.id===target} onclick={()=>choose(project,s.id)}>{s.name} · {s.id.split(':')[0]}<small>{s.state}</small></button>{/each}</div>
 <div class="toolbar"><strong>{folder.name} {folder.branch||''}</strong><button onclick={()=>creating=!creating}>{creating?'Voltar':'+ Nova sessão'}</button></div>
 {#if creating}
 <form class="new" onsubmit={e=>{e.preventDefault();void create()}}>
 <label>Ferramenta <select bind:value={tool}>{#each ['PowerShell','Codex','Claude Code','Oh My Pi','OpenCode'] as t}<option>{t}</option>{/each}</select></label>
 {#if tool!=='PowerShell'}<label>Interface <select bind:value={chat}><option value={true}>Chat</option><option value={false}>Terminal</option></select></label>{/if}
 <textarea rows="4" placeholder="Mensagem inicial opcional" bind:value={initial}></textarea>
 {#if tool==='PowerShell'||!chat}<p>No terminal, confirme o envio quando o programa estiver pronto.</p>{/if}
 <button class="primary" disabled={!online||sending}>Criar aba</button></form>
 {:else if session?.chat}
 {#key target}<Chat {call} {online} {revision} bind:draft={drafts[target]} />{/key}
 {:else if session}
 {#key target}<Terminal bind:this={terminal} {online} {revision} {send} bind:draft={drafts[target]} />{/key}
 {:else}<div class="empty"><h1>{folder.name}</h1><p>{folder.sessions.length?'Escolha uma sessão':'Nenhuma sessão aberta'}</p></div>{/if}
{/if}
</main>
{#if folder}
<div class="inspector" class:expanded={inspector} class:visible={['Arquivos','Git'].includes(screen)}>
<div class="toolbar">{#each ['Arquivos','Git'] as item}<button class:selected={inspector===item} onclick={()=>show(inspector===item?'Sessões':item)}>{item}</button>{/each}</div>
{#if inspector}{#key project+inspector}<Inspector git={inspector==='Git'} {call} {online}/>{/key}{/if}
</div>
{/if}</div>
<nav>{#each ['Projetos','Sessões','Arquivos','Git'] as item}<button class:selected={screen===item} onclick={()=>show(item)}>{item}</button>{/each}</nav>
</div>
