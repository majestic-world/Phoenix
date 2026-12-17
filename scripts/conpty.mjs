// Stage the Microsoft redistributable alongside the x64 Phoenix executable.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { release } from 'node:os';
import { join } from 'node:path';

const [destination, mode] = process.argv.slice(2);
if (!destination) throw new Error('Usage: node scripts/conpty.mjs <destination> [--legacy-only]');
if (mode === '--legacy-only' && (process.platform !== 'win32' || Number(release().split('.')[2]) >= 22000)) {
    process.exit(0);
}

const version = '1.25.261109001';
const packageName = 'microsoft.windows.console.conpty';
const url = `https://api.nuget.org/v3-flatcontainer/${packageName}/${version}/${packageName}.${version}.nupkg`;
const sha256 = bytes => createHash('sha256').update(bytes).digest('hex');
const assets = [
    ['conpty.dll', 'runtimes/win-x64/native/conpty.dll', 'e971856f89748dc3b458125e9afdd79b5e9574a7c937676116d3cbbd3b71f492'],
    ['OpenConsole.exe', 'build/native/runtimes/x64/OpenConsole.exe', 'b17e48b07ef153b420f0a6e178bacd31fb4c3390e21ae746586213fc0719a775'],
];
const missing = assets.filter(([name, , hash]) => {
    try {
        return sha256(readFileSync(join(destination, name))) !== hash;
    } catch (error) {
        if (error.code !== 'ENOENT') throw error;
        return true;
    }
});
if (missing.length) {
    const system = join(process.env.SystemRoot, 'System32');
    const archive = execFileSync(join(system, 'curl.exe'), ['-q', '-fLsS', '--max-time', '60', '--proto', '=https', url], {
        maxBuffer: 12 * 1024 * 1024,
    });
    if (sha256(archive) !== '3d77f535df848e44225c2a8912ac844fecb23f3057732b639f3034b587496f09') {
        throw new Error(`Microsoft ConPTY ${version}: SHA-256 do pacote incorreto`);
    }
    mkdirSync(destination, { recursive: true });
    for (const [name, entry, hash] of missing) {
        const bytes = execFileSync(join(system, 'tar.exe'), ['-xOf', '-', entry], { input: archive, maxBuffer: 4 * 1024 * 1024 });
        if (sha256(bytes) !== hash) throw new Error(`Microsoft ConPTY ${version}: SHA-256 incorreto para ${name}`);
        writeFileSync(join(destination, name), bytes);
    }
}
copyFileSync(new URL('../assets/conpty-LICENSE.txt', import.meta.url), join(destination, 'LICENSE.txt'));
