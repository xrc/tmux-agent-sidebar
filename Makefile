# Local development helpers for tmux-agent-sidebar.
# This project does not require Make for CI — CI uses cargo directly.
#
# Recommended fork setup (prevents TPM from overwriting your tree):
#   make install-grok      # link-tpm + release build + Grok hooks
#
# Common usage:
#   make test
#   make install           # link-tpm + release → fork bin/
#   make install-grok      # install + write Grok hook config
#   make hooks-grok        # only write ~/.grok/hooks/tmux-agent-sidebar.json

# Absolute path of this Makefile's directory (the fork checkout).
REPO_ROOT := $(patsubst %/,%,$(dir $(abspath $(lastword $(MAKEFILE_LIST)))))

BIN_NAME       := tmux-agent-sidebar
CARGO          ?= cargo
PLUGIN_DIR     ?= $(HOME)/.tmux/plugins/tmux-agent-sidebar
PLUGIN_BIN     := $(PLUGIN_DIR)/bin/$(BIN_NAME)
RELEASE_BIN    := $(REPO_ROOT)/target/release/$(BIN_NAME)
GROK_HOOKS_DIR ?= $(HOME)/.grok/hooks
GROK_HOOKS     := $(GROK_HOOKS_DIR)/tmux-agent-sidebar.json

# Fork sync: pull hiroppy into local main (see update-main).
UPSTREAM_REMOTE ?= upstream
UPSTREAM_URL    ?= https://github.com/hiroppy/tmux-agent-sidebar.git
UPSTREAM_BRANCH ?= main
ORIGIN_REMOTE   ?= origin
# Set PUSH_MAIN=1 to also `git push origin main` after merging upstream.
PUSH_MAIN       ?= 0

.PHONY: help test test-grok build release \
	check-link link-tpm \
	install install-grok hooks-grok \
	uninstall uninstall-grok uninstall-hooks-grok clean check \
	update-main

# Bare `make` shows this menu (also: make help).
.DEFAULT_GOAL := help

help:
	@echo "Targets:"
	@echo "  make test              Run full cargo test suite"
	@echo "  make test-grok         Run Grok adapter + setup unit tests"
	@echo "  make check             fmt --check + clippy + test (CI-ish)"
	@echo "  make build             Debug cargo build"
	@echo "  make release           Release cargo build (strip + lto)"
	@echo "  make check-link        Verify PLUGIN_DIR is a symlink to this fork"
	@echo "  make link-tpm          Point PLUGIN_DIR at this fork (symlink)"
	@echo "  make install           link-tpm + release → fork bin/"
	@echo "  make install-grok      link-tpm + install + write Grok hooks JSON"
	@echo "  make hooks-grok        Only write ~/.grok/hooks/tmux-agent-sidebar.json"
	@echo "  make update-main       Fetch hiroppy and merge into local main"
	@echo "  make uninstall         Remove local/dev binary from PLUGIN_DIR/bin"
	@echo "  make uninstall-hooks-grok  Remove Grok hooks JSON only"
	@echo "  make uninstall-grok    Remove binary + Grok hooks (dev cleanup)"
	@echo ""
	@echo "Variables:"
	@echo "  REPO_ROOT=$(REPO_ROOT)"
	@echo "  PLUGIN_DIR=$(PLUGIN_DIR)"
	@echo "  GROK_HOOKS_DIR=$(GROK_HOOKS_DIR)"
	@echo "  UPSTREAM_REMOTE=$(UPSTREAM_REMOTE)  UPSTREAM_BRANCH=$(UPSTREAM_BRANCH)"
	@echo "  PUSH_MAIN=$(PUSH_MAIN)  # set PUSH_MAIN=1 to push origin main after update"
	@echo ""
	@$(MAKE) -s check-link 2>/dev/null || true

# ─── TPM symlink ─────────────────────────────────────────────────────

# Exit 0 if PLUGIN_DIR is a symlink whose real path is this repo.
# Exit 1 otherwise (missing, real directory, or symlink elsewhere).
check-link:
	@plugin="$(PLUGIN_DIR)"; \
	repo="$(REPO_ROOT)"; \
	if [ ! -e "$$plugin" ] && [ ! -L "$$plugin" ]; then \
		echo "check-link: PLUGIN_DIR missing: $$plugin"; \
		echo "  fix: make link-tpm"; \
		exit 1; \
	fi; \
	if [ ! -L "$$plugin" ]; then \
		echo "check-link: PLUGIN_DIR is a real directory (TPM-managed clone), not a symlink:"; \
		echo "  $$plugin"; \
		echo "  fix: make link-tpm   # backs up the clone, then links to this fork"; \
		exit 1; \
	fi; \
	target=$$(cd "$$plugin" && pwd -P); \
	if [ "$$target" != "$$repo" ]; then \
		echo "check-link: PLUGIN_DIR points elsewhere:"; \
		echo "  $$plugin → $$target"; \
		echo "  expected → $$repo"; \
		echo "  fix: make link-tpm"; \
		exit 1; \
	fi; \
	echo "check-link: ok  $$plugin → $$repo"

