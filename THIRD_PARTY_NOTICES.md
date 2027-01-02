# Third-Party Notices

kOS is built on top of Alpine Linux v3.24 packages and includes
components under many different free and open-source licenses. This file is
generated automatically from the `.PKGINFO` metadata of every package in
`build/pkgs/*.apk` by `build/gen_third_party.py`; re-run that script whenever
the package set changes.

## Summary

- Packages in the image: **547**
- License expressions: **94**
- kOS's own code: PolyForm Noncommercial 1.0.0 (see `LICENSE` and below)
- Canonical license texts: `licenses/`
- Written offer of source code for GPL/LGPL/AGPL components: `SOURCE_OFFER.md`

### License expressions across packages

| License expression | Packages |
| --- | ---: |
| MIT | 91 |
| GPL-2.0-or-later | 66 |
| LGPL-2.1-or-later | 48 |
| BSD-3-Clause | 43 |
| custom | 27 |
| GPL-3.0-or-later | 25 |
| Apache-2.0 | 17 |
| BSD-2-Clause | 12 |
| GPL-2.0-only | 12 |
| GPL-2.0-or-later AND LGPL-2.1-or-later | 12 |
| X11 | 11 |
| LGPL-2.0-or-later | 10 |
| ISC | 9 |
| LGPL-3.0-or-later | 9 |
| MIT AND SGI-B-2.0 AND BSL-1.0 | 9 |
| Zlib | 8 |
| MPL-2.0 | 7 |
| SSH-OpenSSH | 7 |
| BSD-3-Clause AND GPL-2.0-or-later | 6 |
| MPL-2.0 OR LGPL-2.0-or-later | 6 |
| GPL-2.0-or-later AND LGPL-2.0-or-later AND BSD-3-Clause AND MIT | 4 |
| LGPL-2.1-only | 4 |
| LGPL-2.1-or-later AND GPL-2.0-or-later | 4 |
| AFL-2.1 OR GPL-2.0-or-later | 3 |
| GPL-2.0-or-later OR LGPL-3.0-or-later | 3 |
| GPL-3.0-or-later AND ( GPL-2.0-or-later OR LGPL-3.0-or-later ) | 3 |
| GPL-3.0-or-later AND GPL-2.0-or-later AND GPL-2.0-only AND GPL-1.0-only AND LGPL-2.1-or-later AND BSD-1-Clause AND BSD-3-Clause AND BSD-4-Clause-UC AND MIT AND Public-Domain | 3 |
| LGPL-2.1-or-later OR MPL-1.1 | 3 |
| Net-SNMP | 3 |
| Vim | 3 |
| BSD-3-Clause OR GPL-2.0-or-later | 2 |
| GPL-2.0-or-later AND 0BSD AND Public-Domain AND LGPL-2.1-or-later | 2 |
| GPL-2.0-or-later AND LGPL-2.0-or-later | 2 |
| GPL-2.0-or-later AND LGPL-2.1-or-later AND BSD-2-Clause | 2 |
| GPL-2.0-or-later OR LGPL-2.1-or-later | 2 |
| GPL-2.0-or-later OR XFree86-1.1 | 2 |
| GPL-2.0-or-later WITH cryptsetup-OpenSSL-exception | 2 |
| GPL-3.0-or-later AND LGPL-2.1-or-later AND LGPL-3.0-or-later | 2 |
| MIT AND MIT-open-group AND HPND AND HPND-sell-variant AND LicenseRef-digital-equipment-corporation | 2 |
| MPL-2.0 AND MIT | 2 |
| OFL-1.1 | 2 |
| Public-Domain | 2 |
| blessing | 2 |
| bzip2-1.0.6 | 2 |
| curl | 2 |
| AGPL-3.0-only | 1 |
| Apache-2.0 OR GPL-2.0-or-later | 1 |
| BSD-2-Clause AND GPL-2.0-or-later | 1 |
| BSD-2-Clause AND custom | 1 |
| BSD-2-Clause OR GPL-2.0-only | 1 |
| BSD-2-Clause custom | 1 |
| BSD-3-Clause AND BSD-2-Clause AND ISC | 1 |
| BSD-3-Clause AND BSD-2-Clause AND ISC AND Beerware AND Public Domain | 1 |
| BSD-3-Clause AND IJG AND Zlib | 1 |
| BSD-3-Clause OR GPL-2.0-only | 1 |
| BSD-3-Clause-Clear | 1 |
| BSD-3-Clause-LBNL | 1 |
| BSD-4-Clause | 1 |
| BSD-4-Clause-UC | 1 |
| Bitstream-Vera | 1 |
| FDK-AAC | 1 |
| FTL OR GPL-2.0-or-later | 1 |
| GPL-2.0 | 1 |
| GPL-2.0-only WITH OpenSSL-Exception | 1 |
| GPL-2.0-or-later AND BSD-1-Clause | 1 |
| GPL-2.0-or-later AND LGPL-2.1-or-later AND BSD-3-Clause | 1 |
| GPL-2.0-or-later LGPL-2.0-or-later | 1 |
| GPL-2.0-or-later LGPL-2.1-or-later | 1 |
| GPL-3.0-only | 1 |
| GPL-3.0-or-later AND LGPL-3.0-or-later | 1 |
| GPL-3.0-or-later OR BSD-2-Clause | 1 |
| GPL-3.0-or-later OpenSSL | 1 |
| GPL-3.0-or-later WITH OpenSSL-Exception | 1 |
| ICU | 1 |
| Info-ZIP | 1 |
| LGPL-1.0-only | 1 |
| LGPL-2.0-or-later AND GPL-2.0-or-later | 1 |
| LGPL-2.0-or-later AND GPL-2.0-or-later AND MIT | 1 |
| LGPL-2.0-or-later AND MPL-1.1 | 1 |
| LGPL-2.1-or-later BSD-2-Clause | 1 |
| LGPL-3.0-or-later AND MIT | 1 |
| LGPL-3.0-or-later OR GPL-2.0-or-later | 1 |
| Libpng | 1 |
| MIT AND LGPL-2.1-or-later | 1 |
| MIT AND OFL-1.1 AND Apache-2.0 | 1 |
| MIT AND X11 | 1 |
| MIT custom | 1 |
| MIT-Modern-Variant AND GPL-2.0-only | 1 |
| NGPL | 1 |
| PSF-2.0 | 1 |
| Public Domain | 1 |
| TU-Berlin-2.0 | 1 |
| custom ISC | 1 |
| libtiff | 1 |

## Alpine Linux packages

Package metadata comes from the Alpine `.apk` archives themselves. Sources for
each package are the Alpine `aports` tree at the recorded commit:

- aports repository: <https://gitlab.alpinelinux.org/alpine/aports>
- aports commit for each row: <https://gitlab.alpinelinux.org/alpine/aports/-/commit/COMMIT>
- Alpine mirrors: <https://dl-cdn.alpinelinux.org/alpine/v3.24/>

