# Attribution and Upstream Notice

FERRIX is based on the Linux kernel.

- **Upstream project**: Linux kernel
- **Upstream version**: 7.4.0 (*Baby Opossum Posse*)
- **Upstream tree in this repository**: `linux/`
- **Upstream source archive**: `linux-7.4.tar.xz`
- **Upstream copyright**: Copyright (C) 1991-2026 Linus Torvalds and the Linux
  kernel contributors. Individual files retain their own copyright notices.
- **Upstream license**: GPL-2.0-only, with the Linux-syscall-note exception for
  designated UAPI files. See `linux/COPYING`, `LICENSES/`, and the SPDX identifier in
  each source file.

## Modifications

- The `linux/` directory is copied from the upstream Linux 7.4.0 release
  tarball. FERRIX modifications to that tree are recorded in
  `docs/modifications.md` and marked in modified files with a notice and date,
  as required by GPL-2.0 section 2(a).
- The `kernel/` directory is an independent FERRIX bring-up prototype. It is
  not part of upstream Linux and is also licensed GPL-2.0-only.

## License texts

- `LICENSE`, `COPYING`: plain GPL-2.0 text (kept at the repository root for
  GitHub license detection).
- `linux/COPYING`: upstream Linux licensing statement.
- `LICENSES/preferred/GPL-2.0`: GNU General Public License version 2.
- `LICENSES/exceptions/Linux-syscall-note`: the Linux syscall exception.
- Other license texts shipped by Linux are preserved under `LICENSES/`.

## Trademarks

Linux is a registered trademark of Linus Torvalds. FERRIX uses the word "Linux"
only to identify the upstream kernel, its license, and ABI compatibility.
FERRIX is an independent project and is not affiliated with, endorsed by, or
sponsored by the Linux Foundation or Linus Torvalds.
