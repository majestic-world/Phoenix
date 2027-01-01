import catalogUrl from '../../assets/file-icons/catalog.json?url';
import packUrl from '../../assets/file-icons/icons.svgpack?url';

type Catalog = {
  icons: [number, number][];
  files: Record<string, number>;
  extensions: Record<string, number>;
  folders: Record<string, [number, number]>;
  file: number;
  folder: [number, number];
};
export type FileIcons = (path: string, folder?: boolean) => string;

let pending: Promise<FileIcons> | undefined;

async function load(): Promise<FileIcons> {
  const [catalog, pack] = await Promise.all([
    fetch(catalogUrl).then((r) => r.json() as Promise<Catalog>),
    fetch(packUrl).then((r) => r.arrayBuffer()),
  ]);
  const lower = <T>(map: Record<string, T>) =>
    new Map(Object.entries(map).map(([name, value]) => [name.toLowerCase(), value]));
  const files = lower(catalog.files),
    extensions = lower(catalog.extensions),
    folders = lower(catalog.folders);
  const images = new Map<number, string>();
  function image(id: number) {
    let url = images.get(id);
    if (!url) {
      // Offsets count bytes, not characters.
      const [offset, length] = catalog.icons[id];
      const svg = new TextDecoder().decode(new Uint8Array(pack, offset, length));
      url = 'data:image/svg+xml,' + encodeURIComponent(svg);
      images.set(id, url);
    }
    return url;
  }
  // Same precedence as src/file_icons.rs: parent/name, name, then the longest extension.
  return (path, folder = false) => {
    const parts = path.toLowerCase().split('/');
    const base = parts.at(-1)!;
    const scoped = parts.slice(-2).join('/');
    if (folder) return image((folders.get(scoped) ?? folders.get(base) ?? catalog.folder)[0]);
    let id = files.get(scoped) ?? files.get(base);
    for (let dot = base.indexOf('.'); id === undefined && dot >= 0; dot = base.indexOf('.', dot + 1))
      id = extensions.get(base.slice(dot + 1));
    return image(id ?? catalog.file);
  };
}

/** The desktop's file icons, downloaded the first time a list needs them. */
export function fileIcons() {
  return (pending ??= load().catch((e) => {
    pending = undefined;
    throw e;
  }));
}
