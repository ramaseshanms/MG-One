# Contributing to MG-One

Thank you for your interest in MG-One.  This document describes how to
contribute code, documentation, and bug reports to this project.

---

## Table of Contents

1. [Code of Conduct](#code-of-conduct)
2. [Developer Certificate of Origin (DCO)](#developer-certificate-of-origin-dco)
3. [Commit Convention](#commit-convention)
4. [Local Development Workflow](#local-development-workflow)
5. [Pull Request Process](#pull-request-process)
6. [Reporting Security Vulnerabilities](#reporting-security-vulnerabilities)

---

## Code of Conduct

All participants are expected to follow our
[Code of Conduct](CODE_OF_CONDUCT.md).  Be kind, be constructive.

---

## Developer Certificate of Origin (DCO)

This project requires the [DCO](https://developercertificate.org/).  By
adding a `Signed-off-by` trailer to every commit you certify that you have
the right to submit the contribution under the project license.

```
git commit -s -m "feat(detect): add CUSUM algorithm"
```

A commit without a `Signed-off-by` line will be rejected by CI.

To configure Git to add the sign-off automatically:

```bash
git config --global user.signingkey ""   # not required, DCO ≠ GPG
# add an alias for convenience
git config --global alias.cs "commit -s"
```

---

## Commit Convention

MG-One follows [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/).

```
<type>(<scope>): <short summary>

[optional body]

[optional footer(s)]
Signed-off-by: Your Name <you@example.com>
```

### Types

| Type       | When to use |
|------------|-------------|
| `feat`     | New user-visible feature |
| `fix`      | Bug fix |
| `perf`     | Performance improvement |
| `refactor` | Code restructuring with no behaviour change |
| `test`     | Adding or fixing tests |
| `docs`     | Documentation only |
| `ci`       | CI/CD pipeline changes |
| `chore`    | Build system, tooling, maintenance |
| `revert`   | Reverting a previous commit |

### Scopes (examples)

`core`, `detect`, `graph`, `rca`, `server`, `ffi`, `ci`, `deps`

### Rules

- Keep the subject line ≤ 72 characters.
- Use the imperative mood ("add", not "adds" or "added").
- Reference issues/PRs in the footer: `Closes #42`, `Refs #7`.
- Breaking changes must include `BREAKING CHANGE:` in the footer.

---

## Local Development Workflow

### Prerequisites

- **Rust stable** (pinned via `rust-toolchain.toml` — `rustup` picks it up automatically)
- `cargo-deny` for license and advisory checks: `cargo install cargo-deny`

### Format

```bash
cargo fmt --all
```

CI runs `cargo fmt --check`; unformatted code is rejected.

### Lint

```bash
cargo clippy --all-targets --all-features -- -D warnings
```

All clippy warnings are treated as errors in CI.

### Test

```bash
cargo test --all-features
```

Add tests in the same file as the code under test (`#[cfg(test)]` module) or
in `tests/` for integration tests.

### Docs

```bash
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features
```

Doc-comment every public item.  Missing docs are a warning-as-error in CI.

### License & Advisory Check

```bash
cargo deny check
```

This enforces the allow-list of licenses (Apache-2.0, MIT, BSD-*, ISC) and
checks for known security advisories in dependencies.

### Full pre-push check (recommended)

```bash
cargo fmt --all && \
cargo clippy --all-targets --all-features -- -D warnings && \
cargo test --all-features && \
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps && \
cargo deny check
```

---

## Pull Request Process

1. Fork the repository and create a feature branch from `main`.
2. Write code, tests, and doc-comments.
3. Run the full pre-push check above — fix all errors.
4. Open a pull request against `main` with a clear description of *what* and
   *why*.  Reference any related issues.
5. At least one maintainer review is required before merge.
6. Squash-merge is preferred for small changes; merge commits for larger
   feature branches.

---

## Reporting Security Vulnerabilities

**Do not open a public issue for security vulnerabilities.**
Please read [SECURITY.md](SECURITY.md) for our responsible-disclosure policy.
