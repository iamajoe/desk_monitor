# Retro: project

Entries in retro entry v1 format (factory `retro` area).

## R-1: Fresh repo has no commit or remote at build time
- Date: 2026-12-20
- Issue: SY-173
- Status: open
- Enforce: none
- Observation: build-issue needs an origin with a commit; a fresh repo with only untracked docs failed at worktree create, and docs were missing in the worktree.
- Proposal: detect no-commit/no-remote repos at entry and ask once; carry untracked required docs into the worktree.

