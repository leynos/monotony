# Developer Guide

This guide explains the contributor workflow for the Monotony project.

## Spelling policy

Run `make spelling` to enforce en-GB-oxendict prose spelling. The gate
regenerates `typos.toml` on every run from the live shared estate dictionary
and the narrow repository policy in `typos.local.toml`, so a word added to the
shared dictionary needs no change here. Because the dictionary is live,
`typos.toml` is never drift checked in continuous integration. Edit the local
policy rather than changing generated entries by hand; any such edit is
overwritten on the next run.

`TYPOS_CONFIG_BUILDER_VERSION` in the `Makefile` pins the
`typos-config-builder` release the gate runs (currently `v0.1.3`). Raise it
together with the regenerated `typos.toml`, never on its own. The builder
requires Python 3.14 or newer, so the target passes `--python 3.14` and `uv`
fetches that interpreter when the host lacks one.

Fenced code blocks are ignored wholesale, but inline backtick spans are not:
the shared dictionary checks their contents like any other prose. An
intentionally US-spelled identifier quoted inline therefore needs a narrow
pattern in the `typos.local.toml` `[patterns] ignore` list, scoped to the exact
span, for example:

```toml
[patterns]
ignore = [
  "`color`",
  "`mold`",
]
```

Prefer that over a word-level entry in `[words] accepted`, which would also
excuse the same US spelling in ordinary prose. Move a long or repeatedly quoted
example into a fenced block instead of broadening the pattern.

Architectural rationale for the clock abstraction and the `test-util` feature
boundary lives in [clock design](clock-design.md). Path ownership and
repository boundaries live in [repository layout](repository-layout.md).

## Fetching dependencies before tests

The footprint contract starts its own `cargo`, and so can the coverage run.
Cargo resolves dependencies while it holds the package-cache lock in
`$CARGO_HOME`, so a nested `cargo` that resolves cold can wait on another
repository's build for many minutes. The fix is to fetch once, before any test
starts, and to run the nested calls offline:

- `make test` runs `cargo fetch --locked` first. A failed fetch stops the run.
- `make test` then pays for the `trybuild` build before the timed pass. It
  builds the test binaries under the run's own flags (`--no-run`) and runs
  `compile_time` once, because `--no-run` leaves `trybuild`'s own build tree
  (`target/tests/trybuild`) empty. On a cold target the warm-up costs about 27
  s; the timed `compile_time` tests then take about 1 s and 2.5 s. The warm-up
  builds with `WARM_FLAGS`, which is `CARGO_FLAGS` without `--all-targets`, so
  build options (features, profile, target) belong in `CARGO_FLAGS` and follow
  into the warm-up, while runner-only options and test filters in `TEST_FLAGS`
  never reach it. A `TEST_FLAGS` override replaces the timed run's flags
  wholesale, so one that changes the build shape needs the same options in
  `CARGO_FLAGS` or `WARM_FLAGS`. It always runs the UI test, so a narrowed run
  such as `make test TEST_FLAGS=--lib` still pays for it; run
  `cargo test --lib` directly to skip it.
- `ci.yml` and `coverage-main.yml` run `cargo fetch --locked` as an
  unconditional step before the coverage step, with no `|| true`.
- The footprint contract sets `CARGO_NET_OFFLINE=true` on its `cargo` command,
  after its environment removals. Prepare a direct or offline run with
  `cargo fetch --locked` first; a crate the fetch missed then fails at once
  instead of waiting.

The estate lint rule `nested-cargo-offline-tests` checks all three.

## Local Workflow

Use `make all` as the public entrypoint for formatting, linting, and tests.
`make lint` runs rustdoc, Clippy, and Whitaker. `make test` prefers
`cargo nextest run` and falls back to `cargo test` when cargo-nextest is not
available. `make test-fast` is an alias for `make test`, which links with
`mold` by default on Linux. Compile-time API contracts live under
`tests/trybuild/` and run through the same test entrypoint with `trybuild`.
`make audit` derives the Rust workspace root with `cargo metadata`, logs
workspace member manifests, and runs `cargo audit` once from the workspace root.
`make coverage` uses `cargo llvm-cov` with `lld`.

Cognitive complexity is not gated by Clippy. Clippy's `cognitive_complexity`
scores code after macro expansion, so it counts branching a macro generated,
and neither `Cargo.toml` nor `clippy.toml` enables it. Whitaker's experimental
`macro_aware_cognitive_complexity` gates it at `max_complexity = 9`,
CodeScene's ceiling. `dylint.toml` opts in with
`[whitaker] experimental = ["macro_aware_cognitive_complexity"]`. Fix a finding
by extracting named helpers, never by raising the threshold.

