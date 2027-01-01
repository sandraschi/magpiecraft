# Working Headless (CLI and MCP)

The `magpiecraft-mcp` binary exposes the exact same command bus as the desktop app, for shell scripts (`--json`) and AI assistants (MCP over stdio).

## Command Line (`magpiecraft-mcp`)

Pass `--json` to any command for machine-readable output. Exit codes: `0` success, `1` command error, `2` invalid CLI arguments.

Common commands:

```powershell
# Inventory and search
magpiecraft-mcp status --json
magpiecraft-mcp library-add Comics "D:\Media\Comics" --kind comics
magpiecraft-mcp scan
magpiecraft-mcp browse
magpiecraft-mcp search harbour --limit 10 --json
magpiecraft-mcp stats --json

# Enrichment, posters, and Plex server source
magpiecraft-mcp poster-stats --json
magpiecraft-mcp harvest plex --json
magpiecraft-mcp harvest-status --json
magpiecraft-mcp plex-source sections --json
magpiecraft-mcp plex-source search --query "solaris" --json

# Curate safely (plan -> inspect -> apply --confirm -> undo --confirm)
magpiecraft-mcp review
magpiecraft-mcp plan-rename
magpiecraft-mcp apply-plan <plan-id> --confirm
magpiecraft-mcp undo <journal-id> --confirm

# Health, manifests, and subtitles
magpiecraft-mcp duplicates
magpiecraft-mcp manifest-write Comics
magpiecraft-mcp manifest-verify Comics
magpiecraft-mcp drives --json
magpiecraft-mcp subs "lib:1|Film (2020).mkv" --json
```

See `docs/TOOLS.md` for the full command and parameter reference.

## MCP Stdio Server

Register `magpiecraft-mcp` in Claude Desktop, Antigravity, Cursor, or any MCP stdio host:

```json
{
  "mcpServers": {
    "magpiecraft": {
      "command": "C:/Users/<you>/AppData/Local/Programs/MagpieCraft/magpiecraft-mcp.exe",
      "args": ["mcp"]
    }
  }
}
```

`stdout` carries pure JSON-RPC 2.0 only; logs go to `stderr`. Portmanteau tools:

- `media_catalog` (`status`, `libraries`, `browse`, `browse_pillar`, `stats`, `poster_stats`, `browse_export_tsv`, `library_problems`, `scan`, `series`, `continue`, `sources`, `plex_source`, `library_add`, `library_remove`, `settings`, `settings_set`)
- `media_search` (`search`, `item`, `enrichment`, `cd_identify`, `parse_classical`)
- `media_read` (`volume`, `page_offset`, `rtl`, `progress_get`, `progress_set`, `page_export`, `open`)
- `media_curate` (`review`, `plan_rename`, `plan_quarantine`, `plan_cleanup`, `plans`, `apply`, `journals`, `undo`)
- `media_health` (`duplicates`, `near_dupes`, `hash`, `manifest_write`, `manifest_verify`, `verify_status`, `verify_run`, `backup_status`, `backup_plan`, `drive_health`)
- `media_transform` (`presets`, `convert_plan`, `subs`, `subs_shift`, `subs_convert`, `subs_extract`, `subs_generate`)
- `media_onboard` (`apps`, `disks`, `harvest`, `harvest_status`) and `media_posters` (`import`, `sweep`, `stats`)
- `magpie_skill_read` and `magpie_llm_*` (status, list_models, select, set_key, evict, test)

Bundled workflow skills are also served as MCP resources (`resources/list` -> `skill://...`).
