#!/usr/bin/env bash
# Build the Skyward recovery image for the Motorola ThinkPhone (bronco).
#
# Skyward rides on the Infinity X recovery image: its init, adbd, fastbootd,
# SELinux policy and libraries stay, and only system/bin/recovery becomes
# Skyward. That base is the recovery the Infinity X build makes, such as
# ../bronco/out/target/product/bronco/recovery.img, and is not in this
# repository:
#
# This build carries no root methods: no `--features roots`, no Root page.
#
#   scripts/build-bronco.sh --stock ../bronco/out/target/product/bronco/recovery.img [--out IMG]
#
# Needs rustup's aarch64-linux-android target, cargo-ndk, and an Android NDK
# r29 or newer in ANDROID_NDK_HOME (or one under ~/toolchains or /opt).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

stock=${STOCK_RECOVERY:-}
out=${OUT:-$root/out/skyward-bronco.img}

while [ $# -gt 0 ]; do
    case $1 in
        --stock) stock=$2; shift 2 ;;
        --out) out=$2; shift 2 ;;
        -h|--help) sed -n '2,14p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
done
[ -n "$stock" ] || { echo "no stock recovery: pass --stock (see --help)" >&2; exit 2; }
[ -f "$stock" ] || { echo "no stock recovery at $stock" >&2; exit 1; }

ndk=${ANDROID_NDK_HOME:-}
if [ -z "$ndk" ]; then
    ndk=$( { ls -d "$HOME"/toolchains/android-ndk-* "$HOME"/Android/Sdk/ndk/* /opt/android-ndk* 2>/dev/null || true; } | tail -n 1)
fi
[ -n "$ndk" ] || { echo "no NDK: set ANDROID_NDK_HOME" >&2; exit 1; }
export ANDROID_NDK_HOME=$ndk

# The build stamps itself with the time it was made, written as a release's
# publication time comes back from GitHub, which is what the update page
# compares; nothing at runtime parses a time.
export SKYWARD_BUILD=${SKYWARD_BUILD:-$(date -u +%Y-%m-%dT%H:%M:%SZ)}

cargo ndk -t arm64-v8a --platform 30 build --locked --release -p skyward
cargo build --locked --release -p skyward-pack

# The second system's first program runs before any library is there to
# load, so it is linked statically and built into a target directory of its
# own, where the static flags do not reach the rest.
RUSTFLAGS="-C target-feature=+crt-static" \
    cargo ndk -t arm64-v8a --platform 30 build --locked --release -p skyward-system-init \
    --target-dir target/system-init

mkdir -p "$(dirname "$out")"
target/release/skyward-pack recovery \
    --stock "$stock" \
    --binary "$root/target/aarch64-linux-android/release/skyward" \
    --system-init "$root/target/system-init/aarch64-linux-android/release/system-init" \
    --config "$root/devices/bronco.toml" \
    --font "$root/resources/fonts/MiSansVF.ttf" \
    --mono "$root/resources/fonts/KirkMono-Regular.ttf" \
    --mono-license "$root/resources/fonts/KirkMono-OFL.txt" \
    --out "$out"

( cd "$(dirname "$out")" && sha256sum "$(basename "$out")" >"$(basename "$out").sha256" )
echo "built $out for build $SKYWARD_BUILD"
echo "flash it with: fastboot flash recovery_<slot> $out"
