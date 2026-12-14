.PHONY: build dist deploy deploy-preview dev run check

build:
	cargo build --release

# Builds the release binary and the installer with step-based output (scripts/dist.mjs).
dist:
	node scripts/dist.mjs

deploy deploy-preview:
	@pwsh -NoProfile -NonInteractive -File scripts/deploy.ps1 $(if $(filter deploy-preview,$@),-DryRun)

dev:
	cargo run

run:
	cargo run --profile fast

check:
	cargo check