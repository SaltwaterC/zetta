CARGO ?= cargo
ENV ?= env
INSTALL ?= install
DESTDIR ?=
SERIAL ?= 1
HTTP ?= 1
TFTP ?= 1
TFTP_SERVER ?= $(TFTP)
TFTP_CLIENT ?= $(TFTP)
NOTIFY ?= 1
CLIPBOARD ?= 1
SYNTAX_HIGHLIGHTING ?= 1
ZMUX ?= 1
SESSION_PERSISTENCE ?= 1
WORKTREE ?= 1
ZPAGER ?= 1
SELF_UPDATE ?= 1
ZOSH ?= 1
ZOSH_CLIENT ?= $(ZOSH)
ZOSH_SERVER ?= $(ZOSH)
X11 ?= 0
RELEASE ?= 0
# Linux: whether `make install` grants the TFTP server cap_net_bind_service.
# Left empty, a root install grants it and a user-local install only checks
# for it, so installing never asks for a sudo password; set it to 1 to grant
# it on a user-local install too (through sudo), or 0 to skip the step.
SETCAP ?=

ifneq ($(OS),Windows_NT)
UNAME_S := $(shell uname -s)
IS_ROOT := $(shell test "$$(id -u)" -eq 0 && echo 1)
else
UNAME_S :=
IS_ROOT :=
endif
ifeq ($(UNAME_S),Darwin)
ifeq ($(IS_ROOT),1)
PREFIX ?= /usr/local
MAC_APPLICATIONS_DIR ?= /Applications
else
PREFIX ?= $(HOME)/.local
MAC_APPLICATIONS_DIR ?= $(HOME)/Applications
endif
else ifeq ($(UNAME_S),Linux)
ifeq ($(IS_ROOT),1)
PREFIX ?= /usr
else
PREFIX ?= $(HOME)/.local/zetta.app
endif
else
PREFIX ?= /usr
endif

ifneq ($(filter 1 true yes on,$(strip $(RELEASE))),)
BUILD_PROFILE := release
CARGO_PROFILE_ARGS := --release
else
BUILD_PROFILE := debug
CARGO_PROFILE_ARGS :=
endif
BUILD_TARGET_DIR := target/$(BUILD_PROFILE)

# These packages are intentionally standalone Cargo workspaces rather than
# members of Zetta's root package. Keep them in the top-level checks so a
# change under crates/ cannot silently skip formatting or tests.
ZETTA_CRATE_DIRS := \
	crates/alacritty_terminal \
	crates/console-server \
	crates/block \
	crates/proc-macro-error2 \
	crates/gpui_linux \
	crates/gpui_macos \
	crates/gpui_platform \
	crates/gpui_windows \
	crates/terminal \
	crates/terminal_view \
	crates/zetta_cli_help \
	crates/zetta_layout \
	crates/zetta_profiles \
	crates/zetta_release \
	crates/zetta_sync \
	crates/zntfy \
	crates/zclip \
	crates/ztftp \
	crates/zhttp \
	crates/zwt \
	crates/zpager \
	crates/wslx \
	crates/zmux \
	crates/zosh \
	crates/zosh/server \
	tools/shitty-adapter
# These standalone test workspaces have checked-in lockfiles. The other local
# platform crates are included in formatting coverage but do not have an
# independent locked test graph.
ZETTA_TEST_CRATE_DIRS := \
	crates/alacritty_terminal \
	crates/console-server \
	crates/proc-macro-error2 \
	crates/terminal \
	crates/zetta_cli_help \
	crates/zetta_layout \
	crates/zetta_profiles \
	crates/zetta_release \
	crates/zetta_sync \
	crates/zntfy \
	crates/zclip \
	crates/ztftp \
	crates/zhttp \
	crates/zwt \
	crates/zpager \
	crates/wslx \
	crates/zmux \
	crates/zosh \
	crates/zosh/server

# The block fork links Apple's native Blocks runtime in its tests. Other
# hosts need a separately installed libBlocksRuntime to run that suite.
ifeq ($(UNAME_S),Darwin)
ZETTA_TEST_CRATE_DIRS += crates/block
endif

ifeq ($(OS),Windows_NT)
CARGO_BUILD_JOBS ?= $(shell powershell.exe -NoProfile -Command "[Environment]::ProcessorCount")
else ifeq ($(UNAME_S),Darwin)
CARGO_BUILD_JOBS ?= $(shell sysctl -n hw.ncpu)
else ifeq ($(UNAME_S),Linux)
CARGO_BUILD_JOBS ?= $(shell nproc)
else
CARGO_BUILD_JOBS ?= $(shell getconf _NPROCESSORS_ONLN 2>/dev/null || echo 1)
endif
CARGO_BUILD_JOBS := $(strip $(CARGO_BUILD_JOBS))
ifeq ($(CARGO_BUILD_JOBS),)
CARGO_BUILD_JOBS := 1
endif

# Standalone crates have independent Cargo and libtest worker pools. Bound all
# three levels during tests rather than multiplying the host's CPU count by
# every crate, especially when several are compiling and starting shells.
TEST_CRATE_JOBS ?= 2
TEST_BUILD_JOBS ?= 4
TEST_THREADS ?= 8

# Set any of SERIAL, HTTP, TFTP, TFTP_SERVER, TFTP_CLIENT, NOTIFY, CLIPBOARD,
# SYNTAX_HIGHLIGHTING, ZMUX, SESSION_PERSISTENCE, WORKTREE, ZPAGER, ZOSH, ZOSH_CLIENT,
# ZOSH_SERVER, or SELF_UPDATE to 0, false, no, or off to omit that capability from the built
# binary. ZOSH is a shorthand for disabling both Zosh components.
# TFTP is a convenient shorthand for disabling both the server and client.
# Linux and FreeBSD default to Wayland; set X11=1 to include the X11 backend.
tool_enabled = $(if $(filter 0 false no off,$(strip $(1))),,1)

# The capability features are the same whatever the target is; only the
# windowing backend differs. Keeping them in their own list is what lets the
# cross-check targets below build a feature set for a platform that is not the
# host, without restating which capabilities are on.
CAPABILITY_FEATURES :=
ifneq ($(call tool_enabled,$(SERIAL)),)
CAPABILITY_FEATURES += serial-console
endif
ifneq ($(call tool_enabled,$(HTTP)),)
CAPABILITY_FEATURES += http-server
endif
ifneq ($(call tool_enabled,$(TFTP_SERVER)),)
CAPABILITY_FEATURES += tftp-server
endif
ifneq ($(call tool_enabled,$(TFTP_CLIENT)),)
CAPABILITY_FEATURES += tftp-client
endif
ifneq ($(call tool_enabled,$(NOTIFY)),)
CAPABILITY_FEATURES += notifications
endif
ifneq ($(call tool_enabled,$(CLIPBOARD)),)
CAPABILITY_FEATURES += clipboard
endif
ifneq ($(call tool_enabled,$(SYNTAX_HIGHLIGHTING)),)
CAPABILITY_FEATURES += syntax-highlighting
endif
ifneq ($(call tool_enabled,$(ZMUX)),)
CAPABILITY_FEATURES += zmux
endif
ifneq ($(call tool_enabled,$(ZMUX)),)
ifneq ($(call tool_enabled,$(SESSION_PERSISTENCE)),)
CAPABILITY_FEATURES += session-persistence
endif
endif
ifneq ($(call tool_enabled,$(WORKTREE)),)
CAPABILITY_FEATURES += worktree
endif
ifneq ($(call tool_enabled,$(ZPAGER)),)
CAPABILITY_FEATURES += zpager
endif
ifneq ($(call tool_enabled,$(ZOSH_CLIENT)),)
CAPABILITY_FEATURES += zosh-client
endif
ifneq ($(call tool_enabled,$(ZOSH_SERVER)),)
CAPABILITY_FEATURES += zosh-server
endif
ifneq ($(call tool_enabled,$(SELF_UPDATE)),)
CAPABILITY_FEATURES += self-update
endif

ifeq ($(OS),Windows_NT)
PLATFORM_FEATURES := windows-gui
else ifeq ($(UNAME_S),Darwin)
PLATFORM_FEATURES :=
else ifneq ($(filter Linux FreeBSD,$(UNAME_S)),)
PLATFORM_FEATURES := wayland
else
PLATFORM_FEATURES :=
endif
ifneq ($(call tool_enabled,$(X11)),)
ifneq ($(filter Linux FreeBSD,$(UNAME_S)),)
PLATFORM_FEATURES += x11
endif
endif

BUILD_FEATURES := $(PLATFORM_FEATURES) $(CAPABILITY_FEATURES)

export SERIAL HTTP TFTP TFTP_SERVER TFTP_CLIENT NOTIFY CLIPBOARD SYNTAX_HIGHLIGHTING ZMUX SESSION_PERSISTENCE WORKTREE ZPAGER ZOSH ZOSH_CLIENT ZOSH_SERVER SELF_UPDATE X11
export CARGO_BUILD_JOBS

export CARGO

ifeq ($(OS),Windows_NT)
# Native build scripts fingerprint the Visual Studio environment. Route every
# Cargo command through one initializer so lint, test, and build share cache
# entries instead of alternately invalidating them.
CARGO_RUN := powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$(CURDIR)/scripts/cargo-windows.ps1"
TEST_CARGO_RUN := CARGO_BUILD_JOBS=$(TEST_BUILD_JOBS) RUST_TEST_THREADS=$(TEST_THREADS) $(CARGO_RUN)
else
CARGO_RUN := $(CARGO)
TEST_CARGO_RUN := CARGO_BUILD_JOBS=$(TEST_BUILD_JOBS) RUST_TEST_THREADS=$(TEST_THREADS) nice -n 10 $(CARGO_RUN)
endif

