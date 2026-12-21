import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { deploy, run } from "../skills/phoenix-pipeline-deploy/scripts/github-release.mjs";

try {
	const { values } = parseArgs({ options: { "dry-run": { type: "boolean" } } });
	process.chdir(fileURLToPath(new URL("../", import.meta.url)));
	const metadata = JSON.parse(run("cargo", ["metadata", "--locked", "--no-deps", "--format-version", "1"]));
	const version = metadata.packages.find(({ name }) => name === "phoenix")?.version;
	if (!version) throw new Error("Pacote phoenix não encontrado no Cargo.toml.");

	// Installed clients compare the entire download URL, including the tag and basename.
	await deploy({
		appName: "Phoenix IDE",
		repository: "majestic-world/Phoenix",
		version,
		tag: version,
		asset: "dist/Phoenix.Installer.exe",
		build: [process.execPath, "scripts/dist.mjs", "--deploy"],
		dryRun: values["dry-run"],
	});
} catch (error) {
	console.error(`\n  Falha: ${error.message}`);
	process.exitCode = 1;
}