| Package | Version | License | Origin | aports commit |
| --- | --- | --- | --- | --- |
| abseil-cpp-raw-logging-internal | 20250814.1-r0 | Apache-2.0 | abseil-cpp | 68b166903c9439e617b4208635153c7a647dc9f0 |
| abseil-cpp-strings | 20250814.1-r0 | Apache-2.0 | abseil-cpp | 68b166903c9439e617b4208635153c7a647dc9f0 |
| abseil-cpp-strings-internal | 20250814.1-r0 | Apache-2.0 | abseil-cpp | 68b166903c9439e617b4208635153c7a647dc9f0 |
| acl-libs | 2.3.2-r1 | LGPL-2.1-or-later AND GPL-2.0-or-later | acl | 8bac74716d06c84627ab02d101fd9d2bafd0a34c |
| aircrack-ng | 1.7-r5 | GPL-2.0-or-later | aircrack-ng | dffdfbedfbcb135527628123ad08e8cf1b1a5b8a |
| alpine-baselayout | 3.7.2-r1 | GPL-2.0-only | alpine-baselayout | 60a7585bbab2fa0f762504eb617dbca90216e31f |
| alpine-baselayout-data | 3.7.2-r1 | GPL-2.0-only | alpine-baselayout | 60a7585bbab2fa0f762504eb617dbca90216e31f |
| alpine-keys | 2.6-r0 | MIT | alpine-keys | b9f23becced4d7b3ccc0fa0f28530243ccd314a0 |
| alsa-lib | 1.2.15.3-r0 | LGPL-2.1-or-later | alsa-lib | 2939b0cfc6acaf6eeb012f4e371d46c537d4e9f9 |
| alsa-topology-conf | 1.2.5.1-r2 | BSD-3-Clause | alsa-topology-conf | 6b7407a41df2a929c342d2d606e308166a5e24dd |
| alsa-ucm-conf | 1.2.16.1-r0 | BSD-3-Clause | alsa-ucm-conf | c6af12e980103b5b83fca1801f40474df921c552 |
| alsa-utils | 1.2.15.2-r1 | GPL-2.0-or-later | alsa-utils | 30b1881b443299df053faa024bf4cc7abc95ea77 |
| aom-libs | 3.14.1-r0 | BSD-2-Clause AND custom | aom | ca6a710df98ad5e2b596cf06b44cd82a5ceefc4e |
| apk-tools | 3.0.15-r0 | GPL-2.0-only | apk-tools | 5c47f49251ba1169ace7b87cb772edd667668e90 |
| arp-scan | 1.10.0-r2 | GPL-3.0-or-later | arp-scan | 523c75702ec4346bb8d99feff3ab7feb3249e6f1 |
| at-spi2-core-libs | 2.60.5-r0 | LGPL-2.1-or-later | at-spi2-core | 127aabdda292243f9eddbf9d4690d52a167de5c3 |
| atkmm2.28 | 2.28.4-r1 | LGPL-2.0-or-later | atkmm2.28 | 6bd45b53fb316dc01bda59f5feaf1e127eb64f22 |
| avahi-libs | 0.9_rc4-r0 | LGPL-2.1-or-later | avahi | c8147a84799898ff9780bc4f3c179ccc141e8e67 |
| bash | 5.3.9-r1 | GPL-3.0-or-later | bash | 1522c3193610902d8493f9790a2755c11f21f26d |
| basu | 0.2.1-r2 | LGPL-2.1-or-later | basu | 6bd45b53fb316dc01bda59f5feaf1e127eb64f22 |
| bc | 1.08.2-r1 | GPL-3.0-or-later | bc | a9e2a2dc46f377eb25884f7fea9834492de7f518 |
| bind-libs | 9.20.30-r0 | MPL-2.0 | bind | 80227f99f7eadc13f52958639f797fa06a55fcbe |
| bind-tools | 9.20.30-r0 | MPL-2.0 | bind | 80227f99f7eadc13f52958639f797fa06a55fcbe |
| binutils | 2.45.1-r1 | GPL-2.0-or-later AND LGPL-2.1-or-later AND BSD-3-Clause | binutils | 673df4f3ce2e71e9bcfbf64939332917a35795fc |
| blkid | 2.42.3-r1 | LGPL-1.0-only | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| bridge-utils | 1.7.1-r2 | GPL-2.0-or-later | bridge-utils | 9024026ee6838388f8b87e52a17495786ed85d4e |
| brotli-libs | 1.2.1-r0 | MIT | brotli | 8313352127992a9d82e2c2024494f6c38a4dffb4 |
| btrfs-progs | 6.17.1-r1 | GPL-2.0-or-later | btrfs-progs | 0de8f5fdfa9f69b4ef3f92f1d764d7725666a534 |
| bubblewrap | 0.12.0-r0 | LGPL-2.1-or-later | bubblewrap | 21ce0edacfd8b359eeb3abc29fbd0b49b023ca1b |
| busybox | 1.37.0-r35 | GPL-2.0-only | busybox | 6886ccb041fe43c9cf0f1a76ad3d9a1f2a24785c |
| bzip2 | 1.0.8-r6 | bzip2-1.0.6 | bzip2 | 33283848034c9885d984c8e8697c645c57324938 |
| c-ares | 1.34.9-r0 | MIT | c-ares | 50f178d7a4c30ea44b54b7d4731ab58558c38b14 |
| ca-certificates | 20261020-r0 | MPL-2.0 AND MIT | ca-certificates | e78f5987166c6ffbe23f6472e2e8f040298fe2da |
| ca-certificates-bundle | 20261020-r0 | MPL-2.0 AND MIT | ca-certificates | e78f5987166c6ffbe23f6472e2e8f040298fe2da |
| cairo | 1.18.4-r1 | LGPL-2.1-or-later OR MPL-1.1 | cairo | e54632f6ef658146c2393a8cbd0368a3707d4991 |
| cairo-gobject | 1.18.4-r1 | LGPL-2.1-or-later OR MPL-1.1 | cairo | e54632f6ef658146c2393a8cbd0368a3707d4991 |
| cairomm1.14 | 1.14.6-r0 | LGPL-2.0-or-later AND MPL-1.1 | cairomm1.14 | afe5791a9fd39e1a8544d835a40ff18241fec48f |
| capitaine-cursors | 4-r1 | LGPL-3.0-or-later | capitaine-cursors | 4a47db5de7eb7d1880d4ff1b635a9a14fa2fb8e0 |
| cdparanoia-libs | 10.2-r14 | LGPL-2.1-or-later | cdparanoia | c878341873168fef6b5c91c8f5c924a1af67c7c3 |
| chromium | 158.0.8127.107-r0 | BSD-3-Clause | chromium | 04838047aed7b1cb4fb5bf3ef03124db72dfb2d6 |
| chromium-angle | 158.0.8127.107-r0 | BSD-3-Clause | chromium | 04838047aed7b1cb4fb5bf3ef03124db72dfb2d6 |
| chromium-common | 158.0.8127.107-r0 | BSD-3-Clause | chromium | 04838047aed7b1cb4fb5bf3ef03124db72dfb2d6 |
| cjson | 1.7.19-r1 | MIT | cjson | 635e41d25a7606d9f72c0ea5be747f133e7baa9d |
| coreutils | 9.11-r0 | GPL-3.0-or-later | coreutils | 8e261cdab4fd1bc77881cbff73b9ea962e9bd49f |
| coreutils-env | 9.11-r0 | GPL-3.0-or-later | coreutils | 8e261cdab4fd1bc77881cbff73b9ea962e9bd49f |
| coreutils-fmt | 9.11-r0 | GPL-3.0-or-later | coreutils | 8e261cdab4fd1bc77881cbff73b9ea962e9bd49f |
| coreutils-sha512sum | 9.11-r0 | GPL-3.0-or-later | coreutils | 8e261cdab4fd1bc77881cbff73b9ea962e9bd49f |
| crc32c | 1.1.2-r3 | BSD-3-Clause | crc32c | b72d47c7fa33383c57a5d347543b6a6d975d25f9 |
| cryptsetup | 2.8.6-r0 | GPL-2.0-or-later WITH cryptsetup-OpenSSL-exception | cryptsetup | d2f0440960e65952ee22c6b840faecb14d9f0173 |
| cryptsetup-libs | 2.8.6-r0 | GPL-2.0-or-later WITH cryptsetup-OpenSSL-exception | cryptsetup | d2f0440960e65952ee22c6b840faecb14d9f0173 |
| cups-libs | 2.4.21-r0 | Apache-2.0 | cups | a48e888d13f9b7ed32ce693a2d884f93846f5448 |
| curl | 8.23.0-r0 | curl | curl | c65a7b3f6d6bc4b3c0a8a6fff759d8fd05a167ce |
| dbus | 1.16.6-r0 | AFL-2.1 OR GPL-2.0-or-later | dbus | 66869b7995da16fb73be68f2f57ee7b225db5f5d |
| dbus-daemon-launch-helper | 1.16.6-r0 | AFL-2.1 OR GPL-2.0-or-later | dbus | 66869b7995da16fb73be68f2f57ee7b225db5f5d |
| dbus-libs | 1.16.6-r0 | AFL-2.1 OR GPL-2.0-or-later | dbus | 66869b7995da16fb73be68f2f57ee7b225db5f5d |
| device-mapper-event-libs | 2.03.35-r3 | GPL-2.0-or-later AND LGPL-2.1-or-later | device-mapper | a9f462dee63c7d522585e53f5c04b71eab563ec7 |
| device-mapper-libs | 2.03.35-r3 | GPL-2.0-or-later AND LGPL-2.1-or-later | device-mapper | a9f462dee63c7d522585e53f5c04b71eab563ec7 |
| dialog | 1.3.20260107-r1 | LGPL-2.1-only | dialog | a9e2a2dc46f377eb25884f7fea9834492de7f518 |
| diffutils | 3.12-r0 | GPL-3.0-or-later | diffutils | 75d3777e6a0e17aa6789dc7aa54cfc59ed9c1924 |
| directfb | 1.7.7-r8 | LGPL-2.0-or-later | directfb | 81718313f55b85e4727ef421addae5a8e3b0004e |
| dosfstools | 4.2-r2 | GPL-3.0-or-later | dosfstools | 9024026ee6838388f8b87e52a17495786ed85d4e |
| double-conversion | 3.4.0-r0 | BSD-3-Clause | double-conversion | f5a68812ed21e88e804fcc91715517696d37d6a3 |
| dracut | 111-r1 | GPL-2.0-or-later | dracut | 2c0394cfb4659652d5761d5bb01aafb6c2c90fd1 |
| dracut-core | 111-r1 | GPL-2.0-or-later | dracut | 2c0394cfb4659652d5761d5bb01aafb6c2c90fd1 |
| dracut-modules | 111-r1 | GPL-2.0-or-later | dracut | 2c0394cfb4659652d5761d5bb01aafb6c2c90fd1 |
| dracut-modules-network | 111-r1 | GPL-2.0-or-later | dracut | 2c0394cfb4659652d5761d5bb01aafb6c2c90fd1 |
| e2fsprogs | 1.47.4-r0 | GPL-2.0-or-later AND LGPL-2.0-or-later AND BSD-3-Clause AND MIT | e2fsprogs | 8683a6972cb245fbbdb535dad6435a9930bb9374 |
| e2fsprogs-extra | 1.47.4-r0 | GPL-2.0-or-later AND LGPL-2.0-or-later AND BSD-3-Clause AND MIT | e2fsprogs | 8683a6972cb245fbbdb535dad6435a9930bb9374 |
| e2fsprogs-libs | 1.47.4-r0 | GPL-2.0-or-later AND LGPL-2.0-or-later AND BSD-3-Clause AND MIT | e2fsprogs | 8683a6972cb245fbbdb535dad6435a9930bb9374 |
| encodings | 1.1.0-r0 | Public Domain | encodings | c690d2215724c06db60faa7a7de4b8f0d2720682 |
| ethtool | 7.0-r0 | GPL-2.0-only | ethtool | b9e1d64563797f21b5e69238e9129f27c1cea25f |
| eudev | 3.2.14-r6 | GPL-2.0-or-later | eudev | 4133df77f8cc98f92679b79de07736589fa48bff |
| eudev-libs | 3.2.14-r6 | GPL-2.0-or-later | eudev | 4133df77f8cc98f92679b79de07736589fa48bff |
| evtest | 1.36-r0 | GPL-2.0 | evtest | d3a95ea716b5839db1574bdf9ad0feb6779a5451 |
| exfatprogs | 1.4.1-r0 | GPL-2.0-or-later | exfatprogs | 61eb33f51c126e0400889da052cbc8fa2f8eb7bf |
| f2fs-tools | 1.16.0-r4 | GPL-2.0-or-later OR LGPL-2.1-or-later | f2fs-tools | 10eb4f0168edfceeafef1f374b87502b31ca8f67 |
| f2fs-tools-libs | 1.16.0-r4 | GPL-2.0-or-later OR LGPL-2.1-or-later | f2fs-tools | 10eb4f0168edfceeafef1f374b87502b31ca8f67 |
| faac | 1.31.1-r0 | GPL-3.0-or-later | faac | fd133eb9c5bdad4ab8aa2bda85a4b1a0ff18837b |
| faad2-libs | 2.11.2-r0 | GPL-2.0-or-later | faad2 | 333c64f70965994ccb525551c617af7974e39fc8 |
| fcft | 3.3.3-r0 | MIT | fcft | 126f49d6933d0227af8c1ecfb72468f92ca61ff1 |
| fdk-aac | 2.0.2-r4 | FDK-AAC | fdk-aac | 80739e9ec0682399ed55876d26966ea77d6242fb |
| ffmpeg-libavcodec | 8.1.4-r0 | GPL-2.0-or-later AND LGPL-2.1-or-later | ffmpeg | ef6414a7c503e2caa8afb933bc598b7861aea1db |
| ffmpeg-libavformat | 8.1.4-r0 | GPL-2.0-or-later AND LGPL-2.1-or-later | ffmpeg | ef6414a7c503e2caa8afb933bc598b7861aea1db |
| ffmpeg-libavutil | 8.1.4-r0 | GPL-2.0-or-later AND LGPL-2.1-or-later | ffmpeg | ef6414a7c503e2caa8afb933bc598b7861aea1db |
| ffmpeg-libswresample | 8.1.4-r0 | GPL-2.0-or-later AND LGPL-2.1-or-later | ffmpeg | ef6414a7c503e2caa8afb933bc598b7861aea1db |
| fftw-single-libs | 3.3.11-r0 | GPL-2.0-or-later | fftw | 961fdd748f4623133dcddb51b1169967b1657175 |
| ffuf | 2.1.0-r24 | MIT | ffuf | c02e0c037b032adc0301e2027ad0f3a1c0b98a7a |
| file | 5.47-r2 | BSD-2-Clause | file | a05d36fa86411cd0ce86d756f818e525d0eee1c3 |
| findmnt | 2.42.3-r1 | GPL-2.0-or-later | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| findutils | 4.10.0-r1 | GPL-3.0-or-later | findutils | 1a4e2ce6309586205b7e4c500c7ae287be39ea31 |
| flite | 2.2-r6 | BSD-4-Clause | flite | a9e2a2dc46f377eb25884f7fea9834492de7f518 |
| fmt | 11.2.0-r1 | MIT | fmt | b01c471c954a054e703baee3fa242df2cea570c1 |
| font-cascadia-code-nerd | 3.4.0-r0 | MIT AND OFL-1.1 AND Apache-2.0 | nerd-fonts | 848fcdb53aed890e8ab6727163adebf253f7f494 |
| font-dejavu | 2.37-r6 | Bitstream-Vera | font-dejavu | 59420f440b2e664f7be1a6e135a3175aab56cd51 |
| font-jetbrains-mono | 2.304-r2 | OFL-1.1 | font-jetbrains-mono | 83f00ed51ec0eff5ab2abc566f9fb41bf425b14f |
| font-opensans | 0_git20210927-r1 | Apache-2.0 | font-opensans | ec70c07cd7091d4a9147d34794ca22bf57851a26 |
| font-terminus | 4.49.1-r4 | OFL-1.1 | font-terminus | abec7d40d0a7660e575f18f6625e6d74f742ecf0 |
| fontconfig | 2.17.1-r1 | MIT | fontconfig | 07061cb5a28861b108b09adc09ebd4fd962e549f |
| foot | 1.27.0-r0 | MIT | foot | 1548ce344f0d30634c55adbf71830724a5fae32e |
| freetype | 2.14.3-r0 | FTL OR GPL-2.0-or-later | freetype | ad16b0afc1a315c4095a75ff72ebbe3cfa29b671 |
| fribidi | 1.0.16-r3 | LGPL-2.1-or-later | fribidi | 5c9b8291bfb31116907f54dad1c7e03fec51eddb |
| fstrm | 0.6.1-r4 | MIT | fstrm | fc95c59998285564fbcb0bfb2443898c62e10171 |
| gawk | 5.3.2-r2 | GPL-3.0-or-later | gawk | 730f2f5bdc97be98b2beee33f55134c622e6189c |
| gdb | 16.3-r4 | GPL-3.0-or-later AND LGPL-3.0-or-later | gdb | c042f67dd171cfa65f71de13731c30342ddfc473 |
| gdk-pixbuf | 2.44.7-r1 | LGPL-2.1-or-later | gdk-pixbuf | a21007f809f4d279cbce1345fb3c29af0887ffdc |
| git | 2.54.1-r0 | GPL-2.0-only | git | e1bb2d7fd69b2bbed321077da3085b8195abef69 |
| glib | 2.88.4-r1 | LGPL-2.1-or-later | glib | 5f610f5ee08259e73fa9f5cee64314f777abb8c5 |
| glibmm2.66 | 2.66.8-r0 | LGPL-2.1-or-later | glibmm2.66 | 38c5fd02efd566b22d13669793cb41590213db26 |
| glycin-heif | 2.1.5-r0 | MPL-2.0 OR LGPL-2.0-or-later | glycin | 78ed74f69dc1a13b83b66986968d454e415acf9a |
| glycin-image-rs | 2.1.5-r0 | MPL-2.0 OR LGPL-2.0-or-later | glycin | 78ed74f69dc1a13b83b66986968d454e415acf9a |
| glycin-jxl | 2.1.5-r0 | MPL-2.0 OR LGPL-2.0-or-later | glycin | 78ed74f69dc1a13b83b66986968d454e415acf9a |
| glycin-loaders-all | 2.1.5-r0 | MPL-2.0 OR LGPL-2.0-or-later | glycin | 78ed74f69dc1a13b83b66986968d454e415acf9a |
| glycin-svg | 2.1.5-r0 | MPL-2.0 OR LGPL-2.0-or-later | glycin | 78ed74f69dc1a13b83b66986968d454e415acf9a |
| gmp | 6.3.0-r4 | LGPL-3.0-or-later OR GPL-2.0-or-later | gmp | 206e7b39f7884d62a174aba4d33a42454518c1c2 |
| gnutls | 3.8.14-r0 | LGPL-2.1-or-later | gnutls | 2ddf7f7a12d7c11b6ced9c174508b9cce9879e32 |
| gobject-introspection | 1.86.0-r1 | LGPL-2.0-or-later AND GPL-2.0-or-later AND MIT | gobject-introspection | f48701aa97c725aaabe89f85bb040ce56954d0bd |
| gpm-libs | 1.20.7-r6 | GPL-2.0-or-later | gpm | e3d2af729b6fe8a91681816a9f01e88fdc08f55d |
| graphene | 1.10.8-r5 | MIT | graphene | 6bd45b53fb316dc01bda59f5feaf1e127eb64f22 |
| graphite2 | 1.3.14-r6 | LGPL-2.1-or-later OR MPL-1.1 | graphite2 | 0016c47e531622da02431c8958156d300ba3ec12 |
| grep | 3.12-r0 | GPL-3.0-or-later | grep | 4cbb86a7e5760f0f92903377ef35da450df3e1e6 |
| grim | 1.5.0-r0 | MIT | grim | 63e0874f4b1c08476d105b539f355395c8e49f9c |
| gsm | 1.0.23-r0 | TU-Berlin-2.0 | gsm | aa638de6f94994a5d6f56238d52795988df90778 |
| gst-plugins-bad | 1.28.3-r0 | GPL-2.0-or-later LGPL-2.0-or-later | gst-plugins-bad | 3a9f73115455709c59f4d4895c3562fecbb78c59 |
| gst-plugins-base | 1.28.3-r0 | GPL-2.0-or-later AND LGPL-2.0-or-later | gst-plugins-base | 5b722a808deeaaf6cb437c7ff6617e2e7adec0d1 |
| gstreamer | 1.28.3-r0 | LGPL-2.0-or-later | gstreamer | b9a0c60026b2d5cce0b74d5469ea49a2208c4a58 |
| gtk+3.0 | 3.24.52-r0 | LGPL-2.1-or-later | gtk+3.0 | 81ac3343fbf0ae01ce4105c13ae592294cad8843 |
| gtk-layer-shell | 0.10.1-r0 | LGPL-3.0-or-later AND MIT | gtk-layer-shell | da0413d829c68c5ce136a980277edc6522e5622d |
| gtk-update-icon-cache | 3.24.52-r0 | LGPL-2.1-or-later | gtk+3.0 | 81ac3343fbf0ae01ce4105c13ae592294cad8843 |
| gtk4.0 | 4.22.4-r0 | LGPL-2.1-or-later | gtk4.0 | c697330c5aef79c143b47481cce5e5b7eb1d2b42 |
| gtkmm3 | 3.24.10-r0 | LGPL-2.1-or-later | gtkmm3 | 38c5fd02efd566b22d13669793cb41590213db26 |
| gzip | 1.15-r0 | GPL-3.0-or-later | gzip | 83633a158291005671d07f7f24feb56d75044585 |
| harfbuzz | 13.2.1-r0 | MIT | harfbuzz | 0e23da21a00fc68f2e5ddc352354a9d11d12ee24 |
| harfbuzz-subset | 13.2.1-r0 | MIT | harfbuzz | 0e23da21a00fc68f2e5ddc352354a9d11d12ee24 |
| hdparm | 9.65-r2 | BSD-2-Clause OR GPL-2.0-only | hdparm | 84a227baf001b6e0208e3352b294e4d7a40e93de |
| hexdump | 2.42.3-r1 | BSD-4-Clause-UC | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| hicolor-icon-theme | 0.18-r0 | GPL-2.0-or-later | hicolor-icon-theme | 0d5b763d2fa803e7d71b4d2272a138842e4966fa |
| htop | 3.5.3-r0 | GPL-2.0-or-later | htop | abd41c49b2ddb16ddae447b8cce8d674c4ed71e5 |
| hwdata-pci | 0.408-r0 | GPL-2.0-or-later OR XFree86-1.1 | hwdata | 6f27b0b36ae7a3874f59cedf8c361b4016ee30ac |
| hwdata-usb | 0.408-r0 | GPL-2.0-or-later OR XFree86-1.1 | hwdata | 6f27b0b36ae7a3874f59cedf8c361b4016ee30ac |
| icu-data-full | 78.1-r0 | ICU | icu | 6755fdb21483ba250d374c3244f0f48bc63447e2 |
| iftop | 1.0_pre4-r0 | GPL-2.0-or-later | iftop | 69e1af3009a4e177284b9a59223be9cfd7aa5657 |
| imath | 3.2.2-r1 | BSD-3-Clause | imath | ba80e98e4c18b25ca0d02269b2248abc4f039a10 |
| inih | 62-r0 | BSD-3-Clause | inih | f62350e037a6e8cc2e4f21bd918862859b6169fd |
| iperf3 | 3.20-r0 | BSD-3-Clause-LBNL | iperf3 | 957759dac8b33411806c4536b8a4cd1be25543fd |
| iproute2 | 7.0.0-r0 | GPL-2.0-or-later | iproute2 | 3ee752ad0c8445c8105177cd5cebdd730789bcd8 |
| iproute2-minimal | 7.0.0-r0 | GPL-2.0-or-later | iproute2 | 3ee752ad0c8445c8105177cd5cebdd730789bcd8 |
| iproute2-ss | 7.0.0-r0 | GPL-2.0-or-later | iproute2 | 3ee752ad0c8445c8105177cd5cebdd730789bcd8 |
| iproute2-tc | 7.0.0-r0 | GPL-2.0-or-later | iproute2 | 3ee752ad0c8445c8105177cd5cebdd730789bcd8 |
| iptables | 1.8.13-r0 | GPL-2.0-or-later | iptables | 8848fb97f5ec1aa887b836cf412d88eaabe312b6 |
| iputils | 20250605-r2 | BSD-3-Clause AND GPL-2.0-or-later | iputils | 87ff26c3b00a19d99ccd7b14cff0844dcaba41ed |
| iputils-arping | 20250605-r2 | BSD-3-Clause AND GPL-2.0-or-later | iputils | 87ff26c3b00a19d99ccd7b14cff0844dcaba41ed |
| iputils-clockdiff | 20250605-r2 | BSD-3-Clause AND GPL-2.0-or-later | iputils | 87ff26c3b00a19d99ccd7b14cff0844dcaba41ed |
| iputils-ping | 20250605-r2 | BSD-3-Clause AND GPL-2.0-or-later | iputils | 87ff26c3b00a19d99ccd7b14cff0844dcaba41ed |
| iputils-tracepath | 20250605-r2 | BSD-3-Clause AND GPL-2.0-or-later | iputils | 87ff26c3b00a19d99ccd7b14cff0844dcaba41ed |
| iso-codes | 4.20.1-r0 | LGPL-2.1-or-later | iso-codes | 3a49dfeacdd77c88349f55632e5f14195bd16cd5 |
| iw | 6.17-r0 | ISC | iw | a035abb86237303106f41c29c843288e1a2466d4 |
| jansson | 2.15.0-r0 | MIT | jansson | 88919740865a31680e7f1c4cb568dfd7a87e9f08 |
| jq | 1.8.2-r0 | MIT | jq | 2437351bfa2aecb328f0b859f4a4987476ae31c9 |
| json-c | 0.18-r1 | MIT | json-c | 8e0faa63c91abd41feb359ce5fe4299a88a57ef1 |
| json-glib | 1.10.8-r0 | LGPL-2.1-or-later | json-glib | 2941f70a86453446dd4b7c66c09f9aea5aa7c402 |
| jsoncpp | 1.9.6-r1 | Public-Domain | jsoncpp | 6bd45b53fb316dc01bda59f5feaf1e127eb64f22 |
| keyutils-libs | 1.6.3-r4 | GPL-2.0-or-later AND LGPL-2.0-or-later | keyutils | 8bac74716d06c84627ab02d101fd9d2bafd0a34c |
| kmod-libs | 34.2-r1 | LGPL-2.1-or-later | kmod | 206e7b39f7884d62a174aba4d33a42454518c1c2 |
| krb5-conf | 1.0-r2 | MIT | krb5-conf | 4a46b2cb955e25fd6d6f913794d35bc6d876aea9 |
| krb5-libs | 1.22.5-r0 | MIT | krb5 | 5802d23950b2684d1cd25f7103c37d7848f5d7a1 |
| lame-libs | 3.100-r5 | LGPL-2.0-or-later | lame | ffd76e0bae9921b604c4d3fab6e236e6c7b4039a |
| lcms2 | 2.19-r0 | MIT | lcms2 | b103184b887bd33a5672484a96704363084b2901 |
| less | 702-r0 | GPL-3.0-or-later OR BSD-2-Clause | less | 58c8a1ed3dcfa0680c6ad25e2edd6512bcb0ff93 |
| libSvtAv1Enc | 4.1.0-r0 | BSD-3-Clause-Clear | svt-av1 | a75bcf7a688f62f2576d62a1ecfa3a1a67df6e3b |
| libaio | 0.3.113-r2 | LGPL-2.1-or-later | libaio | 4efcc59469af67dcd537e43b9a410a019803d643 |
| libapk | 3.0.15-r0 | GPL-2.0-only | apk-tools | 5c47f49251ba1169ace7b87cb772edd667668e90 |
| libass | 0.17.4-r1 | ISC | libass | 18b069a4afa2e455d2e4fe5e5bc7565855c09f96 |
| libasyncns | 0.8-r5 | LGPL-2.0-or-later | libasyncns | a9e2a2dc46f377eb25884f7fea9834492de7f518 |
| libatk-1.0 | 2.60.5-r0 | LGPL-2.1-or-later | at-spi2-core | 127aabdda292243f9eddbf9d4690d52a167de5c3 |
| libatk-bridge-2.0 | 2.60.5-r0 | LGPL-2.1-or-later | at-spi2-core | 127aabdda292243f9eddbf9d4690d52a167de5c3 |
| libattr | 2.5.2-r2 | LGPL-2.1-or-later | attr | 40760f1909b662e8b9065217452a1782bad3dab1 |
| libblkid | 2.42.3-r1 | LGPL-2.1-or-later | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| libbluray | 1.4.0-r0 | LGPL-2.1-or-later | libbluray | 7d7242f055a0d08650c36930a6a361366426c3b0 |
| libbsd | 0.12.2-r0 | BSD-3-Clause | libbsd | 02365e78d654a7beb23fd35d7d69f4a649009ede |
| libbz2 | 1.0.8-r6 | bzip2-1.0.6 | bzip2 | 33283848034c9885d984c8e8697c645c57324938 |
| libcamera | 0.7.1-r1 | LGPL-2.1-or-later AND GPL-2.0-or-later | libcamera | c47555ebb1c7a0c29fbef5ebaf537177bfb00145 |
| libcamera-ipa | 0.7.1-r1 | LGPL-2.1-or-later AND GPL-2.0-or-later | libcamera | c47555ebb1c7a0c29fbef5ebaf537177bfb00145 |
| libcap2 | 2.78-r0 | BSD-3-Clause OR GPL-2.0-only | libcap | 0c35848136c4c16a1b1672cb812efa88fffef1c2 |
| libcom_err | 1.47.4-r0 | GPL-2.0-or-later AND LGPL-2.0-or-later AND BSD-3-Clause AND MIT | e2fsprogs | 8683a6972cb245fbbdb535dad6435a9930bb9374 |
| libcrypto3 | 3.5.10-r0 | Apache-2.0 | openssl | cfb6d6707229d0229667025f983ba271d3c02bec |
| libcurl | 8.23.0-r0 | curl | curl | c65a7b3f6d6bc4b3c0a8a6fff759d8fd05a167ce |
| libdav1d | 1.5.3-r0 | BSD-2-Clause | dav1d | 6a13170ddff8fdf27712aa7d0e5437aa2407ff56 |
| libdbusmenu-glib | 16.04.0-r6 | GPL-3.0-or-later AND LGPL-2.1-or-later AND LGPL-3.0-or-later | libdbusmenu-glib | 80739e9ec0682399ed55876d26966ea77d6242fb |
| libdbusmenu-gtk3 | 16.04.0-r6 | GPL-3.0-or-later AND LGPL-2.1-or-later AND LGPL-3.0-or-later | libdbusmenu-glib | 80739e9ec0682399ed55876d26966ea77d6242fb |
| libdc1394 | 2.2.7-r0 | LGPL-2.1-or-later | libdc1394 | 6867e384dbfbd0b8efadbca989e9778190e89496 |
| libde265 | 1.1.3-r0 | LGPL-3.0-or-later | libde265 | c91a404808a54ac43837f3e459595fb868d5d6e1 |
| libdebuginfod | 0.195-r0 | GPL-3.0-or-later AND ( GPL-2.0-or-later OR LGPL-3.0-or-later ) | elfutils | 8f13294206888f3dd44ed74a8eb3dd9934499e81 |
| libdeflate | 1.25-r0 | MIT | libdeflate | 8bb1666230b293a8b2e27408be4731194b57a4ee |
| libdisplay-info | 0.3.0-r0 | MIT | libdisplay-info | 5c472425b8443bb2d7ee40589f4b3365496eb747 |
| libdrm | 2.4.134-r0 | MIT | libdrm | 2015800769b781bef45917b668d10bffe2ac538f |
| libdvdcss | 1.4.3-r0 | GPL-2.0-or-later | libdvdcss | 3add37f3a9a86b35717f2cf7187158d28b328c2b |
| libdvdnav | 6.1.1-r1 | GPL-2.0-or-later | libdvdnav | be0f852b928313f12250ef38f4f68e62f73308cc |
| libdvdread | 6.1.3-r2 | GPL-2.0-or-later | libdvdread | 4f8157b2e125ac222cade929bb25bda16305fefc |
| libdw | 0.195-r0 | GPL-3.0-or-later AND ( GPL-2.0-or-later OR LGPL-3.0-or-later ) | elfutils | 8f13294206888f3dd44ed74a8eb3dd9934499e81 |
| libeconf | 0.8.3-r0 | MIT | libeconf | 62db33049768522f381410614d59c7d732f72c3a |
| libedit | 20260508.3.1-r1 | BSD-3-Clause | libedit | 7c805161e588c028cdee3f19f500849fb2c75d42 |
| libelf | 0.195-r0 | GPL-3.0-or-later AND ( GPL-2.0-or-later OR LGPL-3.0-or-later ) | elfutils | 8f13294206888f3dd44ed74a8eb3dd9934499e81 |
| libelogind | 255.24-r0 | GPL-2.0-or-later LGPL-2.1-or-later | elogind | f7e4c2c1ed47d57461b9cb50cd11cc2bc8168ad3 |
| libepoxy | 1.5.10-r1 | MIT | libepoxy | 6bd45b53fb316dc01bda59f5feaf1e127eb64f22 |
| libevdev | 1.13.6-r0 | MIT | libevdev | 2af4dd0082956420a61fe680bb3da04034e67e34 |
| libevent | 2.1.13-r0 | BSD-3-Clause | libevent | 7c5a7049c5779d87b9b4fa1c7d416056f7e30298 |
| libexpat | 2.11.0-r0 | MIT | expat | e3335f476c69ffe92817447e265ce2f18323e4ae |
| libfdisk | 2.42.3-r1 | LGPL-2.1-or-later | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| libffi | 3.8.3-r0 | MIT | libffi | 45a0d26f95d0df04a333893536665219275ad52f |
| libflac | 1.4.3-r2 | BSD-3-Clause AND GPL-2.0-or-later | flac | 253ee9b07f7696cc02f7dda9df81793e506a6c2d |
| libfontenc | 1.1.10-r0 | MIT | libfontenc | 3e53bd76bd7f05f1bc160f31a3055253e2572660 |
| libformw | 6.6_p20260516-r0 | X11 | ncurses | 2cee8a7328d061418336ad327b512d96bcd7bc5e |
| libfreeaptx | 0.2.2-r0 | LGPL-2.1-or-later | libfreeaptx | dda0b5a100ff8cb4bd50d64de0fc75157b33ca48 |
| libgcc | 15.2.0-r5 | GPL-2.0-or-later AND LGPL-2.1-or-later | gcc | 423a8ad043d07f2c7546c8ec3e2b0384cda360ae |
| libglycin | 2.1.5-r0 | MPL-2.0 OR LGPL-2.0-or-later | libglycin | ce376ccfea45bbc2bede2c6646f170c477c383c1 |
| libgomp | 15.2.0-r5 | GPL-2.0-or-later AND LGPL-2.1-or-later | gcc | 423a8ad043d07f2c7546c8ec3e2b0384cda360ae |
| libgudev | 238-r1 | LGPL-2.1-or-later | libgudev | c97799aa548f601eb43cfd276ba52f1a9da85d48 |
| libheif | 1.23.7-r0 | LGPL-3.0-or-later | libheif | 1e0f09ea95199c8eee2d2965cd900c7caf0ce831 |
| libheif-dav1d | 1.23.7-r0 | LGPL-3.0-or-later | libheif | 1e0f09ea95199c8eee2d2965cd900c7caf0ce831 |
| libheif-libde265 | 1.23.7-r0 | LGPL-3.0-or-later | libheif | 1e0f09ea95199c8eee2d2965cd900c7caf0ce831 |
| libhwy | 1.3.0-r0 | Apache-2.0 | highway | 880de784cce25ae5d10a1b63b05e8c30f6d1b61a |
| libice | 1.1.2-r0 | X11 | libice | d4941e833167c30aa1172e6d8420d084698254ab |
| libidn2 | 2.3.8-r0 | GPL-2.0-or-later OR LGPL-3.0-or-later | libidn2 | 8240e09aa2fdd8f9979b2016be082273965aff0c |
| libinput | 1.31.3-r0 | MIT | libinput | 3241f28bdb5504c76850ce79362f9f38d44d4fa6 |
| libinput-libs | 1.31.3-r0 | MIT | libinput | 3241f28bdb5504c76850ce79362f9f38d44d4fa6 |
| libintl | 1.0-r0 | LGPL-2.1-or-later | gettext | a0b12dbf67fb047e79a1b76c6dfe6f2904d0d391 |
| libjpeg-turbo | 3.1.3-r0 | BSD-3-Clause AND IJG AND Zlib | libjpeg-turbo | 5fe6bebf850fc964a8525c81548397c39cb6f7cd |
| libjxl | 0.11.2-r1 | Apache-2.0 | libjxl | 9ec8d4495d91ae682e932d82d9b1218aaff453e0 |
| liblastlog2 | 2.42.3-r1 | BSD-2-Clause | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| libldac | 2.0.2.3-r1 | Apache-2.0 | libldac | a7ec97e438d943083c5e7ffb0c7a20b546c60d31 |
| libliftoff | 0.5.0-r0 | MIT | libliftoff | 6bd45b53fb316dc01bda59f5feaf1e127eb64f22 |
| libltdl | 2.6.0-r1 | LGPL-2.0-or-later AND GPL-2.0-or-later | libtool | 21b05914806e37e3e9de9d1e5a037fc688cbebd6 |
| libmagic | 5.47-r2 | BSD-2-Clause | file | a05d36fa86411cd0ce86d756f818e525d0eee1c3 |
| libmd | 1.2.0-r0 | BSD-3-Clause AND BSD-2-Clause AND ISC AND Beerware AND Public Domain | libmd | 87b78bc6890645c317d3167bdbb0187502d0cda9 |
| libmenuw | 6.6_p20260516-r0 | X11 | ncurses | 2cee8a7328d061418336ad327b512d96bcd7bc5e |
| libmnl | 1.0.5-r2 | LGPL-2.1-or-later | libmnl | fc95c59998285564fbcb0bfb2443898c62e10171 |
| libmodplug | 0.8.9.0-r3 | custom | libmodplug | 33283848034c9885d984c8e8697c645c57324938 |
| libmount | 2.42.3-r1 | LGPL-2.1-or-later | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| libmpdclient | 2.23-r0 | BSD-3-Clause | libmpdclient | 11635db202345e37694c2452d657d91fb14e5d0f |
| libncursesw | 6.6_p20260516-r0 | X11 | ncurses | 2cee8a7328d061418336ad327b512d96bcd7bc5e |
| libndp | 1.9-r1 | LGPL-2.1-or-later | libndp | 00406a9c697d88f531962cb63e5343488a959b93 |
| libnftnl | 1.3.1-r0 | GPL-2.0-or-later | libnftnl | 80fae26950fd406b1645cfa15aa6eba0b850ecef |
| libnl3 | 3.11.0-r0 | LGPL-2.1-or-later | libnl3 | 4084996615c2a6601e26eedde99e3ae66e7d6ab7 |
| libnm | 1.52.2-r0 | GPL-2.0-or-later | networkmanager | 2c1b69b2787eaa36668fad293f3e21d75829f14e |
| libnotify | 0.8.8-r0 | LGPL-2.1-or-later | libnotify | 25517fad2ccae8578a3adceddc305d9718913ab9 |
| libogg | 1.3.6-r0 | BSD-3-Clause | libogg | c17e8cd839de47006a648ae64294616569946b3f |
| libopenmpt | 0.8.10-r0 | BSD-3-Clause | libopenmpt | 58a88f3b7c7e5c38176ddb290e34b33a01fff748 |
| libpanelw | 6.6_p20260516-r0 | X11 | ncurses | 2cee8a7328d061418336ad327b512d96bcd7bc5e |
| libpcap | 1.10.7-r0 | BSD-3-Clause | libpcap | b58486db94a96a4f4eec23d28d4c1fbff9133b92 |
| libpciaccess | 0.19-r0 | X11 | libpciaccess | d5de88aad8098d25c1b9e53d4ca5e6ff6c90e234 |
| libpng | 1.6.59-r0 | Libpng | libpng | 8f222b50cd6e31c83f7dd69ab7c00e7471e11d4b |
| libproc2 | 4.0.6-r0 | GPL-2.0-or-later AND LGPL-2.1-or-later | procps-ng | 99d7511b57e55bc8c6def72765dc59cedbe7e9e5 |
| libpsl | 0.21.5-r3 | MIT | libpsl | 6bd45b53fb316dc01bda59f5feaf1e127eb64f22 |
| libpulse | 17.0-r7 | LGPL-2.1-or-later | pulseaudio | e4821ce2dcff6f6918f0c32b3f5d9573887c4c6b |
| libraw1394 | 2.1.2-r5 | LGPL-2.1-or-later | libraw1394 | 4f8157b2e125ac222cade929bb25bda16305fefc |
| librist | 0.2.15-r0 | BSD-2-Clause | librist | d9adfca901be95a0c4203f2770ee9730b47db3a6 |
| librsvg | 2.62.3-r0 | LGPL-2.1-or-later | librsvg | c760246e855451fa4c2a2d77c1938ce51d9d1c77 |
| librtmp | 2.4_git20190330-r5 | GPL-2.0-or-later | rtmpdump | a96a8227c86de32ad8f0c600abcf7d3469a8ff88 |
| libseat | 0.9.3-r0 | MIT | seatd | 493aed10300970781e9df821a418b91cf3aa6af2 |
| libseccomp | 2.6.2-r0 | LGPL-2.1-or-later | libseccomp | a5e691a7a99db6e621b1e45e37021167eca028ed |
| libsharpyuv | 1.6.0-r0 | BSD-3-Clause | libwebp | af8b48fabd19b69b00f5efe192f461896a38cf74 |
| libsigc++ | 2.12.1-r0 | LGPL-3.0-or-later | libsigc++ | 6bd45b53fb316dc01bda59f5feaf1e127eb64f22 |
| libsm | 1.2.6-r0 | MIT | libsm | 4eaa957537767ad0344894ad0e609068b26bf85d |
| libsmartcols | 2.42.3-r1 | LGPL-2.1-or-later | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| libsndfile | 1.2.2-r2 | LGPL-2.1-or-later | libsndfile | 3acdcc403bf369664fa1f448972400bc9e79cb98 |
| libsodium | 1.0.22-r0 | ISC | libsodium | 43738991b7e88248fb76a2009103a27e0b52b2ee |
| libsrt | 1.5.3-r1 | MPL-2.0 | libsrt | 2d9f0a6490c47e67a952cab2584fb5ae0531094f |
| libsrtp | 2.7.0-r0 | BSD-3-Clause | libsrtp | 49d5e530d0a021d96900b50de673d87b748a0dfd |
| libssh | 0.12.2-r0 | LGPL-2.1-or-later BSD-2-Clause | libssh | 16037a8794a4aab8a46dbf64ef11a9c5f6ce4d4a |
| libssh2 | 1.11.1-r4 | BSD-3-Clause | libssh2 | 5b3f244265eaf572693cbba1ac4b2548287980ff |
| libssl3 | 3.5.10-r0 | Apache-2.0 | openssl | cfb6d6707229d0229667025f983ba271d3c02bec |
| libstdc++ | 15.2.0-r5 | GPL-2.0-or-later AND LGPL-2.1-or-later | gcc | 423a8ad043d07f2c7546c8ec3e2b0384cda360ae |
| libtasn1 | 4.21.0-r0 | LGPL-2.1-or-later | libtasn1 | 771f180774aa0d9d3783d7f4eb9e3788c615658b |
| libtheora | 1.2.0-r1 | BSD-3-Clause | libtheora | 5e1b822309fb17cc2ebd46d6fbacb1763acbcdd1 |
| libudfread | 1.2.0-r1 | LGPL-2.1-or-later | libudfread | 5c9b8291bfb31116907f54dad1c7e03fec51eddb |
| libunibreak | 6.1-r0 | Zlib | libunibreak | 80739e9ec0682399ed55876d26966ea77d6242fb |
| libunistring | 1.4.2-r0 | GPL-2.0-or-later OR LGPL-3.0-or-later | libunistring | 30d9f19340385b2cd16eaf1cc6a9a8b30c4afe1c |
| libunwind | 1.8.3-r0 | MIT | libunwind | 1789f1e1e73cb18ef6050b7cbb544fc5cfcd65be |
| libusb | 1.0.30-r0 | LGPL-2.1-or-later | libusb | 01432283613d87d80efdd9f78362a4c58c895439 |
| libuuid | 2.42.3-r1 | BSD-3-Clause | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| libuv | 1.52.1-r0 | MIT | libuv | 8d19451845edceeab46dad1dbb903e55f5b918d5 |
| libva | 2.23.0-r0 | MIT | libva | 217e378f7609433dab89ca791cf5dd01f59a5667 |
| libvdpau | 1.5-r4 | MIT | libvdpau | 6bd45b53fb316dc01bda59f5feaf1e127eb64f22 |
| libverto | 0.3.2-r2 | MIT | libverto | 84a227baf001b6e0208e3352b294e4d7a40e93de |
| libvorbis | 1.3.7-r2 | BSD-3-Clause | libvorbis | fc95c59998285564fbcb0bfb2443898c62e10171 |
| libvpl | 2.15.0-r1 | MIT | libvpl | 2e2021aad988dd19d406417769222a8ed9171522 |
| libvpx | 1.15.2-r1 | BSD-3-Clause | libvpx | c4a9322622d7178e31e297af8edd72c1410ad044 |
| libwebp | 1.6.0-r0 | BSD-3-Clause | libwebp | af8b48fabd19b69b00f5efe192f461896a38cf74 |
| libwebpdemux | 1.6.0-r0 | BSD-3-Clause | libwebp | af8b48fabd19b69b00f5efe192f461896a38cf74 |
| libwebpmux | 1.6.0-r0 | BSD-3-Clause | libwebp | af8b48fabd19b69b00f5efe192f461896a38cf74 |
| libx11 | 1.8.14-r0 | X11 | libx11 | e129d974905f6cf078e41390b58241a73519f572 |
| libxau | 1.0.12-r0 | MIT | libxau | 6bd45b53fb316dc01bda59f5feaf1e127eb64f22 |
| libxcb | 1.17.0-r2 | MIT | libxcb | 5e1b822309fb17cc2ebd46d6fbacb1763acbcdd1 |
| libxcomposite | 0.4.7-r0 | MIT | libxcomposite | c0827d5370257f42994fa6711c985015efdf9037 |
| libxcursor | 1.2.3-r0 | MIT | libxcursor | 1d6d12ed6f5cc1fc2e382d0bdc6fc90712745e8a |
| libxdamage | 1.1.7-r0 | MIT | libxdamage | 5ef54777a8564f6c7515d1e0b04883cbd11ffa32 |
| libxdmcp | 1.1.5-r1 | MIT | libxdmcp | 614e9166706cec427fc3d907b8d981390a42e088 |
| libxext | 1.3.7-r0 | MIT | libxext | 4ec252fa3e6e8edf16d0d6da3fe6dd39e2263942 |
| libxfixes | 6.0.2-r0 | MIT | libxfixes | 9d33b3af389f39ad78c80e3274aaf5adbbdb8150 |
| libxft | 2.3.9-r0 | MIT | libxft | 9a4062b0f278b43370faa58195206c5ef94e7899 |
| libxi | 1.8.4-r0 | MIT AND X11 | libxi | d7f98a7160b7857b74d67d052ae0cc56c833a90c |
| libxinerama | 1.1.6-r0 | MIT | libxinerama | 4b83e9a57e623461c4173c3cf261045b7f225b44 |
| libxkbcommon | 1.13.1-r0 | MIT AND MIT-open-group AND HPND AND HPND-sell-variant AND LicenseRef-digital-equipment-corporation | libxkbcommon | 76aa0b70442b4172a6770da5875b1bcbe38f3965 |
| libxkbcommon-x11 | 1.13.1-r0 | MIT AND MIT-open-group AND HPND AND HPND-sell-variant AND LicenseRef-digital-equipment-corporation | libxkbcommon | 76aa0b70442b4172a6770da5875b1bcbe38f3965 |
| libxml2 | 2.13.9-r5 | MIT | libxml2 | ec25eb188b4f924b346a39bbb40c15c5d384459f |
| libxmu | 1.3.1-r0 | MIT | libxmu | 6975763371783f76ea45b6a55d224ca72b73d090 |
| libxrandr | 1.5.5-r0 | MIT | libxrandr | 4a608248a9e09710a60f3d9027f19a14a5971dac |
| libxrender | 0.9.13-r0 | MIT | libxrender | 5ccdccc7a1dbc47bea804a77db56dfecf31b10ad |
| libxshmfence | 1.3.3-r0 | MIT | libxshmfence | 8bac74716d06c84627ab02d101fd9d2bafd0a34c |
| libxslt | 1.1.43-r4 | X11 | libxslt | e85ecba78539486bd0a685963ca5da3e1652fbd0 |
| libxt | 1.3.1-r0 | MIT | libxt | 60222ebeadec75e483e49194130c6963d0fcbf75 |
| libxtables | 1.8.13-r0 | GPL-2.0-or-later | iptables | 8848fb97f5ec1aa887b836cf412d88eaabe312b6 |
| libxtst | 1.2.6-r0 | MIT | libxtst | 9b53c2882fa653cbe6c1df82ac18a7b7f511aa06 |
| libxv | 1.0.13-r0 | MIT | libxv | 9ce32dfd15fa7aa84849ad3f5ec8e8044ac93b07 |
| libxxf86vm | 1.1.7-r0 | MIT | libxxf86vm | ac89fbb35d37756385378e461847c2b0a61613dd |
| libxxhash | 0.8.3-r1 | BSD-2-Clause | xxhash | 3b2e469e223a5cb31932b1eae30c266e26b30148 |
| libyuv | 0.0.1928-r0 | BSD-3-Clause | libyuv | 6d055fa770a2fbbd807ee496c4dc8c69d00fbee4 |
| libzbar | 0.23.93-r2 | LGPL-2.0-or-later | zbar | f3b3b20c95cbbcaf4f81fd1d083352a541c597fa |
| libzmq | 4.3.5-r2 | MPL-2.0 | zeromq | 03fe9a0a61940d07592e897e7a5983e2c7d91fff |
| linux-firmware-ath10k | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-ath11k | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-ath12k | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-brcm | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-cypress | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-dell | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-hp | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-intel | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-lenovo | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-libertas | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-mediatek | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-mwlwifi | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-rtl_nic | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-rtlwifi | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-rtw88 | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-rtw89 | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-firmware-synaptics | 20260519-r0 | custom | linux-firmware | 0d703a66341886130fe4e46c51cd4f161d8b96b8 |
| linux-pam | 1.7.1-r2 | BSD-3-Clause | linux-pam | b30bac94ff81d73cc5038f795cf60d82c2497a93 |
| linuxconsoletools | 1.8.1-r1 | GPL-2.0-or-later | linuxconsoletools | 5502fb9a4079779377b5c86a996cb0ef774b8d6e |
| llvm22-libs | 22.1.3-r1 | Apache-2.0 | llvm22 | 7d10bc6cb2ec4d1202cc140ecc753d3200d84fc2 |
| losetup | 2.42.3-r1 | GPL-2.0-or-later | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| lsblk | 2.42.3-r1 | GPL-2.0-or-later | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| lsof | 4.99.6-r0 | custom | lsof | 0910b6707b360b13ab9b85db027c885d014973bc |
| ltrace | 0.7.3-r6 | GPL-2.0-or-later | ltrace | 2cfb35ff9431b7429f1097f977df8ba488f650ec |
| lua5.4-libs | 5.4.8-r0 | MIT | lua5.4 | 51396ae87f96ef4c5ca1f85a058eca0ebebb48be |
| lvm2 | 2.03.35-r2 | GPL-2.0-or-later AND LGPL-2.1-or-later AND BSD-2-Clause | lvm2 | c7d0382051652f7d6d8c3f4a3a0a2fb93e1317fd |
| lvm2-libs | 2.03.35-r2 | GPL-2.0-or-later AND LGPL-2.1-or-later AND BSD-2-Clause | lvm2 | c7d0382051652f7d6d8c3f4a3a0a2fb93e1317fd |
| lz4-libs | 1.10.0-r1 | BSD-2-Clause AND GPL-2.0-or-later | lz4 | 1f16962f34234a77fab0f4651459c4381b4a0cd6 |
| lzo | 2.10-r5 | GPL-2.0-or-later | lzo | 03fe9a0a61940d07592e897e7a5983e2c7d91fff |
| mako | 1.11.0-r0 | MIT | mako | 9d68c0febb5d18da06eef19374b4b2a13836dde8 |
| masscan | 1.3.2-r2 | AGPL-3.0-only | masscan | 47382605abb5e9d966ce401ca47fde2eaea8629c |
| mbedtls3 | 3.6.8-r0 | Apache-2.0 OR GPL-2.0-or-later | mbedtls3 | 6080c9a477494fecff4193db24e78d13c7a0d135 |
| mc | 4.8.33-r3 | GPL-3.0-or-later | mc | c5fd10d5b488f39fe1bea67e083e5303c237d7d5 |
| mdadm | 4.3-r3 | GPL-2.0-only | mdadm | d9e76d56b8efdb3c879c678cefc18616b04b82a4 |
| mesa | 26.1.6-r0 | MIT AND SGI-B-2.0 AND BSL-1.0 | mesa | b94e73658216f4e91c701bfdeb420e6874910a74 |
| mesa-dri-gallium | 26.1.6-r0 | MIT AND SGI-B-2.0 AND BSL-1.0 | mesa | b94e73658216f4e91c701bfdeb420e6874910a74 |
| mesa-egl | 26.1.6-r0 | MIT AND SGI-B-2.0 AND BSL-1.0 | mesa | b94e73658216f4e91c701bfdeb420e6874910a74 |
| mesa-gbm | 26.1.6-r0 | MIT AND SGI-B-2.0 AND BSL-1.0 | mesa | b94e73658216f4e91c701bfdeb420e6874910a74 |
| mesa-gl | 26.1.6-r0 | MIT AND SGI-B-2.0 AND BSL-1.0 | mesa | b94e73658216f4e91c701bfdeb420e6874910a74 |
| mesa-gles | 26.1.6-r0 | MIT AND SGI-B-2.0 AND BSL-1.0 | mesa | b94e73658216f4e91c701bfdeb420e6874910a74 |
| mesa-vulkan-intel | 26.1.6-r0 | MIT AND SGI-B-2.0 AND BSL-1.0 | mesa | b94e73658216f4e91c701bfdeb420e6874910a74 |
| mesa-vulkan-swrast | 26.1.6-r0 | MIT AND SGI-B-2.0 AND BSL-1.0 | mesa | b94e73658216f4e91c701bfdeb420e6874910a74 |
| mesa-vulkan-virtio | 26.1.6-r0 | MIT AND SGI-B-2.0 AND BSL-1.0 | mesa | b94e73658216f4e91c701bfdeb420e6874910a74 |
| mii-tool | 2.10-r3 | GPL-2.0-or-later | net-tools | c1a31f720869cac0ede5ac8329abe8ffc6b2b1ca |
| minizip | 1.3.2-r1 | Zlib | minizip | e22dc13fc625c668a8587f17f25bf912aca1d636 |
| mkfontscale | 1.2.4-r0 | MIT | mkfontscale | e4301c788920ece9e1cd96dfa9d0ea6e7875e755 |
| mount | 2.42.3-r1 | GPL-3.0-or-later AND GPL-2.0-or-later AND GPL-2.0-only AND GPL-1.0-only AND LGPL-2.1-or-later AND BSD-1-Clause AND BSD-3-Clause AND BSD-4-Clause-UC AND MIT AND Public-Domain | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| mpdecimal | 4.0.1-r0 | BSD-2-Clause | mpdecimal | c0519b85456e9b838e3142e1d233aab0b433b476 |
| mpfr4 | 4.2.2-r0 | LGPL-3.0-or-later | mpfr4 | 011955c827a3e7545ea82225e1f20c6a06617c7a |
| mpg123-libs | 1.33.5-r0 | LGPL-2.1-only | mpg123 | 017919108b432743fd6862fb290980809c9cf60f |
| mtdev | 1.1.7-r0 | MIT | mtdev | 6867e384dbfbd0b8efadbca989e9778190e89496 |
| mtools | 4.0.49-r0 | GPL-3.0-or-later | mtools | efa1c7cac97401469414a36748f0f3f46d98b976 |
| mtr | 0.96-r2 | GPL-2.0-only | mtr | 9f85a8c76e5523fa98482c6d78552aac08a6eb51 |
| musl | 1.2.6-r3 | MIT | musl | 8f79d39391b46d6dbf1800fb68b8212a21d5ee2e |
| musl-dbg | 1.2.6-r3 | MIT | musl | 8f79d39391b46d6dbf1800fb68b8212a21d5ee2e |
| musl-fts | 1.2.7-r7 | BSD-3-Clause | musl-fts | 4e8cdf57b4b8e4d2ce691447ea0dc2fcf7c4e281 |
| nano | 9.4-r0 | GPL-3.0-or-later | nano | 9298583f446ee710d523c24b0092d23e19dc39d2 |
| nbtscan | 1.7.2-r0 | GPL-2.0-or-later | nbtscan | d865781209912eadeb5d000d742fee8b8e97aab0 |
| ncurses | 6.6_p20260516-r0 | X11 | ncurses | 2cee8a7328d061418336ad327b512d96bcd7bc5e |
| ncurses-terminfo | 6.6_p20260516-r0 | X11 | ncurses | 2cee8a7328d061418336ad327b512d96bcd7bc5e |
| ncurses-terminfo-base | 6.6_p20260516-r0 | X11 | ncurses | 2cee8a7328d061418336ad327b512d96bcd7bc5e |
| neon | 0.36.0-r0 | LGPL-2.0-or-later | neon | 932473be5945fbbc94d2932d0d9408a142e6aaf7 |
| net-snmp-agent-libs | 5.9.5.2-r0 | Net-SNMP | net-snmp | c02358ce6602d64a41ad29406f719939cbd23207 |
| net-snmp-libs | 5.9.5.2-r0 | Net-SNMP | net-snmp | c02358ce6602d64a41ad29406f719939cbd23207 |
| net-snmp-tools | 5.9.5.2-r0 | Net-SNMP | net-snmp | c02358ce6602d64a41ad29406f719939cbd23207 |
| net-tools | 2.10-r3 | GPL-2.0-or-later | net-tools | c1a31f720869cac0ede5ac8329abe8ffc6b2b1ca |
| netcat-openbsd | 1.234.1-r0 | BSD-3-Clause | netcat-openbsd | 8351754aab5744e775900b2a313cd5bcaebc91a3 |
| nethack | 3.6.7-r2 | NGPL | nethack | 5e1469c77068daf65215a598d00fc6dbdbd9d8ed |
| nethogs | 0.8.8-r0 | GPL-2.0-or-later | nethogs | dd0ccda359664a4571f8c9740d431ce140d729f5 |
| nettle | 3.10.2-r0 | GPL-2.0-or-later OR LGPL-3.0-or-later | nettle | bf898e6d067c1c0ecc0f5ff39c79fc893399acd8 |
| networkmanager | 1.52.2-r0 | GPL-2.0-or-later | networkmanager | 2c1b69b2787eaa36668fad293f3e21d75829f14e |
| networkmanager-cli | 1.52.2-r0 | GPL-2.0-or-later | networkmanager | 2c1b69b2787eaa36668fad293f3e21d75829f14e |
| networkmanager-initrd-generator | 1.52.2-r0 | GPL-2.0-or-later | networkmanager | 2c1b69b2787eaa36668fad293f3e21d75829f14e |
| networkmanager-wifi | 1.52.2-r0 | GPL-2.0-or-later | networkmanager | 2c1b69b2787eaa36668fad293f3e21d75829f14e |
| nftables | 1.1.6-r1 | GPL-2.0-or-later | nftables | e0326a8ae770e02742daadffe8a8e64d8290ce06 |
| nghttp2-libs | 1.70.0-r0 | MIT | nghttp2 | d5a34efc88bbe8d18737fda28125071c4aef8517 |
| ngrep | 1.49.0-r0 | custom | ngrep | cce65e25827f8a51a4e20c020e54069687fd2d2c |
| nmap | 7.99-r0 | custom | nmap | a3cac2791b70e9dff6712cf3aafae50a6378517b |
| nmap-ncat | 7.99-r0 | custom | nmap | a3cac2791b70e9dff6712cf3aafae50a6378517b |
| nmap-nping | 7.99-r0 | custom | nmap | a3cac2791b70e9dff6712cf3aafae50a6378517b |
| nmap-nselibs | 7.99-r0 | custom | nmap | a3cac2791b70e9dff6712cf3aafae50a6378517b |
| nmap-scripts | 7.99-r0 | custom | nmap | a3cac2791b70e9dff6712cf3aafae50a6378517b |
| nspr | 4.38.2-r0 | MPL-2.0 | nspr | 4e10628e0ece580cd8f88bec18b55ddbd0be249a |
| nss | 3.133-r0 | MPL-2.0 | nss | 44c2406adf5fc57ec177dadd295b897743b7a8eb |
| numactl | 2.0.19-r0 | LGPL-2.1-only | numactl | ac972e48bfad3673dd72e92890f04ffd879215be |
| oniguruma | 6.9.10-r0 | BSD-2-Clause | oniguruma | 31082e89063dfb6b02af0b38c46af803a118137a |
| openal-soft-libs | 1.25.2-r0 | LGPL-2.0-or-later | openal-soft | 095a01c525c5b68543ae82ffa1a4ec4c94d987d2 |
| openexr-libiex | 3.4.15-r0 | BSD-3-Clause | openexr | 75e07796e3e41455a6ec7575766d5f03fb38df53 |
| openexr-libilmthread | 3.4.15-r0 | BSD-3-Clause | openexr | 75e07796e3e41455a6ec7575766d5f03fb38df53 |
| openexr-libopenexr | 3.4.15-r0 | BSD-3-Clause | openexr | 75e07796e3e41455a6ec7575766d5f03fb38df53 |
| openexr-libopenexrcore | 3.4.15-r0 | BSD-3-Clause | openexr | 75e07796e3e41455a6ec7575766d5f03fb38df53 |
| openh264 | 2.6.0-r0 | BSD-2-Clause | openh264 | 3e3fa0ef3b551ddcd1db850617252696ef8b092a |
| openjpeg | 2.5.4-r2 | BSD-2-Clause | openjpeg | b6d19fe5cb62ff83b899e224cd2408868fc21e5e |
| openssh | 10.3_p1-r2 | SSH-OpenSSH | openssh | 384e25e6bd1f2e7b30095900e48b570d46953510 |
| openssh-client-common | 10.3_p1-r2 | SSH-OpenSSH | openssh | 384e25e6bd1f2e7b30095900e48b570d46953510 |
| openssh-client-default | 10.3_p1-r2 | SSH-OpenSSH | openssh | 384e25e6bd1f2e7b30095900e48b570d46953510 |
| openssh-keygen | 10.3_p1-r2 | SSH-OpenSSH | openssh | 384e25e6bd1f2e7b30095900e48b570d46953510 |
| openssh-server | 10.3_p1-r2 | SSH-OpenSSH | openssh | 384e25e6bd1f2e7b30095900e48b570d46953510 |
| openssh-server-common | 10.3_p1-r2 | SSH-OpenSSH | openssh | 384e25e6bd1f2e7b30095900e48b570d46953510 |
| openssh-sftp-server | 10.3_p1-r2 | SSH-OpenSSH | openssh | 384e25e6bd1f2e7b30095900e48b570d46953510 |
| openssl | 3.5.10-r0 | Apache-2.0 | openssl | cfb6d6707229d0229667025f983ba271d3c02bec |
| opus | 1.6.1-r0 | BSD-3-Clause | opus | 6664b23b1c7a2d0887ff2cb0edc93fccb1474c8b |
| orc | 0.4.41-r0 | BSD-2-Clause | orc | 35fe4add84d7a6b772d1780cc3e3d7b4ab337bd3 |
| p11-kit | 0.26.2-r0 | BSD-3-Clause | p11-kit | 922ca1ffc9cc326f7d95b093b365e31da5cba1a9 |
| pango | 1.57.1-r0 | LGPL-2.1-or-later | pango | 18857621f16b29e66140dace710d0ad4016d9a90 |
| pangomm2.46 | 2.46.4-r1 | LGPL-2.1-or-later AND GPL-2.0-or-later | pangomm2.46 | 6867e384dbfbd0b8efadbca989e9778190e89496 |
| parted | 3.7-r0 | GPL-3.0-or-later | parted | e98b87fc087ad8a95585b3b00045cfc7e0972e92 |
| patch | 2.8.1-r0 | GPL-3.0-or-later | patch | 5120e945a123efcb74ac4f3e9617165ea551c7d2 |
| pciutils | 3.15.0-r0 | GPL-2.0-or-later | pciutils | 6f2cdac966e30da20250e59cb11b899fbc03a957 |
| pciutils-libs | 3.15.0-r0 | GPL-2.0-or-later | pciutils | 6f2cdac966e30da20250e59cb11b899fbc03a957 |
| pcre | 8.45-r4 | BSD-3-Clause | pcre | 58a609a9bf63314b01b3f268774c82d8d3afc73a |
| pcre2 | 10.49-r0 | BSD-3-Clause | pcre2 | 3d497cbb3217749c4fb85f90f3b6f7908b0c1f95 |
| pcsc-lite-libs | 2.4.0-r4 | BSD-3-Clause AND BSD-2-Clause AND ISC | pcsc-lite | 8f98e20b3b5b924d266d168b453e0a8467849572 |
| pipewire-libs | 1.6.8-r4 | MIT AND LGPL-2.1-or-later | pipewire | ad5814b3ee6f1aef1ec86c64c973948d7869511d |
| pixman | 0.46.4-r0 | MIT | pixman | 9337ac809a431f004386ea3e279e3d55f770e7d3 |
| pkgconf | 2.5.1-r0 | ISC | pkgconf | c6f80aa8e59c70d19e2d556c526f151656058536 |
| playerctl | 2.4.1-r3 | LGPL-3.0-or-later | playerctl | 16f24ee78c251b21582e0287728927fe03eed763 |
| polkit-noelogind-libs | 127-r2 | GPL-2.0-or-later | polkit | 025209e827fda3499838c7714346cc029cae62ab |
| popt | 1.19-r4 | MIT | popt | d3abe30d43524bed75a29a3006e703ab51836548 |
| procps-ng | 4.0.6-r0 | GPL-2.0-or-later AND LGPL-2.1-or-later | procps-ng | 99d7511b57e55bc8c6def72765dc59cedbe7e9e5 |
| protobuf-c | 1.5.2-r2 | BSD-2-Clause | protobuf-c | 376203ab3c643835e4a1e5e0de31076e8a429b37 |
| psmisc | 23.7-r0 | GPL-2.0-or-later | psmisc | 8a69d460b3977724ebeed5a607369da769719f3e |
| python3 | 3.14.11-r0 | PSF-2.0 | python3 | a236c40e8ae87b0ec49acbff9ea31bca56d76add |
| rav1e-libs | 0.8.1-r0 | BSD-2-Clause custom | rav1e | 0f7061c11f34e1653f80475dd8e8917016fe4634 |
| readline | 8.3.3-r1 | GPL-3.0-or-later | readline | a854c03acdac188901fb012f7acbee70a36e8041 |
| roc-toolkit-libs | 0.4.0-r1 | MPL-2.0 | roc-toolkit | 9ea23937b2c6f2b3bbd070f7476d5f8f570b555c |
| rsync | 3.5.2-r1 | GPL-3.0-or-later | rsync | c14aaef773a9d3657c429490f68fceaf0a8a94fb |
| runuser | 2.42.3-r1 | GPL-2.0-or-later | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| sbc | 2.1-r0 | GPL-2.0-or-later AND LGPL-2.1-or-later | sbc | 2158fff9179327ffdbaaf7789c377cf57964da17 |
| screen | 5.0.4-r0 | GPL-3.0-or-later | screen | a12a6104dc7c197f1d88b51edfbe2e5d4a4002e3 |
| sdl2 | 2.32.10-r0 | Zlib | sdl2 | 10ae9f72546754ea6b751b3adda76047e74f434e |
| sdl2_image | 2.8.12-r0 | Zlib | sdl2_image | 56f62083910478e306efe0f2d1125c4856951e18 |
| sdl2_mixer | 2.8.2-r0 | Zlib | sdl2_mixer | afa1df9acf68671019e280752286ea2b8bb8139a |
| sdl2_net | 2.2.0-r0 | Zlib | sdl2_net | 730f2f5bdc97be98b2beee33f55134c622e6189c |
| sdl2_ttf | 2.24.0-r0 | Zlib | sdl2_ttf | ca654f95878cf5fe0d632e33367bf06f8c692b62 |
| seatd | 0.9.3-r0 | MIT | seatd | 493aed10300970781e9df821a418b91cf3aa6af2 |
| sed | 4.9-r2 | GPL-3.0-or-later | sed | 84a227baf001b6e0208e3352b294e4d7a40e93de |
| setarch | 2.42.3-r1 | GPL-3.0-or-later AND GPL-2.0-or-later AND GPL-2.0-only AND GPL-1.0-only AND LGPL-2.1-or-later AND BSD-1-Clause AND BSD-3-Clause AND BSD-4-Clause-UC AND MIT AND Public-Domain | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| shadow | 4.20.4-r0 | BSD-3-Clause | shadow | 887e53f0d33132dc30bac4d1e50c48f427855911 |
| shared-mime-info | 2.4-r7 | GPL-2.0-or-later | shared-mime-info | 74df86bcbb3a36bdffe8a4738fadbd44ede405bc |
| skalibs-libs | 2.15.0.0-r0 | ISC | skalibs | f148233038fa9b35932a7996df29f110b32c2160 |
| slang | 2.3.3-r3 | GPL-2.0-or-later | slang | 37d693b12294d28fe8c91a6d6ea4ed81fa0c4d20 |
| smartmontools | 7.5-r0 | GPL-2.0-or-later | smartmontools | 58d667cdf3ede3c43a229418c135d07d25983a44 |
| sndio-libs | 1.10.0-r4 | ISC | sndio | a9e2a2dc46f377eb25884f7fea9834492de7f518 |
| socat | 1.8.1.3-r0 | GPL-2.0-only WITH OpenSSL-Exception | socat | a41b6056e253c1268f63d0b134e8a23e9c875c50 |
| soundtouch | 2.4.1-r0 | LGPL-2.0-or-later | soundtouch | eca3b12c11bd315f8fc843808cf1e89dea4043fc |
| soxr | 0.1.3-r7 | LGPL-2.1-or-later | soxr | a7ec97e438d943083c5e7ffb0c7a20b546c60d31 |
| spandsp | 0.0.6-r5 | LGPL-2.1-only | spandsp | 9024026ee6838388f8b87e52a17495786ed85d4e |
| spdlog | 1.17.0-r0 | MIT | spdlog | 497f47859ce351cd765b368d34896c0da3ee8c10 |
| speexdsp | 1.2.1-r2 | BSD-3-Clause | speexdsp | 33283848034c9885d984c8e8697c645c57324938 |
| spirv-tools | 1.4.341.0-r0 | Apache-2.0 | spirv-tools | 5115d4d26db3422769415dddaf4c909f8aca0017 |
| sqlite | 3.54.1-r1 | blessing | sqlite | 89bcb58d7a77890bb005e6d62cb20731fa2c0c02 |
| sqlite-libs | 3.54.1-r1 | blessing | sqlite | 89bcb58d7a77890bb005e6d62cb20731fa2c0c02 |
| squashfs-tools | 4.7.5-r0 | GPL-2.0-or-later | squashfs-tools | b47a80c6f4d5d2f6da8a6cc45d76f74d2b6cd90a |
| sslscan | 2.2.2-r0 | GPL-3.0-or-later OpenSSL | sslscan | 1eae2e5653b05f74ad314fd927453dc3bf865215 |
| strace | 6.19-r1 | BSD-3-Clause | strace | d37f13efff6f0b692cbe519e0816dd29a9def212 |
| sudo | 1.9.17_p2-r2 | custom ISC | sudo | 231b3edb78d995cabc640c7e118d8a74fd50e6b4 |
| sway | 1.12_rc3-r0 | MIT | sway | 9c2aa7281ad68be62d22de7c258d019c59efaf02 |
| swaybar | 1.12_rc3-r0 | MIT | sway | 9c2aa7281ad68be62d22de7c258d019c59efaf02 |
| swaybg | 1.2.2-r0 | MIT | swaybg | 680e3af93865880b48476d562b081636f5bd3bab |
| swayidle | 1.9.0-r0 | MIT | swayidle | 5d2a2946235480aadec2005913ee89a54fb6e76a |
| swaylock | 1.8.5-r1 | MIT | swaylock | faf07bc07cea43c8ca25886351812b96b52daf89 |
| swaynag | 1.12_rc3-r0 | MIT | sway | 9c2aa7281ad68be62d22de7c258d019c59efaf02 |
| syslinux | 6.04_pre1-r19 | GPL-2.0-or-later | syslinux | d5dfca89b19916b8369b7322bfda4bf396742332 |
| sysstat | 12.7.8-r0 | GPL-2.0-or-later | sysstat | 0665a40c8ab9a399cce7af118128b6005582e664 |
| tar | 1.35-r5 | GPL-3.0-or-later | tar | a9e2a2dc46f377eb25884f7fea9834492de7f518 |
| tcpdump | 4.99.6-r1 | BSD-3-Clause | tcpdump | 1e5342cc5257c8fcf84f1631a213605c2caeab96 |
| tcpflow | 1.6.1-r14 | GPL-3.0-only | tcpflow | f0f4073d70229f3e59650d79c2ea9a8ca2005898 |
| tdb-libs | 1.4.15-r1 | LGPL-3.0-or-later | tdb | 138cce73b696a2c7b1af3f4d4c2e7da8b643839d |
| tiff | 4.7.2-r0 | libtiff | tiff | bbcfbafeadf5dac4744d065ac69338c1b58fc0d1 |
| tmux | 3.7c-r0 | ISC | tmux | 837717d6f763da6b2a19d37888ea455dbcb83062 |
| traceroute | 2.1.6-r0 | GPL-2.0-or-later | traceroute | 08d1ffc551bf57e4526f392d3a14a344a2fecb7c |
| tree | 2.3.2-r0 | GPL-2.0-or-later | tree | 429bf8299b274b32b6bb940fd5b1ba171e32872a |
| tslib | 1.24-r0 | LGPL-2.0-or-later | tslib | a83fa360ad5763f7af99da39c0e948c824f0926b |
| tzdata | 2026f-r0 | Public-Domain | tzdata | 63faba7f731ad47f4cd60d3ff34ff1aadd49c091 |
| udev-init-scripts | 35-r1 | GPL-2.0-only | udev-init-scripts | 7501172a312403cb494042f8aa8f9faf7b354790 |
| unzip | 6.0-r16 | custom | unzip | b7410ac718d5eeae21001de5cae9159f597bb517 |
| upower | 1.91.0-r2 | GPL-2.0-or-later | upower | 141ab05cb68ff13a2e922efc2434e87b72dad6e8 |
| usbutils | 019-r0 | GPL-2.0-or-later | usbutils | 72028ebbde801cb0636abd3a0b278fb82ed94d2a |
| userspace-rcu | 0.15.3-r0 | LGPL-2.1-or-later | userspace-rcu | e7494294eddc019bc834a79e1eedeca35de22733 |
| utf8proc | 2.11.3-r0 | MIT custom | utf8proc | b685d8f4515cf8e738f3920da6c86eb63191239a |
| util-linux-login | 2.42.3-r1 | GPL-2.0-or-later AND BSD-1-Clause | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| util-linux-misc | 2.42.3-r1 | GPL-3.0-or-later AND GPL-2.0-or-later AND GPL-2.0-only AND GPL-1.0-only AND LGPL-2.1-or-later AND BSD-1-Clause AND BSD-3-Clause AND BSD-4-Clause-UC AND MIT AND Public-Domain | util-linux | d98c55af59055e6ca60fbe36e171546918709965 |
| utmps-libs | 0.1.3.3-r0 | ISC | utmps | 900a4ecef77ae677eab8243b99f2c40cbf8ea35b |
| vim | 9.2.1611-r0 | Vim | vim | 336ceac70cb47ac743901f9714614e182e7eaae1 |
| vim-common | 9.2.1611-r0 | Vim | vim | 336ceac70cb47ac743901f9714614e182e7eaae1 |
| vo-aacenc | 0.1.3-r3 | Apache-2.0 | vo-aacenc | ec85fe7c1a78cb5e8e5d7d48913efe7947a0d2a8 |
| vo-amrwbenc | 0.1.3-r3 | Apache-2.0 | vo-amrwbenc | 5c59dec30aa538ae88d9dcfd533c3ed64b81421b |
| vulkan-loader | 1.4.347-r0 | Apache-2.0 | vulkan-loader | 07bac49555d7efd5cf8133ae2c4f5cd4c3bb39b4 |
| vulkan-tools | 1.4.347-r0 | Apache-2.0 | vulkan-tools | 4eea9ca4e4a2c33d31b04fcdfffd3d14ff22c976 |
| waybar | 0.15.0-r2 | MIT | waybar | 6a2dbcc417398dbad11d0eeaf4b1acc7246212ee |
| wayland-libs-client | 1.25.0-r0 | MIT | wayland | 5960a969742897aba03257e84f0aa40f3c1e84d6 |
| wayland-libs-cursor | 1.25.0-r0 | MIT | wayland | 5960a969742897aba03257e84f0aa40f3c1e84d6 |
| wayland-libs-egl | 1.25.0-r0 | MIT | wayland | 5960a969742897aba03257e84f0aa40f3c1e84d6 |
| wayland-libs-server | 1.25.0-r0 | MIT | wayland | 5960a969742897aba03257e84f0aa40f3c1e84d6 |
| wbg | 1.3.0-r1 | MIT | wbg | a88efe89c31af1953bb2cc1ba160d452041e4b22 |
| webrtc-audio-processing-2 | 2.1-r1 | custom | webrtc-audio-processing-2 | f6f70577078e2d6287260fbc63749b016dee0df5 |
| wget | 1.25.0-r3 | GPL-3.0-or-later WITH OpenSSL-Exception | wget | 7a02ccbc115c031eddb5836df5ed9bf41fb3bd8a |
| which | 2.23-r0 | GPL-2.0-or-later | which | 183087ae9c6007705b52b2a502a35b444ad41b95 |
| whois | 5.6.6-r0 | GPL-2.0-or-later | whois | 5dcdef95fde3a1a56836cbeb71b0491d9eb0687e |
| wireless-regdb | 2025.10.07-r0 | ISC | wireless-regdb | b622fe09a3d285b16d15fac251b30464be85f7aa |
| wireless-tools | 30_pre9-r5 | GPL-2.0-only | wireless-tools | 999fda402ae45258bb76de73c05946c52eae3067 |
| wireless-tools-libs | 30_pre9-r5 | GPL-2.0-only | wireless-tools | 999fda402ae45258bb76de73c05946c52eae3067 |
| wireplumber-libs | 0.5.15-r0 | LGPL-2.1-or-later | wireplumber | adcd5342b81044f65eb3a5eaceee3d084ebfb182 |
| wl-clipboard | 2.2.1-r1 | GPL-3.0-or-later | wl-clipboard | 2a247ad4cb1ad8ee64353a1c815ee855687c20d2 |
| wlroots0.20 | 0.20.2-r0 | MIT | wlroots0.20 | 7ba24e6c28edf7c6ad9f3f0b5d9512ef13109ae6 |
| wpa_supplicant | 2.11-r4 | BSD-3-Clause | wpa_supplicant | a5e7e28d156656420281cc42d2671d795239e6a7 |
| x264-libs | 0.164.3108-r1 | GPL-2.0-or-later | x264 | 21efe0fb007d881e130592303c1a454434e055eb |
| x265-libs | 4.1-r0 | GPL-2.0-or-later | x265 | d3b7a03815c4db9a1561bcad406ade4209c08145 |
| xcb-util-renderutil | 0.3.10-r0 | MIT | xcb-util-renderutil | 72959c97a7f1a16c7cac34bca08b11266602e244 |
| xcb-util-wm | 0.4.2-r0 | MIT | xcb-util-wm | 6867e384dbfbd0b8efadbca989e9778190e89496 |
| xdg-utils | 1.2.1-r1 | MIT | xdg-utils | 6867e384dbfbd0b8efadbca989e9778190e89496 |
| xfsprogs | 7.0.1-r1 | LGPL-2.1-or-later | xfsprogs | 9bd236fe068c50851b49dd211ddd5f7769fffc90 |
| xkeyboard-config | 2.47-r0 | MIT | xkeyboard-config | ec89b244a8f186e061fdc6433d384e93c4155ff7 |
| xprop | 1.2.8-r0 | MIT | xprop | 6867e384dbfbd0b8efadbca989e9778190e89496 |
| xset | 1.2.5-r1 | MIT | xset | e1b77cbba8275696e70cc7c1c4c8d25961f84393 |
| xvidcore | 1.3.7-r2 | GPL-2.0-or-later | xvidcore | 2e85ba2de76e0840b9a6b1bcd1d1e1c777b56230 |
| xxd | 9.2.1611-r0 | Vim | vim | 336ceac70cb47ac743901f9714614e182e7eaae1 |
| xz | 5.8.5-r0 | GPL-2.0-or-later AND 0BSD AND Public-Domain AND LGPL-2.1-or-later | xz | 5504df8c8b316d71b6c1aa4eae2d6f9665326536 |
| xz-libs | 5.8.5-r0 | GPL-2.0-or-later AND 0BSD AND Public-Domain AND LGPL-2.1-or-later | xz | 5504df8c8b316d71b6c1aa4eae2d6f9665326536 |
| yaml | 0.2.5-r2 | MIT | yaml | 8bac74716d06c84627ab02d101fd9d2bafd0a34c |
| yash | 2.60-r0 | GPL-2.0-or-later | yash | a176a7d65ac30ae499bc6675ea2789012716a919 |
| yash-binsh | 2.60-r0 | GPL-2.0-or-later | yash | a176a7d65ac30ae499bc6675ea2789012716a919 |
| zip | 3.0-r13 | Info-ZIP | zip | 14226268fa7d58f8faa74d8971ce1503959b8345 |
| zlib | 1.4-r0 | Zlib | zlib | bdf501c870a92a05c097857401f69c48c4810384 |
| zsh | 5.9-r7 | MIT-Modern-Variant AND GPL-2.0-only | zsh | 7a1aed1aeefea3d67d8dd9fd5adafc3bbaa470b8 |
| zstd | 1.6.0-r1 | BSD-3-Clause OR GPL-2.0-or-later | zstd | 8875de0237da8c118a74218f07ab60adf722e419 |
| zstd-libs | 1.6.0-r1 | BSD-3-Clause OR GPL-2.0-or-later | zstd | 8875de0237da8c118a74218f07ab60adf722e419 |

