# Contributing to FERRIX

## License and sign-off

FERRIX is licensed under **GPL-2.0-only**. By submitting a contribution you
agree that it is licensed under the same terms. Every commit must be signed off
under the Developer Certificate of Origin (DCO) 1.1:

```
Signed-off-by: Your Name <your@email>
```

Use `git commit -s` to add the line. The full DCO text is available at
<https://developercertificate.org/>. There is no CLA: contributors keep their
copyright.

Changes inside `linux/` follow the upstream Linux kernel rules and must preserve
existing copyright notices and SPDX identifiers. Modified files must carry a
prominent notice that the file was changed and the date of the change.

## Provenance rules

- Do not add code from licenses incompatible with GPL-2.0-only (for example
  Apache-2.0-only, GPLv3-only, or proprietary code) without explicit maintainer
  review.
- Rust dependencies must pass `cargo deny check licenses` with the policy in
  `deny.toml`. For dual `MIT OR Apache-2.0` crates, use the MIT option; an
  Apache-2.0-only crate is not GPL-2.0-compatible.
- Keep Linux-syscall-note and other upstream exceptions intact in upstream
  files.
- When porting or translating code, keep attribution to the original authors and
  license.

## Rust style

- Format with `cargo fmt`; lint with `cargo clippy`.
- New files in FERRIX-owned directories start with
  `// SPDX-License-Identifier: GPL-2.0-only` (use the comment syntax of the file
  type).
- In the prototype kernel, unsafe code stays confined to architecture and
  memory-management boundaries and documents its invariants. `unsafe_op_in_unsafe_fn`
  is denied.

## Testing

- Prototype: `cargo xtask build --arch all` must pass.
- With QEMU installed, `cargo xtask run --arch x86_64` and `--arch aarch64` must
  print `FERRIX kernel`.
- Linux tree changes: build the affected configuration and describe the test in
  the commit message.
