# CLI Desk (unofficial window for Kite CLI)

A small Tauri app that runs Zerodha's Kite CLI in its own window. It does not handle
your credentials itself: you type them into Kite CLI.

## Release an update
1. Raise `version` in `src-tauri/tauri.conf.json`.
2. Run `.\scripts\release.ps1 -Repo yourname/cli-desk`.
3. Upload both files in `release/` to a GitHub release tagged `v<version>`.
   The repo must be public, or the app cannot download updates.

The first build you install must already have your real repo name, or it can never update.

## Signing key
`%USERPROFILE%\.tauri\cli-desk.key` signs updates (no password). Back it up and keep it
private. If it is lost, installed copies cannot accept new updates.
