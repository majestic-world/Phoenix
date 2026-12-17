.PHONY: build dist deploy deploy-preview dev run check

build:
	node scripts/conpty.mjs "$(or $(CARGO_TARGET_DIR),target)/release/conpty" --legacy-only
	cargo build --release

# Builds the release binary and the installer with step-based output (scripts/dist.mjs).
dist:
	node scripts/dist.mjs

deploy deploy-preview:
	@pwsh -NoProfile -NonInteractive -File scripts/deploy.ps1 $(if $(filter deploy-preview,$@),-DryRun)

dev:
	node scripts/conpty.mjs "$(or $(CARGO_TARGET_DIR),target)/debug/conpty" --legacy-only
	cargo run

run:
	node scripts/conpty.mjs "$(or $(CARGO_TARGET_DIR),target)/fast/conpty" --legacy-only
	cargo run --profile fast

check:
	cargo check