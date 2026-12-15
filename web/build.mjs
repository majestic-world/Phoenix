import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync, readdirSync, copyFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
process.chdir(fileURLToPath(new URL('.', import.meta.url)));
const hash = (bytes) => createHash('sha256').update(bytes).digest('hex');
const lock = hash(readFileSync('package-lock.json'));
const stamp = 'node_modules/.phoenix';
function npm(args) {
  execFileSync('npm', args, { stdio: 'inherit', shell: process.platform === 'win32' });
}
if (!existsSync(stamp) || readFileSync(stamp, 'utf8') !== lock) {
  npm(['ci', '--ignore-scripts', '--no-fund', '--no-audit']);
  writeFileSync(stamp, lock);
}
process.env.VITE_PHOENIX_BUILD = hash(
  [
    'index.html',
    'package-lock.json',
    'build.mjs',
    '../assets/phoenix.png',
    ...readdirSync('../assets/icons').map((n) => '../assets/icons/' + n),
    ...readdirSync('src').map((n) => 'src/' + n),
    ...readdirSync('public').map((n) => 'public/' + n),
  ]
    .map((n) => n + hash(readFileSync(n)))
    .join(''),
);
npm(['run', 'build']);
const { PNG } = createRequire(import.meta.url)('pngjs');
const src = PNG.sync.read(readFileSync('../assets/phoenix.png'));
function icon(size, left = 0, top = 0, side = src.width) {
  const dest = new PNG({ width: size, height: size });
  for (let y = 0; y < size; y++) {
    const row = (top + Math.floor((y * side) / size)) * src.width;
    for (let x = 0; x < size; x++) {
      const p = (row + left + Math.floor((x * side) / size)) * 4;
      src.data.copy(dest.data, (y * size + x) * 4, p, p + 4);
    }
  }
  return dest;
}
for (const size of [192, 512]) writeFileSync(`dist/icon-${size}.png`, PNG.sync.write(icon(size)));

// iOS supplies its own mask. Crop inside the 256px desktop tile and flatten its corners to graphite.
writeFileSync(
  'dist/apple-touch-icon.png',
  PNG.sync.write(icon(180, 26, 29, 204), { colorType: 2, bgColor: { red: 42, green: 44, blue: 54 } }),
);
for (const name of ['Inter-Regular.ttf', 'JetBrainsMono-Variable.ttf'])
  copyFileSync('../assets/fonts/' + name, 'dist/' + name);
const files = [
  '/',
  ...readdirSync('dist')
    .filter((s) => s !== 'assets' && s !== 'sw.js' && s !== 'index.html')
    .map((n) => '/' + n),
  ...readdirSync('dist/assets').map((n) => '/assets/' + n),
];
const worker = readFileSync('dist/sw.js', 'utf8');
const version = hash(
  worker + files.map((p) => p + hash(readFileSync('dist' + (p === '/' ? '/index.html' : p)))).join(''),
);
writeFileSync(
  'dist/sw.js',
  'const assets=' + JSON.stringify(files) + ', cacheName="phoenix-' + version + '";\n' + worker,
);
writeFileSync('dist/version', process.env.VITE_PHOENIX_BUILD);
