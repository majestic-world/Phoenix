import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { closeSync, createReadStream, fstatSync, openSync, readSync } from "node:fs";
import { basename } from "node:path";
import { styleText } from "node:util";

const SEMVER = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/;
const GITHUB_ORIGIN = /^(?:https:\/\/github\.com\/|git@github\.com:|ssh:\/\/git@github\.com\/)([\w.-]+\/[\w.-]+?)(?:\.git)?\/?$/i;
const RELEASE_FIELDS = "tagName,targetCommitish,isDraft,isPrerelease,assets,url,databaseId";
const align4 = (offset) => Math.ceil(offset / 4) * 4;

export function run(program, args, { inherit = false } = {}) {
	const result = spawnSync(program, args, {
		encoding: "utf8",
		stdio: inherit ? "inherit" : ["ignore", "pipe", "pipe"],
		windowsHide: true,
	});
	if (result.error) throw result.error;
	if (result.status !== 0) {
		const details = [result.stderr?.trim(), result.stdout?.trim()].filter(Boolean).join("\n");
		throw new Error(`${program}: ${result.signal ?? `exit ${result.status}`}${details ? `\n${details}` : ""}`);
	}
	return result.stdout?.trim();
}

function parseVersion(text) {
	const match = SEMVER.exec(text);
	if (!match || match[4]?.split(".").some((part) => /^0\d+$/.test(part))) {
		throw new Error(`Versão SemVer inválida: ${text}.`);
	}
	return { core: match.slice(1, 4).map(BigInt), prerelease: Boolean(match[4]) };
}

function supersedes(candidate, latestTag) {
	const latest = parseVersion(latestTag.replace(/^v/, ""));
	for (let i = 0; i < candidate.core.length; i++) {
		if (candidate.core[i] !== latest.core[i]) return candidate.core[i] > latest.core[i];
	}
	return latest.prerelease; // The caller only compares stable candidates.
}

// Read only PE headers and RT_VERSION records; the installer payload is hashed separately.
function readProductVersions(fd, size) {
	const invalid = () => new Error("Recurso de versão PE inválido ou ausente.");
	function read(offset, length) {
		if (offset < 0 || length < 0 || offset + length > size) throw invalid();
		const bytes = Buffer.allocUnsafe(length);
		for (let done = 0; done < length;) {
			const count = readSync(fd, bytes, done, length - done, offset + done);
			if (!count) throw invalid();
			done += count;
		}
		return bytes;
	}

	const dos = read(0, 64);
	if (dos.readUInt16LE(0) !== 0x5a4d) throw invalid();
	const peOffset = dos.readUInt32LE(60);
	const pe = read(peOffset, 24);
	if (pe.readUInt32LE(0) !== 0x4550) throw invalid();
	const sectionCount = pe.readUInt16LE(6);
	const optionalSize = pe.readUInt16LE(20);
	const optional = read(peOffset + 24, optionalSize);
	const magic = optional.length >= 2 && optional.readUInt16LE(0);
	const directories = magic === 0x10b ? 96 : magic === 0x20b ? 112 : 0;
	if (!directories || optionalSize < directories + 24 || optional.readUInt32LE(directories - 4) < 3) {
		throw invalid();
	}
	const resourceRva = optional.readUInt32LE(directories + 16);
	const resourceSize = optional.readUInt32LE(directories + 20);
	if (!resourceRva || !resourceSize) throw invalid();
	const sections = read(peOffset + 24 + optionalSize, sectionCount * 40);
	function rvaToOffset(rva, length) {
		for (let i = 0; i < sections.length; i += 40) {
			const relative = rva - sections.readUInt32LE(i + 12);
			if (relative >= 0 && relative + length <= sections.readUInt32LE(i + 16)) {
				return sections.readUInt32LE(i + 20) + relative;
			}
		}
		throw invalid();
	}
	function resource(offset, length) {
		if (offset + length > resourceSize) throw invalid();
		return read(rvaToOffset(resourceRva + offset, length), length);
	}
	function* entries(offset) {
		const directory = resource(offset, 16);
		const count = directory.readUInt16LE(12) + directory.readUInt16LE(14);
		const table = resource(offset + 16, count * 8);
		for (let i = 0; i < table.length; i += 8) {
			const target = table.readUInt32LE(i + 4);
			yield { id: table.readUInt32LE(i), directory: target >= 0x80000000, offset: target & 0x7fffffff };
		}
	}
	function block(bytes, start, limit) {
		if (start + 6 > limit) throw invalid();
		const end = start + bytes.readUInt16LE(start);
		const type = bytes.readUInt16LE(start + 4);
		let keyEnd = start + 6;
		while (keyEnd + 2 <= end && end <= limit && bytes.readUInt16LE(keyEnd) !== 0) keyEnd += 2;
		if (end > limit || keyEnd + 2 > end) throw invalid();
		const value = align4(keyEnd + 2);
		const length = bytes.readUInt16LE(start + 2) * (type === 1 ? 2 : 1);
		if (length && value + length > end) throw invalid();
		return { key: bytes.toString("utf16le", start + 6, keyEnd), value, length, type, end };
	}
	function* children(bytes, parent) {
		for (let start = align4(parent.value + parent.length); start < parent.end;) {
			const child = block(bytes, start, parent.end);
			yield child;
			start = align4(child.end);
		}
	}

	const versions = new Set();
	for (const type of entries(0)) {
		if (type.id !== 16 || !type.directory) continue; // RT_VERSION
		for (const name of entries(type.offset)) {
			if (!name.directory) throw invalid();
			for (const language of entries(name.offset)) {
				if (language.directory) throw invalid();
				const data = resource(language.offset, 16);
				const length = data.readUInt32LE(4);
				const offset = rvaToOffset(data.readUInt32LE(0), length);
				// VS_VERSIONINFO stores its total length in a WORD.
				const bytes = read(offset, Math.min(length, 0xffff));
				const root = block(bytes, 0, bytes.length);
				if (root.key !== "VS_VERSION_INFO") throw invalid();
				for (const info of children(bytes, root)) {
					if (info.key !== "StringFileInfo") continue;
					for (const table of children(bytes, info)) {
						for (const field of children(bytes, table)) {
							if (field.key === "ProductVersion" && field.type === 1 && field.length) {
								versions.add(bytes.toString("utf16le", field.value, field.value + field.length).replace(/\0+$/, "").trim());
							}
						}
					}
				}
			}
		}
	}
	return versions;
}

