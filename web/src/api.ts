export const token=localStorage.getItem('device')??crypto.getRandomValues(new Uint8Array(32)).reduce((s,b)=>s+b.toString(16).padStart(2,'0'),'');
localStorage.setItem('device',token);
export type Access={instance:string,id:string,pid:number};
export async function request<T>(route:string,body:unknown={}):Promise<T>{
 const r=await fetch('/api/v1/'+route,{method:'POST',headers:{'Content-Type':'application/json',Authorization:'Bearer '+token},body:JSON.stringify(body),cache:'no-store',redirect:'error'});
 if(!r.ok)throw Error(r.status===401?'Não autorizado':r.status===429?'Há outro pedido em andamento. Tente novamente.':(await r.text())||'Ação indisponível');
 return r.json();
}
