export let token = '';
export type Access = { instance: string; id: string; pid: number };
const hex = (bytes: ArrayBuffer) =>
  Array.from(new Uint8Array(bytes), (b) => b.toString(16).padStart(2, '0')).join('');
const algorithm = { name: 'ECDSA', namedCurve: 'P-256' };
async function keyPair() {
  const db = await new Promise<IDBDatabase>((ok, fail) => {
    const open = indexedDB.open('phoenix-web', 1);
    open.onupgradeneeded = () => open.result.createObjectStore('keys');
    open.onsuccess = () => ok(open.result);
    open.onerror = () => fail(open.error);
  });
  try {
    const generated = await crypto.subtle.generateKey(algorithm, false, ['sign', 'verify']);
    return await new Promise<CryptoKeyPair>((ok, fail) => {
      const tx = db.transaction('keys', 'readwrite');
      const store = tx.objectStore('keys');
      const get = store.get('device');
      get.onsuccess = () => {
        if (!get.result) store.add(generated, 'device');
      };
      tx.oncomplete = () => ok(get.result ?? generated);
      tx.onabort = () => fail(tx.error);
    });
  } finally {
    db.close();
  }
}
let keys: Promise<CryptoKeyPair> | undefined;
export async function identify() {
  const version = await fetch('/version', { cache: 'no-store', redirect: 'error' });
  if (!version.ok || (await version.text()) !== import.meta.env.VITE_PHOENIX_BUILD)
    throw Error('Atualização disponível. Copie seus rascunhos e recarregue a página.');
  const pair = await (keys ??= keyPair());
  const challenge = await request<string>('challenge');
  const bytes = new TextEncoder().encode(location.origin + ':' + challenge);
  const signature = await crypto.subtle.sign({ name: 'ECDSA', hash: 'SHA-256' }, pair.privateKey, bytes);
  token = await request<string>('session', {
    challenge,
    signature: hex(signature),
    public: hex(await crypto.subtle.exportKey('raw', pair.publicKey)),
  });
}
export async function request<T>(route: string, body: unknown = {}): Promise<T> {
  const r = await fetch('/api/v1/' + route, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Authorization: 'Bearer ' + token },
    body: JSON.stringify(body),
    cache: 'no-store',
    redirect: 'error',
  });
  if (!r.ok)
    throw Error(
      r.status === 401
        ? 'Não autorizado'
        : r.status === 423
          ? 'Aguardando autorização'
          : r.status === 429
            ? 'Há outro pedido em andamento. Tente novamente.'
            : (await r.text()) || 'Ação indisponível',
    );
  return r.json();
}