async function inspectInstaller(asset, version) {
	const fd = openSync(asset, "r");
	try {
		const file = fstatSync(fd);
		if (!file.isFile() || !file.size) throw new Error(`Instalador inválido: ${asset}.`);
		const versions = readProductVersions(fd, file.size);
		if (versions.size !== 1 || !versions.has(version)) {
			throw new Error(`O instalador não corresponde a ${asset} na versão ${version}.`);
		}
		const hash = createHash("sha256");
		for await (const chunk of createReadStream(asset, { fd, autoClose: false, start: 0 })) hash.update(chunk);
		return { size: file.size, digest: `sha256:${hash.digest("hex")}` };
	} finally {
		closeSync(fd);
	}
}

export async function deploy({ appName, repository, branch = "main", version, tag, asset, build, dryRun = false }) {
	const started = performance.now();
	const git = (...args) => run("git", args);
	const gh = (...args) => run("gh", args);
	const commit = git("rev-parse", "HEAD");
	const semver = parseVersion(version);
	const { prerelease } = semver;
	const name = basename(asset);
	if ((tag !== version && tag !== `v${version}`) || tag.includes("+") || !/^[A-Za-z0-9_-][A-Za-z0-9._-]*$/.test(name)) {
		throw new Error("Use uma tag SemVer sem metadados e um nome de anexo que o GitHub preserve na URL.");
	}
	const branchRef = `refs/heads/${branch}`;
	const tagRef = `refs/tags/${tag}`;
	const repo = `github.com/${repository}`;
	const download = `https://${repo}/releases/download/${tag}/${name}`;
	const channel = prerelease ? "pré-release" : "Latest";
	const create = ["release", "create", tag, asset, "--repo", repo,
		"--target", commit, "--title", `${appName} ${tag}`, "--generate-notes", "--draft"];
	if (prerelease) create.push("--prerelease");

	function assertReleaseCommit() {
		if (git("branch", "--show-current") !== branch || git("rev-parse", "HEAD") !== commit) {
			throw new Error(`Publique a partir da ${branch}, sem trocar de commit durante o build.`);
		}
		if (git("status", "--porcelain", "--untracked-files=all")) {
			throw new Error("Há alterações locais. Faça commit antes de publicar ou use make deploy-preview.");
		}
	}

	function assertRemote() {
		const refs = git("ls-remote", "--refs", "origin", branchRef, tagRef).split(/\r?\n/);
		if (!refs.includes(`${commit}\t${branchRef}`)) {
			throw new Error(`A ${branch} local difere de origin/${branch}. Sincronize os commits antes de publicar.`);
		}
		if (git("tag", "--list", tag) || refs.some((ref) => ref.endsWith(`\t${tagRef}`))) {
			throw new Error(`A tag ${tag} já existe. Use uma nova versão.`);
		}
		// Resolve redirects after a rename, but never publish to a fork.
		const origin = GITHUB_ORIGIN.exec(git("remote", "get-url", "origin"));
		if (!origin) throw new Error("O remoto origin precisa apontar para um repositório do github.com.");
		const info = JSON.parse(gh("repo", "view", `github.com/${origin[1]}`, "--json", "nameWithOwner,latestRelease,viewerPermission"));
		if (info.nameWithOwner !== repository || !["WRITE", "MAINTAIN", "ADMIN"].includes(info.viewerPermission)) {
			throw new Error(`Confira o destino de origin e a permissão de escrita em ${repository}.`);
		}
		const latest = info.latestRelease?.tagName;
		if (!prerelease && latest && !supersedes(semver, latest)) {
			throw new Error(`A versão ${version} precisa superar a release estável ${latest}.`);
		}
	}

	function verifyRelease(draft, installer) {
		// Read Latest itself after promoting a stable release.
		const query = ["release", "view", "--repo", repo, "--json", RELEASE_FIELDS];
		if (draft || prerelease) query.push(tag);
		const release = JSON.parse(gh(...query));
		if (release.tagName !== tag || release.targetCommitish !== commit ||
			release.isDraft !== draft || release.isPrerelease !== prerelease) {
			throw new Error(`A release ${tag} não corresponde ao commit ou canal esperado.`);
		}
		const files = release.assets.filter((file) => file.name === name);
		if (files.length !== 1 || files[0].state !== "uploaded" ||
			files[0].size !== installer.size || files[0].digest !== installer.digest) {
			throw new Error(`O anexo ${name} no GitHub não corresponde ao instalador local. Confira também a versão do gh.`);
		}
		if (!draft && files[0].url !== download) throw new Error(`A URL do anexo publicado difere de ${download}.`);
		return release;
	}

	let step = 0;
	async function perform(label, action) {
		const time = performance.now();
		console.log(`  ${++step}/${dryRun ? 2 : 8}  ${label}`);
		try {
			return await action();
		} finally {
			console.log(styleText("dim", `       ${((performance.now() - time) / 1000).toFixed(1)} s`));
		}
	}

	console.log(`\n  ${styleText("bold", appName)} / ${dryRun ? "Prévia" : "Deploy"} · ${channel}`);
	console.log(`  ${repository} · ${tag} · ${commit.slice(0, 7)}\n`);
	if (!dryRun) {
		await perform("Verificar acesso e destino", () => {
			assertReleaseCommit();
			gh("auth", "status", "--hostname", "github.com", "--active");
			assertRemote();
		});
	}
	await perform("Compilar e gerar instalador", () => run(build[0], build.slice(1), { inherit: true }));
	const installer = await perform("Conferir versão e SHA-256 do instalador", () => inspectInstaller(asset, version));
	console.log(`       ${asset} · ${(installer.size / 1024 ** 2).toFixed(2)} MiB\n       ${installer.digest}`);

	if (!dryRun) {
		await perform(`Conferir ${branch} e tag`, () => {
			assertReleaseCommit();
			assertRemote();
		});
		const url = await perform("Enviar rascunho ao GitHub", () => gh(...create));
		console.log(`       ${url}`);
		const draft = await perform("Verificar anexo no GitHub", () => {
			const release = verifyRelease(true, installer);
			if (release.url !== url) throw new Error("O rascunho encontrado não é o que acabou de ser criado.");
			return release;
		});
		await perform(`Publicar e verificar ${channel}`, () => {
			// Uploads can outlast another release. Recheck before making this draft visible.
			assertRemote();
			gh("api", "--hostname", "github.com", "--method", "PATCH",
				`repos/${repository}/releases/${draft.databaseId}`, "-F", "draft=false",
				"-f", `make_latest=${!prerelease}`, "--silent");
			verifyRelease(false, installer);
		});
		await perform("Sincronizar tag local", () => {
			git("fetch", "--no-tags", "origin", `${tagRef}:${tagRef}`);
			if (git("rev-parse", `${tagRef}^{commit}`) !== commit) {
				throw new Error(`A tag ${tag} não aponta para o commit publicado.`);
			}
		});
	}

	if (dryRun) {
		const args = create.map((arg) => /\s/.test(arg) ? JSON.stringify(arg) : arg);
		console.log(`\n  gh ${args.join(" ")}`);
	}
	const summary = dryRun ? "Prévia concluída. Nada foi publicado." : `Release ${tag} publicada.`;
	console.log(`\n  ${download}\n  ${styleText("green", summary)} · ${((performance.now() - started) / 1000).toFixed(1)} s\n`);
}
