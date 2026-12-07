![Skyward Recovery](assets/hero.jpg)

# Skyward

Skyward is a recovery written in Rust. The `device/combined` branch builds for
the Motorola ThinkPhone and Samsung Galaxy S20 FE 5G from one source tree.
Each image is packed with its own device configuration and recovery ramdisk.

## Fork changes

| Patch area | What remains compared with upstream 0.5.2 | Scope |
| --- | --- | --- |
| Device builds | Infinity X recovery base and slot-aware releases for ThinkPhone. LineageOS recovery base, gzip ramdisk, compact font and Odin packaging for Galaxy S20 FE 5G. | `bronco` / `r8q` |
| SD card | Detect and mount the tray by controller. Patch GPIO 77 to active-low with a pull-up in the packed recovery's device trees. | `r8q` |
| Partition layout | Handle unsuffixed partitions, open data and keep the recovery on a device with a single recovery partition. | Non-A/B devices |
| Decryption and vendor services | Preserve inline encryption, find the device's key services and libraries, and use the installed system's build properties. Both device configs include their tuned Qualcomm service chains. | Shared code and device configs |
| Installer and sideload | Inspect and extract OTA payload images, check package and partition compatibility, confirm downgrades, support more update-script tools, and harden USB handover and update-engine cleanup. | Shared |
| Updates | Read per-device recovery assets from the fork's GitHub releases. The optional Infinity X ROM updater is enabled through a ROM feed in the device config. | Shared, with recovery updates enabled on both devices |
| WLAN, charging and settings | Persist settings and saved Wi-Fi networks, restore WLAN when requested, and follow the OS charge limit through the configured device switch. | Shared code and device configs |
| Backup and file operations | Keep restores within the selected partition, improve backup I/O and cleanup, and support the microSD tray wherever configured. | Shared |
| UI and packaging | Keep the 15-language catalog, USB status icon and device-specific feature visibility. Carry the fork's installer tools. | Shared |

## Features

- Decrypt the data partition
- Install zips, full OTA packages, payloads and partition images, from internal
  storage, a USB drive or adb sideload
- Take boot, init_boot, vendor_boot, recovery, dtbo and vbmeta images out of a
  system package
- A partition image goes where what it holds says: a whole super, a logical
  partition in super, a sparse image expanded as it is written, or the
  partition its file is named after
- `7za` and `zstd` for install scripts, which ROMs with a super image compressed by zstd use to flash it, and an `unzip` whose `-p` streams the image as it reads it
- Install a second system beside the installed one, and switch between them
- Online system updates
- Skyward's own updates, from its newest release on GitHub
- Backup and restore, with internal storage and each user's own files, to
  internal storage, a USB drive or the card in the microSD tray, held read and
  written at `/mnt/sdcard`
- Wipe data and factory reset
- Mount partitions, repair and format filesystems
- File manager and terminal
- WLAN
- 62 time zones by part of the world, or the one the installed system uses
- MTP file transfer, adb and fastbootd
- Reboot to system, recovery, fastboot, bootloader or EDL, and switch slots
- Light and dark themes
- 15 languages: 简体中文, 繁體中文, English, Türkçe, Русский, Українська, Español,
  Português (Brasil), Bahasa Indonesia, Tiếng Việt, Deutsch, Français, Italiano,
  Polski and 日本語. Skyward starts in the system's language where it speaks it,
  and in English otherwise

## Building

Skyward builds with the version of Rust that `rust-toolchain.toml` names, with its
`aarch64-linux-android` target, the Android NDK r29 and
[cargo-ndk](https://github.com/bbqsrc/cargo-ndk).

```sh
rustup target add aarch64-linux-android
cargo install cargo-ndk

cargo ndk -t arm64-v8a --platform 30 build --release -p skyward
cargo build --release -p skyward-pack
```

The second system's first program runs before any library is there to load, so it
is built as a static program:

```sh
RUSTFLAGS="-C target-feature=+crt-static" cargo ndk -t arm64-v8a --platform 30 build --release -p skyward-system-init --target-dir target/system-init
```

The packer builds each image with the matching configuration and base recovery.

| Device | Config | Build command | Release tag | Flash format |
| --- | --- | --- | --- | --- |
| ThinkPhone (`bronco`) | [bronco.toml](devices/bronco.toml) | `scripts/build-bronco.sh --stock /path/to/infinity-x/recovery.img` | `bronco-*` | `skyward-bronco.img` for fastboot on the active recovery slot |
| Galaxy S20 FE 5G (`r8q`) | [r8q.toml](devices/r8q.toml) | `scripts/build-r8q.sh` | `r8q-*` | `skyward-r8q.tar` for Odin AP or `skyward-r8q.img` for Heimdall RECOVERY |

The **Release bronco** workflow verifies the Infinity X recovery against the ROM
mirror's published SHA-256. The **Release r8q** workflow uses the checksum pinned
in its build script for the LineageOS recovery. Local outputs default to `out/`
and include SHA-256 files. The r8q image uses a compact MiSans font so it fits
its recovery partition. If the language catalogs gain characters, regenerate
the font with `python scripts/subset-r8q-font.py` using Python with FontTools
installed. Set `SKYWARD_DEVICE=bronco` or `SKYWARD_DEVICE=r8q`
when previewing a device.

Tests and lints run on the computer; what runs only on the phone is linted for
it:

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo ndk -t arm64-v8a --platform 30 clippy --workspace --all-targets -- -D warnings
```

The tests whose names start with `on_the_phone` make filesystems, mount them and
set encryption keys, which only a phone does. With a phone in Skyward attached over
adb, its data partition open, `cargo ndk` pushes each test program to the phone and
runs it there, one test at a time:

```sh
cargo ndk -t arm64-v8a --platform 30 test -p skyward -p skyward-block -p skyward-files -p skyward-install -p skyward-mtp -p skyward-vab on_the_phone -- --test-threads=1
```

## Languages

Each language's texts are one file in `crates/skyward-ui/locales`, named by its
locale: `tr.toml`, `pt-BR.toml`. `en.toml` is the reference, with a comment on
where each text shows. The build reads every file and stops on a text that is
missing, or that names a value in braces the English text does not.

To correct a translation, change its text in the language's file. To check how it
looks, draw the pages in that language with `skyward-preview --lang`. With each
page, it says which texts did not fit their place: `cut short in` for a text that
ends in an ellipsis, `set at 80% in` for a label set smaller to fit its key, button
or slider, `past the edge in` for a text that runs off the screen, and `overlap in`
for two texts that run into each other.

## License

[GPL-3.0-or-later](LICENSE). Skyward is KirKlin's.
