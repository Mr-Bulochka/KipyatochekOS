# Written offer of source code (GPL / LGPL / AGPL components)

kOS images bundle third-party programs and libraries from Alpine Linux v3.24
and other upstream projects, many of which are licensed under the GNU General
Public License (GPL), GNU Lesser General Public License (LGPL) or GNU Affero
General Public License (AGPL). The complete inventory, with the exact version,
license expression, source package (`origin`) and Alpine `aports` commit for
each package, is in `THIRD_PARTY_NOTICES.md`.

This document is the written offer required for distribution of binary works
under GPL v2 section 3, GPL v3 section 6, LGPL v2.1 section 6, LGPL v3 section
4 and AGPL v3 section 6.

## Where the corresponding source is available

For the Alpine Linux packages in the image, the corresponding source code is
the package's source tree in Alpine `aports` at the commit recorded for that
package in `THIRD_PARTY_NOTICES.md`:

- Alpine `aports` repository: <https://gitlab.alpinelinux.org/alpine/aports>
- a single commit: <https://gitlab.alpinelinux.org/alpine/aports/-/commit/COMMIT>
  (use the `aports commit` column of the package's row)
- Alpine v3.24 mirrors: <https://dl-cdn.alpinelinux.org/alpine/v3.24/>

Build scripts (APKBUILD) record the upstream URL and checksums from which the
upstream tarball can be fetched. Upstream projects are also referenced by the
`url` field of each package's `.PKGINFO`.

For Doom / doomgeneric, the GPL v2 source is included in this repository under
`games/doom/doomgeneric/` (license text in
`games/doom/doomgeneric/LICENSE` and `licenses/GPL-2.0.txt`). `doom1.wad` is
the freely redistributable shareware episode, not GPL software.

For third-party components not published by Alpine, the corresponding source
is the upstream project version matching the package version listed in
`THIRD_PARTY_NOTICES.md` (see the `origin` and `url` fields).

## Written offer on request

On request, kOS will provide a complete machine-readable copy of the
corresponding source code for any GPL, LGPL or AGPL component distributed in a
kOS image, on a medium customarily used for software interchange, for a charge
no more than the cost of physically performing the source distribution, for a
period of at least three years from the date the image was distributed.

Requests can be made through the project's GitHub issue tracker. Please name
the component (package name and version from `THIRD_PARTY_NOTICES.md`). This
offer is made for the GPL/LGPL/AGPL components only; it does not change their
licenses and does not add restrictions to the rights those licenses grant.

## License scope and aggregation

- The kOS project's own code (kernel, shell, desktop, utilities, build
  scripts, generated assets) is licensed under the PolyForm Noncommercial
  License 1.0.0 (see `LICENSE`). That license applies only to kOS's own code.
- Third-party components keep their own licenses. The GPL, LGPL and AGPL
  components remain under GPL, LGPL and AGPL respectively; kOS distributes them
  as separate, unmodified packages aggregated in the same image (mere
  aggregation of independent works on a distribution medium). kOS does not
  relicense them and does not impose the PolyForm Noncommercial terms on them.
- Canonical license texts are in `licenses/`.
