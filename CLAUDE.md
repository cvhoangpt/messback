# Messback: working rules for Claude

## Branches and releases
- `main` must always be releasable: releases and in-app updates are built from it.
- One branch per feature or fix: `feat/<name>`, `fix/<name>`, `chore/<name>`. Push the branch;
  GitHub Actions (`.github/workflows/ci.yml`) runs clippy, tests and a debug build on every branch push.
- Open a pull request with `gh pr create` (base `main`). Merge it only after CI passes
  (`gh pr checks --watch`, then `gh pr merge --squash --delete-branch`). The owner may review first;
  otherwise Claude merges once CI is green.
- Trivial docs-only changes (README, comments, release-note wording) may go straight to `main`.
- Tags (`vX.Y.Z`) only from `main`, and only when the owner says "Phát hành X.Y.Z" (release).
  Never move or delete tags, never force-push `main`.

## Testing
- Test builds use the separate bundle id `com.cvh.messback.dev`:
  `cargo tauri build --debug --bundles app --config '{"identifier":"com.cvh.messback.dev"}'`.
- Never quit, kill or touch the installed Messback (`com.cvh.messback`); stop test processes by PID.
- Never open the owner's chats while testing (opening a chat marks it read).
- Before merging: `cargo clippy --all-targets`, `cargo test`, `node tests-js/inject_test.js src/inject.js`,
  and the security selftest (`MESSBACK_SELFTEST=1`, see README).

## Secrets
- Never commit or print `~/.tauri/messback.key` or its password; no personal data in this public repo.

## Other agents
- Gemini via `agy -p` may be used as an advisor; Claude verifies its output and makes the decisions.
  Don't let it edit files (`--dangerously-skip-permissions`) without the owner's OK.
