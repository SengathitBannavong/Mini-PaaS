# AGENTS.md

Rules for anyone (human or agent) changing this repo. Structure rules follow the Linux kernel coding style; comment rules follow pstack.

## Project rules (take precedence)

- Code, comments and repo docs in English. Admin UI text in Vietnamese.
- Commit style: `type(scope) summary (closes #N)` or `(refs #N)`. The maintainer tests and commits; agents do not commit or push.
- Secrets (API key, admin password, session token, App env values) never go into logs, the SQLite history, SSE events, or git.
- The repo is public: no personal data in issues, commits or docs.
- Terms: use the words in [docs/concepts/glossary.md](docs/concepts/glossary.md) (Replica, Route, Version, Deployment). Invariants: [ARCHITECTURE.md](ARCHITECTURE.md#invariants).
- A change to behaviour updates the doc that describes it (`docs/reference/api*.md`, `docs/concepts/*.md`, …) in the same change.

## Checks

Run before handing work back. In Claude Code, `.claude/hooks/lint.sh` runs formatter + linter after every edit.

| What | Command (from `minipaas/`) |
|---|---|
| Format | `cargo fmt` |
| Lint (function length, params, complexity, TODO, `allow` reasons) | `cargo clippy --all-targets` (thresholds in `clippy.toml`, `[lints]` in `Cargo.toml`) |
| Rust tests | `cargo test` |
| UI lint (length, complexity, depth, params, `one-var`, `prefer-const`, TODO) | `cd ui && npm run lint` (`.oxlintrc.json`) |
| UI types + tests | `cd ui && npm run build && npm test` |

The lint rules are errors and the code passes them all. Don't silence one with `#[allow]` / `oxlint-disable` unless the reason holds (see comment rule 5); split the function instead.

## Judgment rules (no tool checks these)

### Functions and helpers
- A function does one thing. If its name needs "and", split it.
- A function with nested branches must be short; a flat `match` may be long. Use early returns to keep nesting ≤ 3.
- More than 4 parameters: group related ones into a struct.
- Extract a helper when a block has a nameable purpose, not only when it is reused. The helper's name states that purpose, so it needs no comment.
- Don't add a wrapper that has one caller and only forwards arguments.
- Keep helpers private (no `pub`, not exported) unless another module needs them.

### Variables and names
- 5–10 locals per function at most; more means the function does too much.
- Narrowest scope; prefer immutable.
- Name length scales with scope: `deploy_lock` for a shared field, `i` / `n` / `id` in a 5-line block. No Hungarian notation.
- `snake_case` in Rust, `camelCase` for TS values, `PascalCase` for types and components.
- Use `primary/secondary`, `allowlist/denylist` in new code.

### Comments
Default: delete. Keep a comment only if it is one of:
1. a license header;
2. behaviour forced by something we can't change (Docker Engine API, hyper, browsers, HTTP spec), with the source cited;
3. a doc comment (`///`, JSDoc) on a public item that states its contract, not its signature;
4. a concurrency or ownership contract the code can't express (which lock guards what, when a guard is dropped);
5. a tool directive with its reason: `#[allow(lint, reason = "…")]`, `// oxlint-disable-next-line rule -- reason`;
6. a link to an issue or RFC that explains a constraint.

Always delete: narration of what the code does, banners, commented-out code, history ("changed X because Y"), `TODO` without an issue link.

If a comment explains a surprise in our own code, fix the code instead (rename, extract, add a type). A comment like "must be called before X" or "never empty here" is a rule: turn it into a type, then `debug_assert!`, then a test; keep the comment only if none fits. If you can't verify a type-2 comment against the dependency's docs, keep it and flag it for review.

## Delegation (Claude Code)

The main agent plans, decides, reviews. Mechanical work goes to subagents in `.claude/agents/`:

| Task | Agent |
|---|---|
| Design, API, schema, debugging an unknown cause, comment keep/delete decisions, final review | main agent |
| Read-heavy search ("who calls X", "where is Y set") | `searcher` (haiku) |
| Mechanical edit with a full spec (rename, lint fixes, tests from a list) | `mechanical-editor` (sonnet) |
| ≤ 3 edits in 1 file | main agent, inline |

- Delegate only what can be fully specified: goal, files in scope and out of scope, verification command. Make design decisions first.
- A subagent never changes public APIs, the schema, or files outside its scope.
- Accept a result only after the checks above pass, and review the diff, not the summary.
- Two failed verifications: the main agent takes over. Tasks touching the same files never run in parallel.
