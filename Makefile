.PHONY: build dist deploy deploy-preview dev run check

build:
	node scripts/conpty.mjs "$(or $(CARGO_TARGET_DIR),target)/release/conpty" --legacy-only
	cargo build --release

# Builds the release binary and the installer with step-based output (scripts/dist.mjs).
dist:
	node scripts/dist.mjs

deploy deploy-preview:
	@node scripts/deploy.mjs $(if $(filter deploy-preview,$@),--dry-run)

dev:
	node scripts/conpty.mjs "$(or $(CARGO_TARGET_DIR),target)/debug/conpty" --legacy-only
	cargo run

run:
	node scripts/conpty.mjs "$(or $(CARGO_TARGET_DIR),target)/fast/conpty" --legacy-only
	cargo run --profile fast

check:
	cargo check