# MusicMate

A music practice app in Rust. Plan: [docs/build-plan.md](docs/build-plan.md). Progress: [docs/progress.md](docs/progress.md).

## Check everything on your computer

```
cargo install --locked cargo-nextest cargo-llvm-cov cargo-deny
cargo xtask ci
```

`cargo xtask ci` runs the same checks as GitHub CI. Install [gitleaks](https://github.com/gitleaks/gitleaks) too if you want the secret scan locally.
