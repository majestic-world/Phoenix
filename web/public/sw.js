self.addEventListener('install', (e) =>
  e.waitUntil(
    caches
      .open(cacheName)
      .then((c) => c.addAll(assets))
      .then(() => self.skipWaiting()),
  ),
);
self.addEventListener('activate', (e) =>
  e.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys.filter((k) => k.startsWith('phoenix-') && k !== cacheName).map((k) => caches.delete(k)),
        ),
      )
      .then(() => self.clients.claim()),
  ),
);
self.addEventListener('fetch', (e) => {
  const url = new URL(e.request.url);
  if (
    e.request.method !== 'GET' ||
    url.origin !== self.location.origin ||
    !assets.includes(url.pathname) ||
    url.search
  )
    return;
  const cached = () => caches.open(cacheName).then((c) => c.match(e.request));
  // Names under /assets/ carry a content hash, so a cached copy never goes stale.
  e.respondWith(
    url.pathname.startsWith('/assets/')
      ? cached().then((hit) => hit ?? fetch(e.request))
      : fetch(e.request).catch(cached),
  );
});