The test suite runs once per pull request, in `ci.yml`'s coverage step. That
step runs the same tests `make test` runs except the doctests, which
`build-test` runs in a step of its own with
`cargo test --doc --workspace --all-features`. The repository used to carry an
`act-validation.yml` workflow that ran `make test WITH_ACT=1`, but nothing reads
`WITH_ACT` and no test is gated on Act, so that workflow ran the whole suite a
second time and was removed. The coverage steps in `ci.yml` and
`coverage-main.yml` pass `features: test-util`, the crate's one feature, so
`make test`'s `--all-features` selects the same tests as the coverage run.
`tests/workflow_suite_contract.rs` holds the split.

## Coverage publication

Main owns both persistent coverage outputs, following concordat's CV-005 rule.
[ADR 001](adrs/adr-0001-main-owned-coverage-publication.md) records the
decision and its rationale; this section is the operational summary. Pull
requests measure coverage in `ci.yml` with `with-ratchet: 'true'` and
`publish-artefact: 'false'`, so they check the ratchet against the stored
baseline and do nothing else: no pull request uploads a report, runs
`cs-coverage`, receives `CS_ACCESS_TOKEN`, or contacts `codescene.io`.
CodeScene accepts an upload only for an analysed branch, which a pull request
head is not, and its check mode fails on every project whose coverage gates are
off. What the split takes off the pull request is the call to the service; the
CLI archive is already pinned by digest.

`.github/workflows/coverage-main.yml` is the one publisher. It runs on a push to
`main` and on dispatch, writes the ratchet baseline, and uploads to CodeScene
only when both hold:

- a `Check CodeScene token` step, whose sole command is
  `echo "available=${{ secrets.CS_ACCESS_TOKEN != '' }}" >> "$GITHUB_OUTPUT"`,
  reports the token as set; the expression is evaluated before the shell runs,
  so the step binds nothing;
- `github.ref == 'refs/heads/main'`, since a dispatch may name any branch.