# Replace PLUGIN_DIR with a symlink to this fork so TPM cannot overwrite
# your working tree with the upstream clone. Existing real installs are
# moved to PLUGIN_DIR.bak.<timestamp>. Existing symlinks are replaced.
link-tpm:
	@plugin="$(PLUGIN_DIR)"; \
	repo="$(REPO_ROOT)"; \
	plugins_parent=$$(dirname "$$plugin"); \
	mkdir -p "$$plugins_parent"; \
	if [ -L "$$plugin" ]; then \
		target=$$(cd "$$plugin" && pwd -P 2>/dev/null || true); \
		if [ "$$target" = "$$repo" ]; then \
			echo "link-tpm: already linked  $$plugin → $$repo"; \
			exit 0; \
		fi; \
		echo "link-tpm: replacing symlink (was → $$target)"; \
		rm -f "$$plugin"; \
	elif [ -e "$$plugin" ]; then \
		backup="$$plugin.bak.$$(date +%Y%m%d%H%M%S)"; \
		echo "link-tpm: moving existing install to $$backup"; \
		mv "$$plugin" "$$backup"; \
	fi; \
	ln -s "$$repo" "$$plugin"; \
	echo "link-tpm: linked  $$plugin → $$repo"; \
	echo "  TPM path now uses this fork. Avoid prefix+I for this plugin,"; \
	echo "  or re-run make link-tpm if TPM replaces the symlink."

# ─── Sync with hiroppy (upstream) ─────────────────────────────────────

# Pull hiroppy/tmux-agent-sidebar into local main, then restore the branch
# you were on. Does not merge into your feature branch — do that next:
#   git merge main
#   make install-grok
#
# Requires a clean working tree (commit or stash first).
# Ensures remote "upstream" exists (adds UPSTREAM_URL if missing).
# Optional: make update-main PUSH_MAIN=1  → also push origin main.
update-main:
	@set -e; \
	cd "$(REPO_ROOT)"; \
	if ! git rev-parse --is-inside-work-tree >/dev/null 2>&1; then \
		echo "update-main: not a git repo: $(REPO_ROOT)"; \
		exit 1; \
	fi; \
	if [ -n "$$(git status --porcelain)" ]; then \
		echo "update-main: working tree is dirty — commit or stash first."; \
		git status -sb; \
		exit 1; \
	fi; \
	if ! git remote get-url $(UPSTREAM_REMOTE) >/dev/null 2>&1; then \
		echo "update-main: adding remote $(UPSTREAM_REMOTE) → $(UPSTREAM_URL)"; \
		git remote add $(UPSTREAM_REMOTE) $(UPSTREAM_URL); \
	fi; \
	prev=$$(git branch --show-current); \
	echo "update-main: fetch $(UPSTREAM_REMOTE)..."; \
	git fetch $(UPSTREAM_REMOTE); \
	if ! git show-ref --verify --quiet refs/remotes/$(UPSTREAM_REMOTE)/$(UPSTREAM_BRANCH); then \
		echo "update-main: missing $(UPSTREAM_REMOTE)/$(UPSTREAM_BRANCH) after fetch"; \
		exit 1; \
	fi; \
	echo "update-main: checkout main"; \
	git checkout main; \
	echo "update-main: merge $(UPSTREAM_REMOTE)/$(UPSTREAM_BRANCH) into main"; \
	git merge --no-edit $(UPSTREAM_REMOTE)/$(UPSTREAM_BRANCH); \
	if [ "$(PUSH_MAIN)" = "1" ]; then \
		echo "update-main: push $(ORIGIN_REMOTE) main"; \
		git push $(ORIGIN_REMOTE) main; \
	else \
		echo "update-main: local main updated (not pushed; use PUSH_MAIN=1 to push)"; \
	fi; \
	if [ -n "$$prev" ] && [ "$$prev" != "main" ]; then \
		echo "update-main: return to $$prev"; \
		git checkout "$$prev"; \
		echo ""; \
		echo "Next (on $$prev):"; \
		echo "  git merge main"; \
		echo "  make install-grok"; \
	else \
		echo "update-main: still on main"; \
		echo "Next (feature branch):"; \
		echo "  git checkout <branch>"; \
		echo "  git merge main"; \
		echo "  make install-grok"; \
	fi

