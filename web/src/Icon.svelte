<script lang="ts" module>
  const paths = {
    leftPanel: 'M3 5q0-2 2-2h14q2 0 2 2v14q0 2-2 2H5q-2 0-2-2ZM9 3v18',
    rightPanel: 'M3 5q0-2 2-2h14q2 0 2 2v14q0 2-2 2H5q-2 0-2-2ZM15 3v18',
    folder: 'M2 6a2 2 0 0 1 2-2h5l3 3h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2Z',
    file: 'M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Zm0 0v6h6M8 13h8M8 17h5',
    tree: 'M3 3v14q0 1 1 1h5M3 6h6m2-3h4l2 2h4v5H11Zm0 12h4l2 2h4v5H11Z',
    branch: 'M6 3v12m0 6a3 3 0 1 0 0-6 3 3 0 1 0 0 6Zm12-12a3 3 0 1 0 0-6 3 3 0 1 0 0 6Zm0 0q0 9-9 9',
    chat: 'M5 3h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H8l-5 3V5a2 2 0 0 1 2-2Z',
    terminal: 'm4 5 7 7-7 7m9 0h7',
    bell: 'M18 9a6 6 0 0 0-12 0q0 6-3 8h18q-3-2-3-8M10 21q2 2 4 0',
    keyboard: 'M2 6h20v13H2Zm4 4h.2m3.8 0h.2m3.8 0h.2m3.8 0h.2M7 15h10',
    width: 'M2 5v14M22 5v14M5 12h14m-10-4-4 4 4 4m6-8 4 4-4 4',
    phone: 'M7 2h10a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2ZM11 19h2',
    plus: 'M12 5v14M5 12h14',
    close: 'm6 6 12 12M6 18 18 6',
    up: 'm5 15 7-7 7 7',
    down: 'm5 9 7 7 7-7',
    right: 'm9 5 7 7-7 7',
    back: 'M20 12H4m7 7-7-7 7-7',
    send: 'M12 20V4m-7 7 7-7 7 7',
    refresh: 'M21 4v6h-6M3 20v-6h6m12-4a9 9 0 0 0-17-2m-1 6a9 9 0 0 0 17 2',
    copy: 'M9 9h12v12H9ZM5 15H3V3h12v2',
    activity: 'M2 12h5l3-9 4 18 3-9h5',
    history: 'M3 4v6h6m-6 0a9 9 0 1 1 1 7m8-10v5l3 2',
  };
</script>

<script lang="ts">
  let { name, size = 16 }: { name: keyof typeof paths; size?: number } = $props();
</script>

<svg
  aria-hidden="true"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.7"
  stroke-linecap="round"
  stroke-linejoin="round"
>
  <path d={paths[name]} />
</svg>