APP_ID := Zetta
BINDIR := $(DESTDIR)$(PREFIX)/bin
DATADIR := $(DESTDIR)$(PREFIX)/share
APPLICATIONS_DIR := $(DATADIR)/applications
ICON_128_DIR := $(DATADIR)/icons/hicolor/128x128/apps
ICON_512_DIR := $(DATADIR)/icons/hicolor/512x512/apps
VERSION := $(shell sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
MAC_BUNDLE := $(DESTDIR)$(MAC_APPLICATIONS_DIR)/$(APP_ID).app
MAC_RUNTIME_BUNDLE := $(MAC_APPLICATIONS_DIR)/$(APP_ID).app
MAC_CLI_DIR := $(DESTDIR)$(PREFIX)/bin
MAC_CLI_PATH := $(MAC_CLI_DIR)/zetta
MAC_ZMUX_CLI_PATH := $(MAC_CLI_DIR)/zmux
MAC_ZWT_CLI_PATH := $(MAC_CLI_DIR)/zwt
MAC_ZPAGER_CLI_PATH := $(MAC_CLI_DIR)/zpager
MAC_ZNTFY_CLI_PATH := $(MAC_CLI_DIR)/zntfy
MAC_ZTFTP_CLI_PATH := $(MAC_CLI_DIR)/ztftp
MAC_ZHTTP_CLI_PATH := $(MAC_CLI_DIR)/zhttp
MAC_ZOSH_CLI_PATH := $(MAC_CLI_DIR)/zosh
MAC_ZOSH_SERVER_PATH := $(MAC_CLI_DIR)/zosh-server
LINUX_USER_INSTALL := $(if $(and $(filter Linux,$(UNAME_S)),$(IS_ROOT)),,1)
LINUX_USER_DATA_DIR := $(DESTDIR)$(HOME)/.local/share
LINUX_USER_BIN_DIR := $(DESTDIR)$(HOME)/.local/bin
LINUX_USER_DESKTOP_DIR := $(LINUX_USER_DATA_DIR)/applications
LINUX_USER_CLI_PATH := $(LINUX_USER_BIN_DIR)/zetta
LINUX_USER_ZWT_PATH := $(LINUX_USER_BIN_DIR)/zwt
LINUX_USER_ZPAGER_PATH := $(LINUX_USER_BIN_DIR)/zpager
LINUX_USER_ZNTFY_PATH := $(LINUX_USER_BIN_DIR)/zntfy
LINUX_USER_ZTFTP_PATH := $(LINUX_USER_BIN_DIR)/ztftp
LINUX_USER_ZHTTP_PATH := $(LINUX_USER_BIN_DIR)/zhttp
LINUX_USER_ZOSH_PATH := $(LINUX_USER_BIN_DIR)/zosh

WINDOWS_ZWT_ARGS := $(if $(call tool_enabled,$(WORKTREE)), -SourceZwtBinary "$(BUILD_TARGET_DIR)/zwt.exe",)
WINDOWS_ZPAGER_ARGS := $(if $(call tool_enabled,$(ZPAGER)), -SourcePagerBinary "$(BUILD_TARGET_DIR)/zpager.exe",)
WINDOWS_CLIP_ARGS := $(if $(call tool_enabled,$(CLIPBOARD)), -SourceCopyBinary "$(BUILD_TARGET_DIR)/zcopy.exe" -SourcePasteBinary "$(BUILD_TARGET_DIR)/zpaste.exe",)
WINDOWS_HTTP_ARGS := $(if $(call tool_enabled,$(HTTP)), -SourceHttpBinary "$(BUILD_TARGET_DIR)/zhttp.exe",)
WINDOWS_TFTP_ARGS := $(if $(or $(call tool_enabled,$(TFTP_SERVER)),$(call tool_enabled,$(TFTP_CLIENT))), -SourceTftpBinary "$(BUILD_TARGET_DIR)/ztftp.exe",)
WINDOWS_NOTIFY_ARGS := $(if $(call tool_enabled,$(NOTIFY)), -SourceNotifyBinary "$(BUILD_TARGET_DIR)/zntfy.exe",)
WINDOWS_ZOSH_ARGS := $(if $(call tool_enabled,$(ZOSH_CLIENT)), -SourceZoshBinary "$(BUILD_TARGET_DIR)/zosh.exe",)$(if $(call tool_enabled,$(ZOSH_SERVER)), -SourceZoshServerBinary "$(BUILD_TARGET_DIR)/zosh-server.exe",)
WINDOWS_ZMUX_ARGS := $(if $(call tool_enabled,$(ZMUX)),, -MuxDisabled)
WINDOWS_ZMUX_UPGRADE_ARGS := $(if $(call tool_enabled,$(ZMUX)), -UpgradeMux,)

.PHONY: all build fmt test test-scroll lint check-platforms check-features \
	check-linux check-windows check-macos \
	clippy-platforms clippy-features clippy-linux clippy-windows clippy-macos \
	can-check-linux can-check-windows can-check-macos conformance-windows \
	validate-windows \
	install install-binary install-capabilities check-capabilities install-assets \
	install-user-path uninstall package \
	uninstall-binary uninstall-assets uninstall-user-path refresh-desktop-caches upgrade-mux clean

all: fmt lint test build

# Parallel execution helper: runs command for each item in $(1), collects results
# Usage: $(call parallel_for,items,command_template,description,optional_job_limit)
# command_template should use $$item for the current item
#
# Each item's [OK]/[FAIL] line is printed the moment it finishes, followed by
# how many are unfinished (including queued items), and by their names once
# three or fewer remain,
# so an item that hangs is named on screen instead of stalling the whole call
# silently. Every 30 seconds, active items and their elapsed times are reported.
# Captured output is printed at the end only if an item failed. A worker's
# status file is its completion signal; publish it even when its command fails,
# and have the parent recover a status if a worker exits unexpectedly. [DONE]
# comes after result reporting and temporary-file cleanup, not just reaping.
# The recipe and its children are noninteractive; disconnect console stdin so
# a Git Bash shell cannot linger or consume input after its background jobs.
define parallel_for
	@exec </dev/null; \
	items="$(1)"; \
	cmd_template='$(2)'; \
	desc="$(strip $(3))"; \
	max_jobs="$(4)"; \
	if [ -n "$$max_jobs" ] && ! [ "$$max_jobs" -gt 0 ] 2>/dev/null; then \
		echo "Parallel job limit must be a positive integer" >&2; exit 2; \
	fi; \
	tmpdir=$$(mktemp -d); \
	trap 'rm -rf "$$tmpdir"' EXIT; \
	pids=""; \
	idx=0; \
	last_report=$$(date +%s); \
	recover_dead_workers() { \
		worker_idx=0; \
		for worker_pid in $$pids; do \
			worker_idx=$$((worker_idx + 1)); \
			report_idx=$$worker_idx; \
			f="$$tmpdir/name.$$report_idx"; \
			[ -f "$$f" ] || continue; \
			[ -f "$$tmpdir/status.$$report_idx" ] && continue; \
			if ! kill -0 "$$worker_pid" 2>/dev/null; then \
				if wait "$$worker_pid" 2>/dev/null; then worker_status=0; else worker_status=$$?; fi; \
				if [ ! -f "$$tmpdir/status.$$report_idx" ]; then \
					echo 1 >"$$tmpdir/status.$$report_idx.tmp"; \
					mv "$$tmpdir/status.$$report_idx.tmp" "$$tmpdir/status.$$report_idx"; \
					worker_name=$$(cat "$$f"); \
					printf "  [FAIL] %s (worker exited without a status file; exit %s)\n" "$$worker_name" "$$worker_status"; \
				fi; \
			fi; \
		done; \
	}; \
	report_running() { \
		now=$$(date +%s); \
		[ $$((now - last_report)) -ge 30 ] || return 0; \
		running=""; \
		for f in "$$tmpdir"/name.*; do \
			[ -f "$$f" ] || continue; \
			report_idx=$${f##*.}; \
			[ -f "$$tmpdir/status.$$report_idx" ] && continue; \
			report_name=$$(cat "$$f"); \
			report_started=$$(cat "$$tmpdir/start.$$report_idx" 2>/dev/null); \
			[ -n "$$report_started" ] || report_started=$$now; \
			report_elapsed=$$((now - report_started)); \
			running="$$running $$report_name ($${report_elapsed}s);"; \
		done; \
		[ -z "$$running" ] || echo "  [RUNNING] $$desc:$$running"; \
		last_report=$$now; \
	}; \
	for item in $$items; do \
		if [ -n "$$max_jobs" ]; then \
			while :; do \
				recover_dead_workers; \
				active=0; n=0; \
				while [ $$n -lt $$idx ]; do \
					n=$$((n + 1)); \
					[ -f "$$tmpdir/status.$$n" ] || active=$$((active + 1)); \
				done; \
				[ $$active -lt "$$max_jobs" ] && break; \
				report_running; \
				sleep 0.1; \
			done; \
		fi; \
		idx=$$((idx + 1)); \
		echo "$$item" >"$$tmpdir/name.$$idx"; \
		item_started=$$(date +%s); \
		echo "$$item_started" >"$$tmpdir/start.$$idx"; \
		( \
			started=$$item_started; \
			worker_status_written=0; \
			publish_unexpected_worker_exit() { \
				worker_exit=$$?; \
				[ "$$worker_status_written" -eq 1 ] && return; \
				[ "$$worker_exit" -ne 0 ] || worker_exit=1; \
				echo "$$worker_exit" >"$$tmpdir/status.$$idx.tmp" && \
					mv "$$tmpdir/status.$$idx.tmp" "$$tmpdir/status.$$idx"; \
				printf "  [FAIL] %s (worker exited before reporting completion)\n" "$$item"; \
				exit "$$worker_exit"; \
			}; \
			trap 'publish_unexpected_worker_exit' EXIT; \
			if ( eval "$$cmd_template" ) >"$$tmpdir/out.$$idx" 2>"$$tmpdir/err.$$idx"; then \
				status=0; \
			else \
				status=$$?; \
			fi; \
			elapsed=$$(( $$(date +%s) - started )); \
			if echo $$status >"$$tmpdir/status.$$idx.tmp" && \
				mv "$$tmpdir/status.$$idx.tmp" "$$tmpdir/status.$$idx"; then \
				worker_status_written=1; \
			else \
				status=1; \
			fi; \
			if [ "$$worker_status_written" -eq 1 ]; then trap - EXIT; fi; \
			if [ $$status -eq 0 ]; then result="OK"; else result="FAIL"; fi; \
			running=""; \
			left=0; \
			n=0; \
			for other in $$items; do \
				n=$$((n + 1)); \
				[ -f "$$tmpdir/status.$$n" ] && continue; \
				running="$$running $$other"; \
				left=$$((left + 1)); \
			done; \
			if [ $$left -eq 0 ]; then \
				printf "  [%s] %s (%ss)\n" "$$result" "$$item" "$$elapsed"; \
			elif [ $$left -le 3 ]; then \
				printf "  [%s] %s (%ss); remaining:%s\n" "$$result" "$$item" "$$elapsed" "$$running"; \
			else \
				printf "  [%s] %s (%ss); %s remaining\n" "$$result" "$$item" "$$elapsed" "$$left"; \
			fi; \
		) & \
		worker_pid=$$!; \
		pids="$$pids $$worker_pid"; \
	done; \
	while :; do \
		active=0; \
		recover_dead_workers; \
		for f in "$$tmpdir"/name.*; do \
			[ -f "$$f" ] || continue; \
			report_idx=$${f##*.}; \
			[ -f "$$tmpdir/status.$$report_idx" ] || active=$$((active + 1)); \
		done; \
		[ $$active -eq 0 ] && break; \
		report_running; \
		sleep 1; \
	done; \
	echo "  [WAIT] $$desc: reaping completed workers"; \
	for pid in $$pids; do \
		wait $$pid || true; \
	done; \
	echo "  [WAIT] $$desc: collecting worker results"; \
	failed=0; \
	for f in "$$tmpdir"/name.*; do \
		[ -f "$$f" ] || continue; \
		idx=$${f##*.}; \
		[ "$$(cat "$$tmpdir/status.$$idx")" -eq 0 ] || failed=1; \
	done; \
	if [ $$failed -eq 1 ]; then \
		echo ""; \
		echo "$(3) failures:"; \
		for f in "$$tmpdir"/name.*; do \
			[ -f "$$f" ] || continue; \
			idx=$${f##*.}; \
			name=$$(cat "$$f"); \
			status=$$(cat "$$tmpdir/status.$$idx"); \
			if [ "$$status" -ne 0 ]; then \
				echo "--- $$name ---"; \
				cat "$$tmpdir/out.$$idx" 2>/dev/null || true; \
				cat "$$tmpdir/err.$$idx" 2>/dev/null || true; \
				echo ""; \
			fi; \
		done; \
	fi; \
	if rm -rf "$$tmpdir"; then cleanup_status=0; else cleanup_status=$$?; fi; \
	trap - EXIT; \
	if [ $$cleanup_status -ne 0 ]; then \
		echo "Failed to remove parallel-worker temporary files: $$tmpdir" >&2; \
		exit $$cleanup_status; \
	fi; \
	echo "  [DONE] $$desc: workers exited, results collected, temporary files removed"; \
	if [ $$failed -eq 1 ]; then exit 1; fi; \
	exit 0
endef

test:
	@echo "  [RUNNING] Root tests"
	$(TEST_CARGO_RUN) test --locked --quiet --no-default-features --features "$(BUILD_FEATURES)" -- --format=terse
	@echo "  [DONE] Root tests"
	@echo "  [RUNNING] Crate tests"
	$(call parallel_for,$(ZETTA_TEST_CRATE_DIRS), \
		cd "$$item" && \
		if [ "$$item" = "crates/zmux" ]; then \
			$(TEST_CARGO_RUN) build --locked --profile test --features test-support --bin zmux --bin zmux-pty; \
		fi && \
		$(TEST_CARGO_RUN) test --locked --quiet -- --format=terse, \
		Crate tests,$(TEST_CRATE_JOBS))
	@echo "  [DONE] Test suites"

ifneq ($(OS),Windows_NT)
	$(MAKE) test-zosh-interop
	sh scripts/test-build-wiring.sh
endif

.PHONY: test-shitty
# Opt-in imported terminal conformance suite; assertions may expose known gaps.
# python3 on Windows is the Microsoft Store shim, which fails unless Python was
# installed from the Store; the python.org installer provides `python` instead.
ifeq ($(OS),Windows_NT)
PYTHON ?= python
else
PYTHON ?= python3
endif
SHITTY_ARGS ?=
test-shitty:
	@echo "  [RUNNING] Imported terminal conformance tests"
	CARGO="$(CARGO)" $(PYTHON) scripts/shitty/run.py $(SHITTY_ARGS)
	@echo "  [DONE] Imported terminal conformance tests"

# Run the full native Windows validation chain through one MSVC-initialized
# Make process, so each Cargo command reuses the same toolchain environment.
ifeq ($(OS),Windows_NT)
validate-windows:
	@echo "  [RUNNING] Windows validation: format, lint, tests, build, feature checks, terminal conformance"
	powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$(CURDIR)/scripts/make-windows.ps1" all check-features test-shitty
	@echo "  [DONE] Windows validation"
else
validate-windows:
	@echo "$@: the native Windows validation chain runs on Windows only."; exit 1
endif

# The scrolling workload is kept out of ordinary validation. Always optimize it
# and retain the same priority and resource limits as the normal test runner.
test-scroll:
	$(TEST_CARGO_RUN) test --locked --manifest-path crates/terminal/Cargo.toml --release scroll_long_line_benchmark -- --ignored --nocapture

.PHONY: test-zosh-interop
test-zosh-interop:
	$(TEST_CARGO_RUN) build --locked --manifest-path crates/zosh/server/Cargo.toml --bin zosh-server --target-dir "$(CURDIR)/target/zosh-interop"
	ZOSH_TEST_SERVER="$(CURDIR)/target/zosh-interop/debug/zosh-server" $(TEST_CARGO_RUN) test --locked --manifest-path crates/zosh/Cargo.toml interop_tests -- --ignored

fmt:
	@echo "  [RUNNING] Root format check"
	$(CARGO) fmt --check
	@echo "  [DONE] Root format check"
	$(call parallel_for,$(ZETTA_CRATE_DIRS), \
		$(CARGO) fmt --manifest-path "$$item/Cargo.toml" --check, \
		Format check)

lint:
	@echo "  [RUNNING] Root clippy"
	$(CARGO_RUN) clippy --locked --all-targets --no-default-features --features "$(BUILD_FEATURES)" -- -D warnings
	@echo "  [DONE] Root clippy"
	@echo "  [RUNNING] Crate lint"
	$(call parallel_for,$(ZETTA_TEST_CRATE_DIRS), \
		cd "$$item" && $(CARGO_RUN) clippy --locked --all-targets -- -D warnings, \
		Crate lint)

# The cargo subcommand the per-platform targets run, and anything passed after
# `--`. `check` with no extra arguments by default; the `clippy-*` targets below
# re-run the same targets with `clippy -- -D warnings`.
#
# Clippy lints only the `cfg` arms it compiles, so `make lint` says nothing
# about the other platforms' code — which is how twelve violations of the
# lints `Cargo.toml` *denies* sat in `#[cfg(windows)]` arms unnoticed. Checking
# a platform and linting it are the same command apart from these two.
PLATFORM_CARGO_CMD ?= check
PLATFORM_CARGO_ARGS ?=

# Per-platform checking.
#
# `make test` compiles only the host's `cfg` arms, so a change to
# `#[cfg(windows)]` or `#[cfg(target_os = "macos")]` code can pass every check
# on one machine and still fail to build on another. Each target below checks
# one platform: natively when that platform *is* the host, and through its
# cross target otherwise. Zetta is developed from all three, so which of these
# is the cheap one depends on where you are sitting.
#
# All of them pass `--all-targets`, so the tests behind those `cfg`s are
# compiled too — a plain `cargo check` skips them, which is how test code that
# does not build under a feature combination goes unnoticed.
#
# They check; they do not link or run. Running a platform's tests still needs a
# machine of that platform, so a green `check-windows` is not a green Windows
# test suite.
ifeq ($(OS),Windows_NT)
HOST_PLATFORM := windows
else ifeq ($(UNAME_S),Darwin)
HOST_PLATFORM := macos
else ifeq ($(UNAME_S),Linux)
HOST_PLATFORM := linux
else
HOST_PLATFORM := other
endif

CHECK_LINUX_TARGET := x86_64-unknown-linux-gnu
CHECK_WINDOWS_TARGET := x86_64-pc-windows-gnu
CHECK_MACOS_TARGET := x86_64-apple-darwin
CHECK_LINUX_FEATURES := wayland $(CAPABILITY_FEATURES)
CHECK_WINDOWS_FEATURES := windows-gui $(CAPABILITY_FEATURES)
CHECK_MACOS_FEATURES := $(CAPABILITY_FEATURES)

# A cross check needs more than the Rust target: aws-lc-sys, ring, tree-sitter
# and wasmtime all compile C or assembly against the target's own headers, so
# there has to be a C toolchain that can produce them. That is where a missing
# prerequisite otherwise surfaces — several screens into a build script — so
# each platform is probed for one first.
#
# `cc-rs` reads CC_<target with underscores>, which is also how osxcross and the
# Homebrew cross-gcc packages are usually wired up, so an explicit setting
# counts as well as a well-known binary on PATH.
linux_cc_present = { [ -n "$$CC_x86_64_unknown_linux_gnu" ] || command -v x86_64-linux-gnu-gcc >/dev/null 2>&1; }
windows_cc_present = { [ -n "$$CC_x86_64_pc_windows_gnu" ] || command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; }
macos_cc_present = { [ -n "$$CC_x86_64_apple_darwin" ] || command -v o64-clang >/dev/null 2>&1; }
rust_target_installed = rustup target list --installed 2>/dev/null | grep -qx "$(1)"

# Whether a platform is checkable at all, as an exit status and nothing else.
# Kept apart from the check so `check-platforms` can tell "no toolchain here" from
# "this platform does not compile", and report the second as the failure it is.
can-check-linux:
	@[ "$(HOST_PLATFORM)" = "linux" ] || { \
		$(call rust_target_installed,$(CHECK_LINUX_TARGET)) && $(linux_cc_present); }

can-check-windows:
	@[ "$(HOST_PLATFORM)" = "windows" ] || { \
		$(call rust_target_installed,$(CHECK_WINDOWS_TARGET)) && $(windows_cc_present); }

can-check-macos:
	@[ "$(HOST_PLATFORM)" = "macos" ] || { \
		$(call rust_target_installed,$(CHECK_MACOS_TARGET)) && $(macos_cc_present); }

check-linux:
	@if [ "$(HOST_PLATFORM)" = "linux" ]; then exit 0; fi; \
	$(call rust_target_installed,$(CHECK_LINUX_TARGET)) || { \
		echo "$@: the $(CHECK_LINUX_TARGET) Rust target is not installed."; \
		echo "  rustup target add $(CHECK_LINUX_TARGET)"; \
		exit 1; }; \
	$(linux_cc_present) || { \
		echo "$@: no Linux cross toolchain (x86_64-linux-gnu-gcc)."; \
		echo "  Dependencies compile C for the target, so the Rust target alone"; \
		echo "  is not enough. On macOS: brew install"; \
		echo "  messense/macos-cross-toolchains/x86_64-unknown-linux-gnu."; \
		echo "  Otherwise point CC_x86_64_unknown_linux_gnu at a cross gcc."; \
		exit 1; }
	$(CARGO_RUN) $(PLATFORM_CARGO_CMD) --locked --all-targets \
		$(if $(filter linux,$(HOST_PLATFORM)),,--target $(CHECK_LINUX_TARGET)) \
		--no-default-features --features "$(CHECK_LINUX_FEATURES)" $(PLATFORM_CARGO_ARGS)

check-windows:
	@if [ "$(HOST_PLATFORM)" = "windows" ]; then exit 0; fi; \
	$(call rust_target_installed,$(CHECK_WINDOWS_TARGET)) || { \
		echo "$@: the $(CHECK_WINDOWS_TARGET) Rust target is not installed."; \
		echo "  rustup target add $(CHECK_WINDOWS_TARGET)"; \
		exit 1; }; \
	$(windows_cc_present) || { \
		echo "$@: no MinGW-w64 C toolchain (x86_64-w64-mingw32-gcc)."; \
		echo "  Dependencies compile C for the target, so the Rust target alone"; \
		echo "  is not enough. Install your platform's mingw-w64 package"; \
		echo "  (apt/dnf mingw-w64, or brew install mingw-w64)."; \
		exit 1; }
	$(CARGO_RUN) $(PLATFORM_CARGO_CMD) --locked --all-targets \
		$(if $(filter windows,$(HOST_PLATFORM)),,--target $(CHECK_WINDOWS_TARGET)) \
		--no-default-features --features "$(CHECK_WINDOWS_FEATURES)" $(PLATFORM_CARGO_ARGS)

check-macos:
	@if [ "$(HOST_PLATFORM)" = "macos" ]; then exit 0; fi; \
	$(call rust_target_installed,$(CHECK_MACOS_TARGET)) || { \
		echo "$@: the $(CHECK_MACOS_TARGET) Rust target is not installed."; \
		echo "  rustup target add $(CHECK_MACOS_TARGET)"; \
		exit 1; }; \
	$(macos_cc_present) || { \
		echo "$@: no macOS cross toolchain."; \
		echo "  The Rust target alone is not enough: dependencies compile C against"; \
		echo "  the Apple SDK, which a Linux cc and a bare clang do not have: cc"; \
		echo "  rejects -arch, and clang falls back to /usr/include and fails on"; \
		echo "  glibc headers. Install osxcross with an Apple SDK, then put"; \
		echo "  o64-clang on PATH or set CC_x86_64_apple_darwin to it."; \
		exit 1; }
	$(CARGO_RUN) $(PLATFORM_CARGO_CMD) --locked --all-targets \
		$(if $(filter macos,$(HOST_PLATFORM)),,--target $(CHECK_MACOS_TARGET)) \
		--no-default-features --features "$(CHECK_MACOS_FEATURES)" $(PLATFORM_CARGO_ARGS)

# The two feature combinations AGENTS.md calls out: `x11` covers Linux
# windowing-backend selection, and either one with no capability features
# exercises every `cli_services`/`servers_enabled`/`tftp_enabled` gate.
check-features:
	@echo "  [RUNNING] Feature check: x11"
	$(CARGO_RUN) $(PLATFORM_CARGO_CMD) --locked --all-targets --no-default-features --features x11 $(PLATFORM_CARGO_ARGS)
	@echo "  [DONE] Feature check: x11"
	@echo "  [RUNNING] Feature check: wayland"
	$(CARGO_RUN) $(PLATFORM_CARGO_CMD) --locked --all-targets --no-default-features --features wayland $(PLATFORM_CARGO_ARGS)
	@echo "  [DONE] Feature check: wayland"

# Every platform this machine can check. The host is always one of them; a
# platform whose cross toolchain is missing is skipped rather than failing the
# run, so this stays useful wherever it is invoked from. A platform that *can*
# be checked and does not compile fails, which is the whole point. Run
# `make check-linux`, `check-windows` or `check-macos` directly to be told what
# a skip is missing.
check-platforms: check-features
	@failed=0; \
	for platform in linux windows macos; do \
		if $(MAKE) --no-print-directory can-check-$$platform >/dev/null 2>&1; then \
			if $(MAKE) --no-print-directory check-$$platform; then \
				printf "  \033[32m[OK]\033[0m %s%s\n" "$$platform" \
					"$$([ "$$platform" = "$(HOST_PLATFORM)" ] && echo ' (host)')"; \
			else \
				printf "  \033[31m[FAIL]\033[0m %s\n" "$$platform"; \
				failed=1; \
			fi; \
		else \
			printf "  \033[33m[SKIP]\033[0m %s (no toolchain; run 'make check-%s')\n" \
				"$$platform" "$$platform"; \
		fi; \
	done; \
	exit $$failed

# The same coverage as the `check-*` targets above, but linting rather than
# checking.
#
# `make lint` only ever lints the host's `cfg` arms and the host's feature set,
# so the lints `Cargo.toml` denies are unverified everywhere else. These run the
# very same commands with `clippy -- -D warnings`, which also fails an
# `#[expect(..)]` that has stopped firing on that platform. The assignment is on
# the command line so it reaches the recursive `$(MAKE)` in `check-platforms`.
clippy-linux clippy-windows clippy-macos clippy-features clippy-platforms:
	@$(MAKE) --no-print-directory $(patsubst clippy-%,check-%,$@) \
		PLATFORM_CARGO_CMD=clippy PLATFORM_CARGO_ARGS='-- -D warnings'

# Microsoft's console feature tests against console-server; see
# crates/console-server/conformance/README.md. Builds and runs on a Windows host
# only, and fetches microsoft/terminal the first time. Pass the script's options
# through CONFORMANCE_ARGS, e.g. CONFORMANCE_ARGS="-Select 'OutputTests::*'".
conformance-windows:
ifeq ($(OS),Windows_NT)
	powershell.exe -NoProfile -ExecutionPolicy Bypass -File crates/console-server/conformance/conformance.ps1 $(CONFORMANCE_ARGS)
else
	@echo "$@: the console feature tests run on a Windows host only."; exit 1
endif

# `zmux --upgrade` is intentionally best-effort only when no daemon exists:
# that is the normal case on a first install, while a real upgrade failure must
# still stop the install. Staged installs must not contact the installing
# user's live session daemon or hand it a path inside DESTDIR.
define run_zmux_upgrade
	@upgrade_output=$$($(1) --upgrade 2>&1); \
	upgrade_status=$$?; \
	if [ "$$upgrade_status" -eq 0 ]; then \
		printf '%s\n' "$$upgrade_output"; \
	else \
		case "$$upgrade_output" in \
			*"no multiplexer is running"*) ;; \
			*) printf '%s\n' "$$upgrade_output" >&2; exit "$$upgrade_status";; \
		esac; \
	fi
endef

# Unix builds and installers must agree on the complete enabled binary set.
UNIX_INSTALL_BINARIES := zetta \
	$(if $(filter notifications,$(BUILD_FEATURES)),zntfy) \
	$(if $(filter tftp-server tftp-client,$(BUILD_FEATURES)),ztftp) \
	$(if $(filter http-server,$(BUILD_FEATURES)),zhttp) \
	$(if $(filter clipboard,$(BUILD_FEATURES)),zcopy zpaste) \
	$(if $(filter zmux,$(BUILD_FEATURES)),zmux) \
	$(if $(filter zosh-client,$(BUILD_FEATURES)),zosh) \
	$(if $(filter zosh-server,$(BUILD_FEATURES)),zosh-server) \
	$(if $(filter worktree,$(BUILD_FEATURES)),zwt) \
	$(if $(filter zpager,$(BUILD_FEATURES)),zpager)

ifneq ($(OS),Windows_NT)
build:
	$(ENV) -u DESTDIR $(CARGO_RUN) build $(CARGO_PROFILE_ARGS) --locked --no-default-features --features "$(BUILD_FEATURES)"
ifneq ($(call tool_enabled,$(NOTIFY)),)
	$(ENV) -u DESTDIR $(CARGO_RUN) build $(CARGO_PROFILE_ARGS) --locked --manifest-path crates/zntfy/Cargo.toml --target-dir target --bin zntfy
endif
ifneq ($(or $(call tool_enabled,$(TFTP_SERVER)),$(call tool_enabled,$(TFTP_CLIENT))),)
	$(ENV) -u DESTDIR $(CARGO_RUN) build $(CARGO_PROFILE_ARGS) --locked --manifest-path crates/ztftp/Cargo.toml --target-dir target --bin ztftp
endif
ifneq ($(call tool_enabled,$(HTTP)),)
	$(ENV) -u DESTDIR $(CARGO_RUN) build $(CARGO_PROFILE_ARGS) --locked --manifest-path crates/zhttp/Cargo.toml --target-dir target --bin zhttp
endif
ifneq ($(call tool_enabled,$(CLIPBOARD)),)
	$(ENV) -u DESTDIR $(CARGO_RUN) build $(CARGO_PROFILE_ARGS) --locked --manifest-path crates/zclip/Cargo.toml --target-dir target --bin zcopy --bin zpaste
endif
	$(MAKE) check-build-binaries

.PHONY: check-build-binaries
check-build-binaries:
	@missing=0; \
	for binary in $(UNIX_INSTALL_BINARIES); do \
		if [ ! -x "$(BUILD_TARGET_DIR)/$$binary" ]; then \
			echo "Missing executable: $(BUILD_TARGET_DIR)/$$binary" >&2; \
			missing=1; \
		fi; \
	done; \
	if [ "$$missing" -ne 0 ]; then \
		echo "Run 'make build$(if $(filter release,$(BUILD_PROFILE)), RELEASE=1,)' without sudo first, using the same capability flags as installation." >&2; \
		exit 1; \
	fi
endif

ifeq ($(OS),Windows_NT)
build:
	@echo "  [RUNNING] Windows binary build and verification"
	powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$(CURDIR)/scripts/build-windows.ps1" $(CARGO_PROFILE_ARGS)
	@echo "  [DONE] Windows binary build and verification"

install: build
	powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/install-windows.ps1 -Action Install -SourceBinary "$(BUILD_TARGET_DIR)/zetta.exe" -SourceGuiBinary "$(BUILD_TARGET_DIR)/zetta-gui.exe" -SourceWslxBinary "$(BUILD_TARGET_DIR)/wslx.exe" $(WINDOWS_ZMUX_ARGS)$(WINDOWS_ZMUX_UPGRADE_ARGS) $(WINDOWS_ZOSH_ARGS)$(WINDOWS_ZWT_ARGS)$(WINDOWS_ZPAGER_ARGS)$(WINDOWS_NOTIFY_ARGS)$(WINDOWS_CLIP_ARGS)$(WINDOWS_TFTP_ARGS)$(WINDOWS_HTTP_ARGS)

install-binary:
	powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/install-windows.ps1 -Action InstallBinary -SourceBinary "$(BUILD_TARGET_DIR)/zetta.exe" -SourceGuiBinary "$(BUILD_TARGET_DIR)/zetta-gui.exe" -SourceWslxBinary "$(BUILD_TARGET_DIR)/wslx.exe" $(WINDOWS_ZMUX_ARGS) $(WINDOWS_ZOSH_ARGS)$(WINDOWS_ZWT_ARGS)$(WINDOWS_ZPAGER_ARGS)$(WINDOWS_NOTIFY_ARGS)$(WINDOWS_CLIP_ARGS)$(WINDOWS_TFTP_ARGS)$(WINDOWS_HTTP_ARGS)

install-capabilities:

check-capabilities:

install-assets:
	powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/install-windows.ps1 -Action InstallShortcut

install-user-path:

uninstall-user-path:

uninstall:
	powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/install-windows.ps1 -Action Uninstall

uninstall-binary:
	powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/install-windows.ps1 -Action UninstallBinary

uninstall-assets:
	powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/install-windows.ps1 -Action UninstallShortcut

refresh-desktop-caches:
else ifeq ($(UNAME_S),Darwin)
install:
	@if [ "$$(id -u)" -eq 0 ]; then \
		$(MAKE) check-build-binaries; \
	else \
		$(MAKE) build; \
	fi
	$(MAKE) install-binary
	$(MAKE) install-capabilities
	$(MAKE) install-assets
# The app-hosted daemon must execute the completed, signed bundle.
	$(MAKE) upgrade-mux
	$(MAKE) install-user-path

upgrade-mux:
ifneq ($(call tool_enabled,$(ZMUX)),)
ifeq ($(DESTDIR),)
	$(call run_zmux_upgrade,"$(MAC_RUNTIME_BUNDLE)/Contents/MacOS/zmux")
endif
endif

install-binary: check-build-binaries
	mkdir -p "$(MAC_BUNDLE)/Contents/MacOS" "$(BINDIR)"
# A bundle from a release package is not one once these binaries are in it, and
# `zetta update` goes by the marker.
	$(RM) "$(MAC_BUNDLE)/Contents/Resources/.zetta-release.json"
	$(INSTALL) -m 755 "$(BUILD_TARGET_DIR)/zetta" "$(MAC_BUNDLE)/Contents/MacOS/zetta"
ifneq ($(call tool_enabled,$(NOTIFY)),)
	$(INSTALL) -m 755 "$(BUILD_TARGET_DIR)/zntfy" "$(MAC_BUNDLE)/Contents/MacOS/zntfy"
else
	$(RM) "$(MAC_BUNDLE)/Contents/MacOS/zntfy"
endif
ifneq ($(or $(call tool_enabled,$(TFTP_SERVER)),$(call tool_enabled,$(TFTP_CLIENT))),)
	$(INSTALL) -m 755 "$(BUILD_TARGET_DIR)/ztftp" "$(MAC_BUNDLE)/Contents/MacOS/ztftp"
else
	$(RM) "$(MAC_BUNDLE)/Contents/MacOS/ztftp"
endif
ifneq ($(call tool_enabled,$(HTTP)),)
	$(INSTALL) -m 755 "$(BUILD_TARGET_DIR)/zhttp" "$(MAC_BUNDLE)/Contents/MacOS/zhttp"
else
	$(RM) "$(MAC_BUNDLE)/Contents/MacOS/zhttp"
endif
ifneq ($(call tool_enabled,$(CLIPBOARD)),)
	$(INSTALL) -m 755 "$(BUILD_TARGET_DIR)/zcopy" "$(MAC_BUNDLE)/Contents/MacOS/zcopy"
	$(INSTALL) -m 755 "$(BUILD_TARGET_DIR)/zpaste" "$(MAC_BUNDLE)/Contents/MacOS/zpaste"
else
	$(RM) "$(MAC_BUNDLE)/Contents/MacOS/zcopy" "$(MAC_BUNDLE)/Contents/MacOS/zpaste"
endif
ifneq ($(call tool_enabled,$(ZMUX)),)
	$(INSTALL) -m 755 "$(BUILD_TARGET_DIR)/zmux" "$(MAC_BUNDLE)/Contents/MacOS/zmux"
else
	$(RM) "$(MAC_BUNDLE)/Contents/MacOS/zmux"
endif
	if [ -n "$(call tool_enabled,$(ZOSH_CLIENT))" ]; then \
		$(INSTALL) -m 755 "$(BUILD_TARGET_DIR)/zosh" "$(MAC_BUNDLE)/Contents/MacOS/zosh"; \
	else \
		$(RM) "$(MAC_BUNDLE)/Contents/MacOS/zosh"; \
	fi
	if [ -n "$(call tool_enabled,$(ZOSH_SERVER))" ]; then \
		$(INSTALL) -m 755 "$(BUILD_TARGET_DIR)/zosh-server" "$(MAC_ZOSH_SERVER_PATH)"; \
	else \
		$(RM) "$(MAC_ZOSH_SERVER_PATH)"; \
	fi
	$(RM) "$(MAC_CLI_DIR)/mosh-server"
	if [ -n "$(call tool_enabled,$(WORKTREE))" ]; then \
		$(INSTALL) -m 755 "$(BUILD_TARGET_DIR)/zwt" "$(MAC_BUNDLE)/Contents/MacOS/zwt"; \
	else \
		$(RM) "$(MAC_BUNDLE)/Contents/MacOS/zwt"; \
	fi
	if [ -n "$(call tool_enabled,$(ZPAGER))" ]; then \
		$(INSTALL) -m 755 "$(BUILD_TARGET_DIR)/zpager" "$(MAC_BUNDLE)/Contents/MacOS/zpager"; \
		$(RM) "$(MAC_ZPAGER_CLI_PATH)"; \
		sed 's|@MAC_RUNTIME_BUNDLE@|$(MAC_RUNTIME_BUNDLE)|g' resources/macos/zpager-cli.in > "$(MAC_ZPAGER_CLI_PATH)"; \
		chmod 755 "$(MAC_ZPAGER_CLI_PATH)"; \
	else \
		$(RM) "$(MAC_BUNDLE)/Contents/MacOS/zpager" "$(MAC_ZPAGER_CLI_PATH)"; \
	fi
	$(RM) "$(MAC_CLI_PATH)"
	sed 's|@MAC_RUNTIME_BUNDLE@|$(MAC_RUNTIME_BUNDLE)|g' resources/macos/zetta-cli.in > "$(MAC_CLI_PATH)"
	chmod 755 "$(MAC_CLI_PATH)"
ifneq ($(call tool_enabled,$(NOTIFY)),)
	$(RM) "$(MAC_ZNTFY_CLI_PATH)"
	sed 's|@MAC_RUNTIME_BUNDLE@|$(MAC_RUNTIME_BUNDLE)|g' resources/macos/zntfy-cli.in > "$(MAC_ZNTFY_CLI_PATH)"
	chmod 755 "$(MAC_ZNTFY_CLI_PATH)"
else
	$(RM) "$(MAC_ZNTFY_CLI_PATH)"
endif
ifneq ($(or $(call tool_enabled,$(TFTP_SERVER)),$(call tool_enabled,$(TFTP_CLIENT))),)
	$(RM) "$(MAC_ZTFTP_CLI_PATH)"
	sed 's|@MAC_RUNTIME_BUNDLE@|$(MAC_RUNTIME_BUNDLE)|g' resources/macos/ztftp-cli.in > "$(MAC_ZTFTP_CLI_PATH)"
	chmod 755 "$(MAC_ZTFTP_CLI_PATH)"
else
	$(RM) "$(MAC_ZTFTP_CLI_PATH)"
endif
ifneq ($(call tool_enabled,$(HTTP)),)
	$(RM) "$(MAC_ZHTTP_CLI_PATH)"
	sed 's|@MAC_RUNTIME_BUNDLE@|$(MAC_RUNTIME_BUNDLE)|g' resources/macos/zhttp-cli.in > "$(MAC_ZHTTP_CLI_PATH)"
	chmod 755 "$(MAC_ZHTTP_CLI_PATH)"
else
	$(RM) "$(MAC_ZHTTP_CLI_PATH)"
endif
ifneq ($(call tool_enabled,$(CLIPBOARD)),)
	$(RM) "$(MAC_CLI_DIR)/zcopy" "$(MAC_CLI_DIR)/zpaste"
	sed 's|@MAC_RUNTIME_BUNDLE@|$(MAC_RUNTIME_BUNDLE)|g' resources/macos/zcopy-cli.in > "$(MAC_CLI_DIR)/zcopy"
	sed 's|@MAC_RUNTIME_BUNDLE@|$(MAC_RUNTIME_BUNDLE)|g' resources/macos/zpaste-cli.in > "$(MAC_CLI_DIR)/zpaste"
	chmod 755 "$(MAC_CLI_DIR)/zcopy" "$(MAC_CLI_DIR)/zpaste"
else
	$(RM) "$(MAC_CLI_DIR)/zcopy" "$(MAC_CLI_DIR)/zpaste"
endif
ifneq ($(call tool_enabled,$(ZMUX)),)
	$(RM) "$(MAC_ZMUX_CLI_PATH)"
	sed 's|@MAC_RUNTIME_BUNDLE@|$(MAC_RUNTIME_BUNDLE)|g' resources/macos/zmux-cli.in > "$(MAC_ZMUX_CLI_PATH)"
	chmod 755 "$(MAC_ZMUX_CLI_PATH)"
else
	$(RM) "$(MAC_ZMUX_CLI_PATH)"
endif
	if [ -n "$(call tool_enabled,$(WORKTREE))" ]; then \
		$(RM) "$(MAC_ZWT_CLI_PATH)"; \
		sed 's|@MAC_RUNTIME_BUNDLE@|$(MAC_RUNTIME_BUNDLE)|g' resources/macos/zwt-cli.in > "$(MAC_ZWT_CLI_PATH)"; \
		chmod 755 "$(MAC_ZWT_CLI_PATH)"; \
	else \
		$(RM) "$(MAC_ZWT_CLI_PATH)"; \
	fi
	$(RM) "$(MAC_ZOSH_CLI_PATH)"
	if [ -n "$(call tool_enabled,$(ZOSH_CLIENT))" ]; then \
		$(RM) "$(MAC_ZOSH_CLI_PATH)"; \
		sed 's|@MAC_RUNTIME_BUNDLE@|$(MAC_RUNTIME_BUNDLE)|g' resources/macos/zosh-cli.in > "$(MAC_ZOSH_CLI_PATH)"; \
		chmod 755 "$(MAC_ZOSH_CLI_PATH)"; \
	fi

install-capabilities:

check-capabilities:

install-user-path:
ifeq ($(IS_ROOT),)
ifeq ($(DESTDIR),)
	sh scripts/install-user-path.sh "$(MAC_CLI_DIR)"
endif
endif

uninstall-user-path:
ifeq ($(IS_ROOT),)
ifeq ($(DESTDIR),)
	sh scripts/install-user-path.sh "$(MAC_CLI_DIR)" uninstall
endif
endif

install-assets:
	@test -x "$(MAC_BUNDLE)/Contents/MacOS/zetta" || { \
		echo "$(MAC_BUNDLE)/Contents/MacOS/zetta is missing; run 'make install-binary' first" >&2; \
		exit 1; \
	}
	scripts/bundle-macos.sh "$(MAC_BUNDLE)" "$(VERSION)"

uninstall:
	$(MAKE) uninstall-binary
	$(MAKE) uninstall-assets

uninstall-binary:
	$(RM) "$(MAC_CLI_PATH)"
	$(RM) "$(MAC_ZMUX_CLI_PATH)"
	$(RM) "$(MAC_ZWT_CLI_PATH)"
	$(RM) "$(MAC_ZPAGER_CLI_PATH)"
	$(RM) "$(MAC_ZOSH_CLI_PATH)"
	$(RM) "$(MAC_ZOSH_SERVER_PATH)"
	$(RM) "$(MAC_ZNTFY_CLI_PATH)"
	$(RM) "$(MAC_ZTFTP_CLI_PATH)"
	$(RM) "$(MAC_ZHTTP_CLI_PATH)"
	$(RM) "$(MAC_CLI_DIR)/zcopy" "$(MAC_CLI_DIR)/zpaste"
	$(RM) "$(MAC_CLI_DIR)/mosh-server"
	$(RM) "$(MAC_BUNDLE)/Contents/MacOS/zetta"
	$(RM) "$(MAC_BUNDLE)/Contents/MacOS/zntfy"
	$(RM) "$(MAC_BUNDLE)/Contents/MacOS/ztftp"
	$(RM) "$(MAC_BUNDLE)/Contents/MacOS/zhttp"
	$(RM) "$(MAC_BUNDLE)/Contents/MacOS/zcopy" "$(MAC_BUNDLE)/Contents/MacOS/zpaste"
	$(RM) "$(MAC_BUNDLE)/Contents/MacOS/zmux"
	$(RM) "$(MAC_BUNDLE)/Contents/MacOS/zosh"
	$(RM) "$(MAC_BUNDLE)/Contents/MacOS/zwt"
	$(RM) "$(MAC_BUNDLE)/Contents/MacOS/zpager"
	$(MAKE) uninstall-user-path

uninstall-assets:
	rm -rf "$(MAC_BUNDLE)"

refresh-desktop-caches:
else
install:
	@if [ "$$(id -u)" -eq 0 ]; then \
		$(MAKE) check-build-binaries; \
	else \
		$(MAKE) build; \
	fi
	$(MAKE) install-binary
	$(MAKE) upgrade-mux
	$(if $(LINUX_CAPABILITIES_STEP),$(MAKE) $(LINUX_CAPABILITIES_STEP))
	$(MAKE) install-assets
	$(MAKE) install-user-path

upgrade-mux:
ifneq ($(call tool_enabled,$(ZMUX)),)
ifeq ($(DESTDIR),)
	$(call run_zmux_upgrade,"$(BINDIR)/zmux")
endif
endif

install-binary: check-build-binaries
	$(INSTALL) -Dm755 "$(BUILD_TARGET_DIR)/zetta" $(BINDIR)/zetta
# An installation from a release package is not one once these binaries are in
# it, and `zetta update` goes by the marker.
	$(RM) $(DESTDIR)$(PREFIX)/.zetta-release.json $(DESTDIR)$(PREFIX)/.zetta-update.json
ifneq ($(call tool_enabled,$(NOTIFY)),)
	$(INSTALL) -Dm755 "$(BUILD_TARGET_DIR)/zntfy" $(BINDIR)/zntfy
else
	$(RM) $(BINDIR)/zntfy
endif
ifneq ($(or $(call tool_enabled,$(TFTP_SERVER)),$(call tool_enabled,$(TFTP_CLIENT))),)
	$(INSTALL) -Dm755 "$(BUILD_TARGET_DIR)/ztftp" $(BINDIR)/ztftp
else
	$(RM) $(BINDIR)/ztftp
endif
ifneq ($(call tool_enabled,$(HTTP)),)
	$(INSTALL) -Dm755 "$(BUILD_TARGET_DIR)/zhttp" $(BINDIR)/zhttp
else
	$(RM) $(BINDIR)/zhttp
endif
ifneq ($(call tool_enabled,$(CLIPBOARD)),)
	$(INSTALL) -Dm755 "$(BUILD_TARGET_DIR)/zcopy" $(BINDIR)/zcopy
	$(INSTALL) -Dm755 "$(BUILD_TARGET_DIR)/zpaste" $(BINDIR)/zpaste
else
	$(RM) $(BINDIR)/zcopy $(BINDIR)/zpaste
endif
	# The multiplexer holds background sessions, so it has to be installed
	# beside Zetta: a client starts it from its own directory rather than
	# through PATH, where an unrelated zmux could be picked up instead.
ifneq ($(call tool_enabled,$(ZMUX)),)
	$(INSTALL) -Dm755 "$(BUILD_TARGET_DIR)/zmux" $(BINDIR)/zmux
else
	$(RM) $(BINDIR)/zmux
endif
ifneq ($(call tool_enabled,$(ZOSH_CLIENT)),)
	$(INSTALL) -Dm755 "$(BUILD_TARGET_DIR)/zosh" $(BINDIR)/zosh
else
	$(RM) $(BINDIR)/zosh
endif
ifneq ($(call tool_enabled,$(ZOSH_SERVER)),)
	$(INSTALL) -Dm755 "$(BUILD_TARGET_DIR)/zosh-server" $(BINDIR)/zosh-server
else
	$(RM) $(BINDIR)/zosh-server
endif
	$(RM) $(BINDIR)/mosh-server
ifneq ($(call tool_enabled,$(WORKTREE)),)
	$(INSTALL) -Dm755 "$(BUILD_TARGET_DIR)/zwt" $(BINDIR)/zwt
else
	$(RM) $(BINDIR)/zwt
endif
ifneq ($(call tool_enabled,$(ZPAGER)),)
	$(INSTALL) -Dm755 "$(BUILD_TARGET_DIR)/zpager" $(BINDIR)/zpager
else
	$(RM) $(BINDIR)/zpager
endif
ifneq ($(LINUX_USER_INSTALL),)
	mkdir -p "$(LINUX_USER_BIN_DIR)"
	$(RM) "$(LINUX_USER_CLI_PATH)"
	ln -s "$(BINDIR)/zetta" "$(LINUX_USER_CLI_PATH)"
ifneq ($(call tool_enabled,$(ZMUX)),)
	$(RM) "$(LINUX_USER_BIN_DIR)/zmux"
	ln -s "$(BINDIR)/zmux" "$(LINUX_USER_BIN_DIR)/zmux"
else
	$(RM) "$(LINUX_USER_BIN_DIR)/zmux"
endif
ifneq ($(call tool_enabled,$(ZOSH_CLIENT)),)
	$(RM) "$(LINUX_USER_ZOSH_PATH)"
	ln -s "$(BINDIR)/zosh" "$(LINUX_USER_ZOSH_PATH)"
else
	$(RM) "$(LINUX_USER_ZOSH_PATH)"
endif
ifneq ($(call tool_enabled,$(WORKTREE)),)
	$(RM) "$(LINUX_USER_ZWT_PATH)"
	ln -s "$(BINDIR)/zwt" "$(LINUX_USER_ZWT_PATH)"
else
	$(RM) "$(LINUX_USER_ZWT_PATH)"
endif
ifneq ($(call tool_enabled,$(ZPAGER)),)
	$(RM) "$(LINUX_USER_ZPAGER_PATH)"
	ln -s "$(BINDIR)/zpager" "$(LINUX_USER_ZPAGER_PATH)"
else
	$(RM) "$(LINUX_USER_ZPAGER_PATH)"
endif
ifneq ($(call tool_enabled,$(NOTIFY)),)
	$(RM) "$(LINUX_USER_ZNTFY_PATH)"
	ln -s "$(BINDIR)/zntfy" "$(LINUX_USER_ZNTFY_PATH)"
else
	$(RM) "$(LINUX_USER_ZNTFY_PATH)"
endif
ifneq ($(or $(call tool_enabled,$(TFTP_SERVER)),$(call tool_enabled,$(TFTP_CLIENT))),)
	$(RM) "$(LINUX_USER_ZTFTP_PATH)"
	ln -s "$(BINDIR)/ztftp" "$(LINUX_USER_ZTFTP_PATH)"
else
	$(RM) "$(LINUX_USER_ZTFTP_PATH)"
endif
ifneq ($(call tool_enabled,$(HTTP)),)
	$(RM) "$(LINUX_USER_ZHTTP_PATH)"
	ln -s "$(BINDIR)/zhttp" "$(LINUX_USER_ZHTTP_PATH)"
else
	$(RM) "$(LINUX_USER_ZHTTP_PATH)"
endif
ifneq ($(call tool_enabled,$(CLIPBOARD)),)
	$(RM) "$(LINUX_USER_BIN_DIR)/zcopy" "$(LINUX_USER_BIN_DIR)/zpaste"
	ln -s "$(BINDIR)/zcopy" "$(LINUX_USER_BIN_DIR)/zcopy"
	ln -s "$(BINDIR)/zpaste" "$(LINUX_USER_BIN_DIR)/zpaste"
else
	$(RM) "$(LINUX_USER_BIN_DIR)/zcopy" "$(LINUX_USER_BIN_DIR)/zpaste"
endif
endif

# Which of the two targets below `make install` runs; see SETCAP.
ifeq ($(strip $(SETCAP)),)
LINUX_CAPABILITIES_STEP := $(if $(IS_ROOT),install-capabilities,check-capabilities)
else ifneq ($(call tool_enabled,$(SETCAP)),)
LINUX_CAPABILITIES_STEP := install-capabilities
else
LINUX_CAPABILITIES_STEP :=
endif

# Grants cap_net_bind_service so the TFTP server can bind port 69. The
# installed binary does it (`zetta tftp setcap`): it checks first, and only
# setcap runs as root, through sudo. A root install fails if the grant fails;
# a user-local one that cannot grant it (no terminal, sudo declined) is still
# installed and says how to grant it later.
install-capabilities:
	@if [ "$$(uname -s)" = "Linux" ] && [ -n "$(call tool_enabled,$(TFTP_SERVER))" ]; then \
		if [ -n "$(DESTDIR)" ]; then \
			echo "Skipping cap_net_bind_service for staged install; apply it in the package install step"; \
		else \
			test -x "$(BINDIR)/zetta" || { \
				echo "$(BINDIR)/zetta is missing; run 'make install-binary' first" >&2; \
				exit 1; \
			}; \
			if [ "$$(id -u)" -eq 0 ]; then \
				"$(BINDIR)/zetta" tftp setcap; \
			else \
				"$(BINDIR)/zetta" tftp setcap || \
					echo "Zetta is installed, but its TFTP server cannot bind port 69 until you run: zetta tftp setcap" >&2; \
			fi; \
		fi; \
	fi

# What a user-local `make install` runs instead: it reports a missing grant
# and never asks for sudo, so installing does not stop at a password prompt.
check-capabilities:
	@if [ "$$(uname -s)" = "Linux" ] && [ -n "$(call tool_enabled,$(TFTP_SERVER))" ] && [ -z "$(DESTDIR)" ]; then \
		"$(BINDIR)/zetta" tftp setcap --check >/dev/null 2>&1 || \
			echo "The TFTP server cannot bind port 69 until you run: zetta tftp setcap (or install with SETCAP=1)"; \
	fi

install-user-path:
ifneq ($(LINUX_USER_INSTALL),)
ifeq ($(DESTDIR),)
	sh scripts/install-user-path.sh "$(LINUX_USER_BIN_DIR)"
endif
endif

uninstall-user-path:
ifneq ($(LINUX_USER_INSTALL),)
ifeq ($(DESTDIR),)
	sh scripts/install-user-path.sh "$(LINUX_USER_BIN_DIR)" uninstall
endif
endif

install-assets:
	$(INSTALL) -Dm644 resources/linux/$(APP_ID).desktop \
		$(APPLICATIONS_DIR)/$(APP_ID).desktop
	$(INSTALL) -Dm644 assets/icons/zetta-terminal-icon-128.png \
		$(ICON_128_DIR)/$(APP_ID).png
	$(INSTALL) -Dm644 assets/icons/zetta-terminal-icon-512.png \
		$(ICON_512_DIR)/$(APP_ID).png
ifneq ($(LINUX_USER_INSTALL),)
	# Reinstalling must not erase the profile action block generated by a running Zetta.
	mkdir -p "$(LINUX_USER_DESKTOP_DIR)"
	desktop_entry="$(LINUX_USER_DESKTOP_DIR)/$(APP_ID).desktop"; desktop_source="resources/linux/$(APP_ID).desktop"; if test -f "$$desktop_entry"; then if grep -Fqx "# ZETTA MANAGED PROFILE ACTIONS BEGIN" "$$desktop_entry"; then if grep -Fqx "# ZETTA MANAGED PROFILE GROUPS BEGIN" "$$desktop_entry"; then desktop_source="$$desktop_entry"; fi; fi; fi; desktop_tmp="$$desktop_entry.tmp.$$$$"; if sed -e "s|^TryExec=.*|TryExec=$(BINDIR)/zetta|" -e "s|^Exec=[^[:space:]]*\(.*\)$$|Exec=$(BINDIR)/zetta\1|" -e "s|^Icon=.*|Icon=$(ICON_512_DIR)/$(APP_ID).png|" "$$desktop_source" > "$$desktop_tmp"; then if test -f "$$desktop_entry" && cmp -s "$$desktop_tmp" "$$desktop_entry"; then rm -f "$$desktop_tmp"; chmod 644 "$$desktop_entry"; elif chmod 644 "$$desktop_tmp"; then if mv -f "$$desktop_tmp" "$$desktop_entry"; then :; else rm -f "$$desktop_tmp"; exit 1; fi; else rm -f "$$desktop_tmp"; exit 1; fi; else rm -f "$$desktop_tmp"; exit 1; fi
endif
	$(MAKE) refresh-desktop-caches

uninstall:
	$(MAKE) uninstall-binary
	$(MAKE) uninstall-assets

uninstall-binary:
	$(RM) $(BINDIR)/zetta
	$(RM) $(BINDIR)/zmux
	$(RM) $(BINDIR)/zosh
	$(RM) $(BINDIR)/zosh-server
	$(RM) $(BINDIR)/mosh-server
	$(RM) $(BINDIR)/zwt
	$(RM) $(BINDIR)/zpager
	$(RM) $(BINDIR)/zntfy
	$(RM) $(BINDIR)/ztftp
	$(RM) $(BINDIR)/zhttp
	$(RM) $(BINDIR)/zcopy $(BINDIR)/zpaste
ifneq ($(LINUX_USER_INSTALL),)
	$(RM) "$(LINUX_USER_CLI_PATH)"
	$(RM) "$(LINUX_USER_BIN_DIR)/zmux"
	$(RM) "$(LINUX_USER_ZOSH_PATH)"
	$(RM) "$(LINUX_USER_ZWT_PATH)"
	$(RM) "$(LINUX_USER_ZPAGER_PATH)"
	$(RM) "$(LINUX_USER_ZNTFY_PATH)"
	$(RM) "$(LINUX_USER_ZTFTP_PATH)"
	$(RM) "$(LINUX_USER_ZHTTP_PATH)"
	$(RM) "$(LINUX_USER_BIN_DIR)/zcopy" "$(LINUX_USER_BIN_DIR)/zpaste"
endif
	$(MAKE) uninstall-user-path

uninstall-assets:
	$(RM) $(APPLICATIONS_DIR)/$(APP_ID).desktop
	$(RM) $(ICON_128_DIR)/$(APP_ID).png
	$(RM) $(ICON_512_DIR)/$(APP_ID).png
ifneq ($(LINUX_USER_INSTALL),)
	$(RM) "$(LINUX_USER_DESKTOP_DIR)/$(APP_ID).desktop"
endif
	$(MAKE) refresh-desktop-caches

refresh-desktop-caches:
	@if [ -z "$(DESTDIR)" ]; then \
		if command -v update-desktop-database >/dev/null 2>&1; then \
			update-desktop-database "$(if $(LINUX_USER_INSTALL),$(LINUX_USER_DESKTOP_DIR),$(PREFIX)/share/applications)"; \
		fi; \
		if command -v gtk-update-icon-cache >/dev/null 2>&1 \
			&& [ -f "$(PREFIX)/share/icons/hicolor/index.theme" ]; then \
			gtk-update-icon-cache -f "$(PREFIX)/share/icons/hicolor"; \
		fi; \
	fi

clean:
	$(CARGO) clean

endif

# The host's release packages, in $(PACKAGE_DIR): what a release publishes for
# people to install and for `zetta update`. Release automation runs it with
# RELEASE=1 on a native runner per target. Each script says what it makes.
PACKAGE_DIR ?= target/package
PACKAGE_TARGET ?= $(shell rustc -vV | sed -n 's/^host: //p')
PACKAGE_ARGS = "$(BUILD_TARGET_DIR)" "$(PACKAGE_TARGET)" "$(VERSION)" "$(PACKAGE_DIR)" $(UNIX_INSTALL_BINARIES)
package: build
ifeq ($(OS),Windows_NT)
	powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/package-windows.ps1 -BuildDirectory "$(BUILD_TARGET_DIR)" -Target "$(PACKAGE_TARGET)" -Version "$(VERSION)" -OutputDirectory "$(PACKAGE_DIR)"
else ifeq ($(UNAME_S),Darwin)
	sh scripts/package-macos.sh $(PACKAGE_ARGS)
else
	sh scripts/package-release.sh $(PACKAGE_ARGS)
	sh scripts/package-deb.sh $(PACKAGE_ARGS)
endif

# Standalone tools.
#
# `make build` produces the whole terminal, GPUI and all. A headless host such
# as a Raspberry Pi wants only the command-line tools, so these targets build
# them from their own crates instead of through the root package: nothing here
# compiles the GUI or its dependencies.
#
#   make install-tools RELEASE=1 TOOLS_BINDIR=$$HOME/bin
#   make build-tools TOOLS="zmux zosh"
#
# TOOLS picks the subset (default: every tool below except zwt and zntfy, which
# a headless host rarely needs). TOOLS_BINDIR is where install-tools puts them
# and defaults to BINDIR (on Windows, the directory `make install` uses);
# DESTDIR does not apply to an explicit TOOLS_BINDIR.
#
# They build into target/tools rather than target: the root package also builds
# `zmux` and `zosh-server`, from different crates, and sharing a target
# directory would have each overwrite the other's binary. `zmux` here is the
# standalone daemon, so it does not read Zetta's configuration for identity
# paths — the trade `crates/zmux` exists to make for a constrained host.
KNOWN_TOOLS := zmux zosh zosh-server zcopy zpaste zwt zpager zntfy ztftp zhttp
TOOLS ?= zmux zosh zosh-server zcopy zpaste ztftp zhttp zpager
ifeq ($(OS),Windows_NT)
TOOLS_BINDIR ?=
EXE := .exe
TOOLS_CARGO := $(CARGO_RUN)
else
TOOLS_BINDIR ?= $(BINDIR)
EXE :=
TOOLS_CARGO := $(ENV) -u DESTDIR $(CARGO_RUN)
endif
TOOLS_TARGET_DIR := target/tools
TOOLS_OUT_DIR := $(TOOLS_TARGET_DIR)/$(BUILD_PROFILE)

TOOL_CRATE_zmux := crates/zmux
# zmux-pty is the Windows pty helper; nothing else runs it, so it is neither
# built nor installed elsewhere.
TOOL_BINS_zmux := zmux$(if $(filter Windows_NT,$(OS)), zmux-pty)
TOOL_CRATE_zosh := crates/zosh
TOOL_BINS_zosh := zosh
TOOL_CRATE_zosh-server := crates/zosh/server
TOOL_BINS_zosh-server := zosh-server
TOOL_CRATE_zcopy := crates/zclip
TOOL_BINS_zcopy := zcopy
TOOL_CRATE_zpaste := crates/zclip
TOOL_BINS_zpaste := zpaste
TOOL_CRATE_zwt := crates/zwt
TOOL_BINS_zwt := zwt
TOOL_CRATE_zpager := crates/zpager
TOOL_BINS_zpager := zpager
TOOL_CRATE_zhttp := crates/zhttp
TOOL_BINS_zhttp := zhttp
TOOL_CRATE_ztftp := crates/ztftp
TOOL_BINS_ztftp := ztftp
TOOL_CRATE_zntfy := crates/zntfy
TOOL_BINS_zntfy := zntfy

ifneq ($(filter-out $(KNOWN_TOOLS),$(TOOLS)),)
$(error unknown TOOLS: $(filter-out $(KNOWN_TOOLS),$(TOOLS)); choose from: $(KNOWN_TOOLS))
endif

TOOLS_CRATES := $(sort $(foreach t,$(TOOLS),$(TOOL_CRATE_$(t))))
TOOLS_BINS := $(sort $(foreach t,$(TOOLS),$(TOOL_BINS_$(t))))
tools_crate_bins = $(sort $(foreach t,$(TOOLS),$(if $(filter $(1),$(TOOL_CRATE_$(t))),$(TOOL_BINS_$(t)))))

space := $(subst ,, )
comma := ,

.PHONY: build-tools install-tools

build-tools:
	$(foreach c,$(TOOLS_CRATES),$(TOOLS_CARGO) build $(CARGO_PROFILE_ARGS) --locked --manifest-path $(c)/Cargo.toml --target-dir $(TOOLS_TARGET_DIR) $(addprefix --bin ,$(call tools_crate_bins,$(c))) &&) true

install-tools: build-tools
ifeq ($(OS),Windows_NT)
	powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/install-tools.ps1 -SourceDirectory "$(TOOLS_OUT_DIR)" -Binaries $(subst $(space),$(comma),$(addsuffix $(EXE),$(TOOLS_BINS))) $(if $(TOOLS_BINDIR),-InstallDirectory "$(TOOLS_BINDIR)")
else
	$(foreach b,$(TOOLS_BINS),$(INSTALL) -Dm755 "$(TOOLS_OUT_DIR)/$(b)" "$(TOOLS_BINDIR)/$(b)" &&) true
endif