# ─── Build / test ────────────────────────────────────────────────────

test:
	$(CARGO) test

test-grok:
	$(CARGO) test --lib adapter::grok
	$(CARGO) test --lib cli::setup
	$(CARGO) test --lib worktree::config

check:
	$(CARGO) fmt --check
	$(CARGO) clippy --all-targets
	$(CARGO) test

build:
	$(CARGO) build

release:
	$(CARGO) build --release

# ─── Install into PLUGIN_DIR ──────────────────────────────────────────

# Ensures PLUGIN_DIR → this fork (via link-tpm), then installs the release
# binary into fork bin/ (same path as PLUGIN_DIR/bin through the symlink).
# On Darwin 24+, re-sign after copy so the kernel does not SIGKILL a
# linker-signed binary that was copied (see AGENTS.md).
#
# link-tpm is included so a single `make install` / `make install-grok`
# is enough on a fresh machine. It is idempotent when already linked;
# a real TPM clone is moved to PLUGIN_DIR.bak.<timestamp> first.
install: link-tpm check-link release
	mkdir -p "$(REPO_ROOT)/bin"
	# When PLUGIN_DIR is a symlink to this fork, PLUGIN_BIN is the same
	# path as the repo bin/ — still fine to cp/overwrite from target/release.
	cp "$(RELEASE_BIN)" "$(REPO_ROOT)/bin/$(BIN_NAME)"
	chmod +x "$(REPO_ROOT)/hook.sh"
	@if [ "$$(uname -s)" = "Darwin" ]; then \
		codesign --force --sign - "$(REPO_ROOT)/bin/$(BIN_NAME)"; \
		echo "signed: $(REPO_ROOT)/bin/$(BIN_NAME)"; \
	fi
	@echo "installed: $(PLUGIN_BIN)  (via fork bin/ under linked PLUGIN_DIR)"
	@"$(PLUGIN_BIN)" version
	@echo "Restart the sidebar (prefix+e toggle off → on) to pick up the binary."

# Prefer the installed plugin binary for `setup` so emitted hook paths match
# what the running sidebar resolves via resolve_hook_script() (PLUGIN_DIR/hook.sh).
hooks-grok: link-tpm check-link
	@SETUP_BIN="$(PLUGIN_BIN)"; \
	if [ ! -x "$$SETUP_BIN" ]; then SETUP_BIN="$(RELEASE_BIN)"; fi; \
	if [ ! -x "$$SETUP_BIN" ]; then \
		echo "error: no binary to run setup (run make install first)"; \
		exit 1; \
	fi; \
	mkdir -p "$(GROK_HOOKS_DIR)"; \
	"$$SETUP_BIN" setup grok > "$(GROK_HOOKS)"; \
	echo "wrote: $(GROK_HOOKS)  (via $$SETUP_BIN)"; \
	echo "In Grok: /hooks then press r (or restart the session)."; \
	echo "Tip: only Grok hooks — ~/.grok/config.toml should have:"; \
	echo "  [compat.claude] / [compat.cursor]  hooks = false"

install-grok: install hooks-grok

# ─── Uninstall ───────────────────────────────────────────────────────

# Remove the binary this Makefile installed into the plugin bin/.
# Does not remove the TPM symlink or the fork checkout.
uninstall:
	@if [ -e "$(PLUGIN_BIN)" ] || [ -L "$(PLUGIN_BIN)" ]; then \
		rm -f "$(PLUGIN_BIN)"; \
		echo "removed: $(PLUGIN_BIN)"; \
	else \
		echo "nothing to remove: $(PLUGIN_BIN) (not present)"; \
	fi
	@echo "Restart the sidebar (prefix+e) so it drops the old binary path."

uninstall-hooks-grok:
	@if [ -e "$(GROK_HOOKS)" ]; then \
		rm -f "$(GROK_HOOKS)"; \
		echo "removed: $(GROK_HOOKS)"; \
		echo "In Grok: /hooks then press r (or restart the session)."; \
	else \
		echo "nothing to remove: $(GROK_HOOKS) (not present)"; \
	fi

# Full local/dev teardown: binary + Grok hooks. Does not cargo clean
# and does not remove the TPM symlink (use rm on PLUGIN_DIR yourself).
uninstall-grok: uninstall uninstall-hooks-grok

clean:
	$(CARGO) clean
