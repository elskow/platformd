# Lint policy

The workspace runs [BeautifulRust](https://github.com/morganlinton/BeautifulRust)
lints. CI is the contract:

```
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

Configuration lives in exactly two places: `[workspace.lints]` in `Cargo.toml`
and `clippy.toml` next to it. Every crate opts in with `[lints] workspace = true`.
Do not add `#![deny(warnings)]` to a crate — a new toolchain would break the build.
Warnings-as-errors belongs in CI, where it is.

## What the config enforces

The load-bearing lints, and the bug each one prevents:

| Lint | What it catches |
|---|---|
| `clippy::unwrap_used` | a panic on a fallible path; `allow-unwrap-in-tests` exempts `#[test]` bodies, nothing else |
| `clippy::fn_params_excessive_bools` (`max-fn-params-bools = 0`) | `report(true)` at a call site; use a two-variant enum or two methods |
| `clippy::as_conversions`, `cast_possible_truncation`, `cast_sign_loss`, `cast_precision_loss` | a silent lossy cast; use `From` / `TryFrom` |
| `missing_debug_implementations` | a type you cannot inspect in a panic message |
| `unreachable_pub` | `pub` that nothing can reach, which is `pub(crate)` pretending otherwise |
| `clippy::wildcard_imports` | a glob that silently absorbs a new name (`use super::*` in tests is allowed) |
| `clippy::allow_attributes`, `allow_attributes_without_reason` | suppressions that outlive their cause |
| `undocumented_unsafe_blocks`, `multiple_unsafe_ops_per_block` | `unsafe` without a stated contract |

## Deviations, and why

Each is set in `Cargo.toml` with the same reasoning in a comment.

- **`missing_docs`, `missing_errors_doc`, `missing_panics_doc` — off.** These four
  crates are joined by path dependencies inside one repository and are never
  published. Documentation is reviewed, not compiler-enforced.
- **`clippy::exhaustive_enums` — off.** It would require `#[non_exhaustive]` on
  internal enums such as `Lifecycle`, `LoginOutcome` and `ResolveError` that this
  workspace matches exhaustively *on purpose*: a new variant must fail to compile
  at every consumer rather than fall through a wildcard arm.
- **`print_stdout`, `print_stderr` — off.** The daemon's supervisors and handlers
  report to stderr by design; there is no logger to route through, and journald
  collects it.

## Suppressions

Never `#[allow]`. A suppression is `#[expect(<lint>, reason = "<why>")]`, on the
narrowest item that can carry it, and it names the invariant that makes the lint
wrong here. `#[expect]` warns once the lint stops firing, so stale suppressions
surface on their own.

Two suppressions are house style because the alternative is worse:

- **`clippy::too_many_lines`** on a long `match` over every route, or on a test
  that is one table read top to bottom. Splitting those costs more clarity than it
  buys.
- **`clippy::as_conversions`** on a float-to-index cast whose range the caller has
  already bounded (`ratio` is `0.0..=1.0`), where `TryFrom` has no lossless
  equivalent.

## Conventions the linter cannot check

- **Secret-bearing types get a manual `Debug`.** `Account`, `AuthState`,
  `LoginAttempt`, `Session` and `SubmittedRow` print `<redacted>` for password
  verifiers, CSRF tokens, the signed-in account and submitted env text; `Response`
  prints header *names* only, because header values carry `Set-Cookie`. `{:?}` on
  a type holding an Argon2 hash is a credential leak, and deriving `Debug` is the
  default, so this is the one place to stop and think before adding a type.
- **A verification result is a witness type, not a `bool`.** `login_finish` takes a
  `Proof`, which only `login_check` can build: the struct holds a private token, so
  no call site can assert a verification it did not perform.
- **Cast 64-bit counters through 32 bits.** `u64 -> f32` loses precision and is
  linted; `crate::runtime::metrics::count_as_f32` does the 16-bit split once, and
  `count_as_f64` the 32-bit split. Call those rather than writing another cast.
- **A lock's `PoisonError` is an error, not something to swallow.** A silently
  dropped `if let Ok(guard) = lock()` turns "revoke this session" into a no-op
  that still reports success.

## Tests

`tests/architecture.rs` keeps the test layout honest alongside the layer rules
described in `ARCHITECTURE.md`. The two guards are `no_fs_in_inline_tests` and
`inline_tests_stay_small`; when the second fails, the fix is to move the block to
`tests/`, not to raise the cap.