## kOS own code - PolyForm Noncommercial 1.0.0

The kOS project's own source code (kernel, shell, desktop, utilities, build
scripts and generated assets) is licensed under the PolyForm Noncommercial
License 1.0.0. The full text is in `LICENSE` at the repository root. This
license does not apply to third-party components bundled with kOS; those
remain under their own licenses.

## Doom / doomgeneric - GNU GPL v2

The kOS Doom port uses `doomgeneric` and id Software's Doom source release,
distributed under the GNU General Public License version 2. The doomgeneric
sources are included in this repository under `games/doom/doomgeneric/`,
with the license text in `games/doom/doomgeneric/LICENSE` and a copy in
`licenses/GPL-2.0.txt`. `doom1.wad` is the freely redistributable shareware
episode from id Software.

## Fonts - SIL Open Font License 1.1

Fonts bundled with kOS (for example JetBrains Mono and CaskaydiaCove Nerd
Font in `build/fonts/` and `rootfs-gfx/usr/share/fonts/`) are distributed
under the SIL Open Font License 1.1. The full text is in `licenses/OFL-1.1.txt`.

## ASCII art cup - CC BY 4.0

The ASCII coffee cup used by `kos-dash` and `kos-fetch`
(`rootfs-gfx/etc/kos/ascii/`) is by TextEditor.com
(<https://texteditor.com/gallery/food/#art-coffee>), licensed under Creative
Commons Attribution 4.0 International. See `licenses/CC-BY-4.0.txt`.

## Rust standard library, SDL2, musl and Chromium

- Rust applications in `rust/` are built with the Rust toolchain. The Rust
  standard library is dual-licensed MIT/Apache-2.0; texts are in
  `licenses/MIT.txt` and `licenses/Apache-2.0.txt`.
- SDL2 (if present in the image) is licensed under the zlib license; see
  `licenses/Zlib.txt`.
- musl libc and the Alpine package set are covered by their package licenses
  in the table above; musl is MIT-licensed (`licenses/MIT.txt`).
- Chromium is BSD-3-Clause and includes many third-party components; see
  `licenses/BSD-3-Clause.txt` and the Chromium source tree bundled in the
  Alpine `chromium` packages.

## Source code offer

For GPL, LGPL and AGPL components, see `SOURCE_OFFER.md` for the written
offer describing where to obtain the corresponding source code and how to
request it.
