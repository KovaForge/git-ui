# AGENTS.md — KovaForge/git-ui

Forked from `Auto-Explore/GitComet` (AGPL-3.0). Keep `LICENSE-AGPL-3.0` and `NOTICE` intact.

## Branches & Grow-Together

- `dev` tracks upstream `Auto-Explore/GitComet` (`upstream/dev`). Keep it clean for syncs.
- `kovaforge` is the KovaForge fork branch. Record every fork patch in `PATCHES.md`.
- Never push to `upstream`. Push only to `origin` (`KovaForge/git-ui`) with your `git-<agent>` wrapper.

## Build & Verify

- Follow `cargo-fork` (`~/.agents/skills/cargo-fork/SKILL.md`): use plain `cargo` for tests/checks, and `CARGO_FORK_DISABLE=1 cargo build --release -p gitcomet` for release binaries.
- Primary binary is `git-ui` (`crates/gitcomet/Cargo.toml`).

## AX CLI

Use `git-ui` to open and drive the live window Mike is viewing:

- `git-ui open <path> [--commit <rev>] [--file <path>] [--branch <name>] [--new-window] [--json]`
- `git-ui status [--json]` (alias `state`)
- `git-ui select [--repo <path>] [--commit <rev>] [--file <path>] [--branch <name>] [--staged|--unstaged] [--json]`
- `git-ui focus [--repo <path>] [--json]`
- `git-ui refresh [--repo <path>] [--json]`
- `git-ui close <path> [--json]`

## Policy

- No commercial banners, Pro upsells, promo codes, Discord badges, or user survey prompts.
- No secrets, no em dashes, no unapproved sends.
