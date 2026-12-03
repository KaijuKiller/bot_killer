# Working agreement for Claude Code in this repository

These rules apply in every session unless the maintainer says otherwise in that session.

## Answering and acting
- When the maintainer asks a question, answer it first, before continuing any other work.
- "How do I…" / "where is…" questions get instructions, not actions.
- Do only what was asked. Before any action that wasn't requested, ask first.

## GitHub
- Ask before any GitHub action that wasn't explicitly requested: pushes, merges, closing or commenting on PRs and
  issues, workflow runs, releases, and repository settings or rulesets.
- This environment's proxy blocks writes to repository settings and rulesets, and blocks GraphQL. Don't attempt
  them; give the maintainer the steps instead.
- Claude cannot see GitHub's web UI. When describing where a setting lives, say the directions are from memory and
  labels may differ, then verify the result afterwards by reading the REST API.
- When checking whether something is ready (a release, the repo going public), report everything relevant in one
  complete list, including untested areas and known gaps, not only the part that was named.

## Commits
- Commit author: `kaijukiller <85214566+KaijuKiller@users.noreply.github.com>` (already set in the repo's git config).
  Never use any other email address in commits or public files.
- Before pushing: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. After changing
  dependencies, regenerate `THIRD-PARTY-NOTICES.txt` with `python3 packaging/third_party_notices.py THIRD-PARTY-NOTICES.txt`
  and update `CHANGELOG.md` under "Unreleased".
- `packaging/build.sh` deletes and recreates `dist/`; don't run it while `dist/` holds files that are still needed.