The upload passes the token only as `access-token`, never through an `env`: the
upload action is composite and hands its step's `env` to the nested steps it
runs. The concurrency group is `${{ github.workflow }}-${{ github.ref }}` and
never cancels, so runs for the same ref never overlap and, for triggered runs
(push and dispatch), uploads land in commit order and the newest baseline wins.
Runs on other refs may overlap a `main` run, but the upload's ref conjunct
keeps them from publishing. A manual "Re-run jobs" on an older `main` run is an
operator action: it keeps its old SHA and republishes that commit's coverage
and baseline until the next push supersedes it. Two gaps are known and
accepted. A Dependabot pull request merged by the automerge workflow with
`GITHUB_TOKEN` fires no push, so it publishes nothing until the next push to
`main` (shared-actions #518). A dispatch that replaces a pending push uploads
the same or a newer commit, but `generate-coverage` saves the baseline only on
a push, so the baseline stays one commit behind until the next push
(shared-actions #518).

`make test-workflow-contracts` holds the rule by running
`cv005-contracts check`, the shared contract library in `leynos/shared-actions`
(`packages/cv005-contracts`), from a full commit named by `CV005_CONTRACTS_REF`
in the Makefile, and CI runs it in a "Check the CV-005 contracts" step. A fix
to the rules is therefore a pin bump. The target needs `uv`, which fetches the
Python 3.13 the library runs under. The repository's only parameter is
`repository` in `.github/cv005.toml`. The library's own suite proves each rule
refuses the shape it exists to refuse, so this repository keeps no copy of the
readers or the refusal cases. The pull-request clauses run over every workflow
a pull request can reach through local `uses:` calls, the host and token
clauses read every scalar in each document, the upload condition is split on
`&&` with any `||` refused, and workflows are read strictly: a duplicate key is
refused rather than silently resolved, and a reading failure exits 2 rather
than passing.

## Clock extension boundary

`MonotonicClock` remains the stable one-method production trait. Add
elapsed-time conveniences to `MonotonicClockExt` instead of adding default
methods to `MonotonicClock`, so downstream implementors do not need to update
their core trait implementations for minor releases.

Keep `MonotonicClockExt` limited to monotonic measurement. Sleeping, timers,
timeouts, retry cadence, async runtime integration, and accelerated logical
time are consumer-owned policy and must stay outside Monotony's production API.

## Test utility boundary

Deterministic clocks live behind the opt-in `test-util` feature so downstream
integration tests can use them without changing Monotony's default production
surface. `ManualMonotonicClock` is the single-owner manual test clock, while
`SharedManualMonotonicClock` is the cloneable test helper for cases where code
under test owns one clock handle and the test advances time through another.

Do not make sleeper policy part of `SharedManualMonotonicClock`. Tests that
need waiting behaviour should define a local sleeper or timer adapter and use
the shared manual clock only to observe and advance monotonic time.

## Tooling

Development builds use LLVM, the default codegen backend. On Linux targets,
`.cargo/config.toml` configures clang to link with `mold`. `make test-fast` is
an alias for `make test`. Coverage generation uses `lld` because LLVM coverage
tooling expects LLVM-compatible linker behaviour.

Install `clang`, `lld`, `mold`, `python3`, `uv`, and `cargo-audit` before
running the full generated workflow locally on Linux.

### Security audit ignores

Security audit jobs may set `CARGO_AUDIT_IGNORES` for narrowly scoped RustSec
advisories that affect unused or tooling-only dependency paths. Keep each
ignore tied to a documented runtime impact analysis, and remove it when the
affected dependency leaves the graph or the project starts using the advised
runtime path.

## The build standard

Development, test, lint, and typecheck builds use the parallel `rustc` frontend
(`-Zthreads=8`) and, on Linux, the `mold` linker (`-Clink-arg=-fuse-ld=mold`).
These are defaults in `.cargo/config.toml`, which Cargo discovers on its own,
so a bare `cargo build` gets them. `mold` ships for Linux only, so the linker
flag lives in a Linux-only table and macOS and Windows keep their platform
linker. Cargo selects one `rustflags` source rather than merging them, so every
source repeats the same flags apart from the linker.

An assigned `RUSTFLAGS` replaces the configuration's flags, so the Makefile
recipes that set it compose the standard's flags onto any inherited value (CI's
`setup-rust` exports one). Two builds are deliberately excluded: coverage
assigns `RUSTFLAGS` without the fast flags, because a measurement should not
depend on them, and the release recipe and workflow keep the platform linker,
because they assign `RUSTFLAGS` (even an empty value displaces the
configuration). Cargo has no per-profile `rustflags`, so a direct
`cargo build --release` takes the configuration's flags unless `RUSTFLAGS` is
assigned too.

On Linux, install `mold` before building: the configuration names it, so a
build without it fails at link time. CI installs it through `setup-rust`'s
`install-mold` input. `tests/build_standard_contract.rs` holds the standard. It
reads the configuration sources, the commands `make -n` prints for each
development target on a Linux host and a macOS host (each keeping the caller's
own `RUSTFLAGS`) and for each coverage and release target on a Linux host, and
the `setup-rust` steps of the CI workflows (each must pass `install-mold`), so
a flag lost through a recipe or workflow edit fails there. The decision is
recorded in [ADR 002](adrs/adr-0002-rust-build-standard.md). The contract runs
`make -n`, so a direct `cargo test` needs GNU make on the `PATH`. It fails when
`make` is missing instead of skipping, so a missing tool cannot read as a pass.

CI also installs `clang` and `lld` through `setup-rust`'s `install-clang-lld`
input, which installs both on Linux and fails the job unless `clang` and
`ld.lld` resolve on `PATH`; the workflows carry no hand-rolled `apt-get` step.
Both inputs skip with a notice on other platforms and set no linker flag, so
`.cargo/config.toml` and the coverage step's environment still choose which
linker runs. `tests/linker_provisioning_contract.rs` reads the parsed
`setup-rust` step of each CI workflow and asserts both inputs are `'true'` and
that no step installs a linker by hand.

### Cranelift

LLVM is the default codegen backend: the estate standard dropped Cranelift,
with review due 14 May 2027 (see the
[concordat decision record](https://github.com/leynos/concordat/blob/main/docs/adrs/adr-0004-cranelift-is-not-part-of-the-rust-build-standard.md)).
The Cranelift selection in `.cargo/config.toml` is commented out; uncommenting
it is a persistent opt-in and must come with `SELECTED = true` in
`tests/build_standard_support/cranelift.rs`. For a one-off opt-in, pass
`--config 'profile.dev.codegen-backend="cranelift"'`; Cranelift does not
unwind, so no test may rely on a caught panic under it. An inherited
`CARGO_PROFILE_*_CODEGEN_BACKEND` can still select it. Coverage selects LLVM
explicitly (`CARGO_PROFILE_DEV_CODEGEN_BACKEND=llvm`), because instrumentation
needs it, and release builds use the release profile.

## Development build footprint

The repository follows the Concordat `rust-dev-build-footprint` rule.
`Cargo.toml`'s default development profile sets `incremental = false` and
`debug = 0`, and the test profile inherits both, so builds keep no incremental
state and no debug information and write far fewer intermediate artefacts. The
trade-off is that a debugger sees no symbols or line tables in a default
development build and every rebuild recompiles whole crates. To debug, run with
`CARGO_PROFILE_DEV_DEBUG=true`; to rebuild incrementally, set
`CARGO_INCREMENTAL=1`. `.cargo/config.toml` also sets
`[unstable] embed-metadata = false`, the native Cargo key for nightlies from
2026-07-31, so Cargo coordinates metadata output itself. No raw rustc metadata
flags are used, and the pin is not moved to suit the key.
`tests/footprint_contract.rs` asks Cargo itself (`--unit-graph` and
`config get`, which compile nothing) for the effective profiles and the key, so
an override in any configuration file Cargo merges is caught as well as the
manifest's own table.

## Consumer check

`[package.metadata.df12.consumer]` in `Cargo.toml` declares how the crate is
checked as a new dependant would use it: built from its packaged archive, at
`rust-version`, with freshly resolved dependencies. `consumer/canary.rs` is the
program the check builds and runs. It must use the public API and need no
network, credential or fixture.

The check is the `fresh-consumer` action in `leynos/shared-actions`; its README
describes every key. CI runs it in `.github/workflows/fresh-consumer.yml`, on
every pull request that changes more than documentation, and weekly, because a
dependency's release can break a consumer with no change here. A failed weekly
run raises an issue. The check is not required for merging.

## YAML lint

`make lint` runs `make yamllint` and `make actionlint` as prerequisites.
`make yamllint` runs `yamllint --strict` over every tracked `.yml` and `.yaml`
file, reading `.yamllint.yml`, which extends the estate base
`.yamllint-estate.yml` (a verbatim copy of the concordat canon; do not edit
it). The base ignores Helm chart templates (`**/charts/**/templates/`), so a
tracked file there is passed to yamllint but not checked, and a local `ignore`
in `.yamllint.yml` replaces that entry rather than adding to it. Run it from
the repository root, because yamllint resolves `extends` against the current
directory. `make actionlint` checks the GitHub Actions workflows, accepting the
runner labels in `.github/actionlint.yaml`, and runs ShellCheck over their Bash
and `sh` `run:` scripts when it is on `PATH` (it skips PowerShell steps).

Install the tools locally at the versions CI uses:
`uv tool install yamllint==1.38.0`, and the `actionlint` 1.7.12 and
`shellcheck` 0.11.0 release binaries (a package manager's builds can differ and
change what the lint reports). CI installs the same pinned versions with the
`install-yaml-lint` action of `leynos/shared-actions` before it runs
`make lint`. The `YAMLLINT` and `ACTIONLINT` variables name the commands when
they are not on `PATH`.

## Running uv through the helper

Every `uv` call in the Makefile goes through `scripts/uv_gate.py`, a copy of
the helper in
[shared-actions](https://github.com/leynos/shared-actions/tree/main/uv_gate),
with one exception, which does not use the helper: the spelling baseline
requires typos-config-builder at a release tag to be called directly. The
helper cleans the environment, uses the global uv cache, runs offline first,
and goes online at most once, only when uv proves a cache entry, a managed
Python or a Git source is missing. The copy is vendored byte for byte and is
never edited in place: the concordat `uv-gate-baseline` rule audits its digest,
so the repository's file-length and scripting-stack conventions do not apply to
it. A caller's `UV=/path/to/uv` is honoured by putting that uv's directory on
`PATH`, so the executable must be named `uv`. A Git-sourced tool that is not
cached yet needs uv 0.11.28 or newer; with an older uv, running the tool once
with `uvx` warms the cache.

## Mutation testing

`.github/workflows/mutation-testing.yml` runs cargo-mutants daily over what
changed, and over everything when started by hand, through the shared
`shared-actions` workflow. It is informational: a surviving mutant points at a
test gap and blocks nothing.
