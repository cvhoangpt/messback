# Messback: working rules for Claude

## Branches and releases
- `main` must always be releasable: releases and in-app updates are built from it.
- One branch per feature or fix: `feat/<name>`, `fix/<name>`, `chore/<name>`. Push the branch;
  GitHub Actions workflow **CI** (`.github/workflows/ci.yml`, jobs `lint`, `test`, `build`) runs on every branch push.
- Workflows: **CI** (`ci.yml`), **Release** (`release.yml`: jobs `publish` on tags, `update-notes` when
  `RELEASE_NOTES.md` changes on main), **Cache** (`cache.yml`: job `warm-cache`).
- Open a pull request with `gh pr create` (base `main`). Merge it only after CI passes
  (`gh pr checks --watch`, then `gh pr merge --squash --delete-branch`). The owner may review first;
  otherwise Claude merges once CI is green.
- Everything goes through a pull request, docs and README included: `main` is protected
  (no direct pushes, no force-push or deletion, the CI checks `lint`, `test` and `build` must pass and the
  branch must be up to date with `main`; no required reviews). CI does not re-run on `main` after a merge.
- Tags (`vX.Y.Z`) only from `main`, and only when the owner says "Phát hành X.Y.Z" (release):
  bump version + `RELEASE_NOTES.md` on a `chore/release-X.Y.Z` branch, merge its PR, then tag `main`.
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
