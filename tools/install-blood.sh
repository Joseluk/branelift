#!/bin/sh
# Puts the release of Blood that CI uses in DIR, and prints where its programs are. Linux and Windows x86-64, and macOS.
# BLOOD_VERSION=.. BLOOD_SHA256=.. sh tools/install-blood.sh DIR
set -eu
programs=.
case $(uname -s) in
    Darwin) archive=blood-$BLOOD_VERSION-macos-arm64.tar.gz ;;
    MINGW* | MSYS*) archive=blood-$BLOOD_VERSION-windows-x86_64.zip programs=bin ;;
    *) archive=blood-$BLOOD_VERSION-linux-x86_64.tar.gz ;;
esac
mkdir -p "$1"
cd "$1"
curl -fsSLO --retry 5 --retry-all-errors "https://github.com/anomalyco/blood/releases/download/v$BLOOD_VERSION/$archive"
if command -v sha256sum > /dev/null; then check=sha256sum; else check="shasum -a 256"; fi
echo "$BLOOD_SHA256  $archive" | $check -c - >&2
case $archive in
    # The `tar` of Windows opens it. That of Git does not.
    *.zip) "$SYSTEMROOT/System32/tar.exe" -xf "$archive" ;;
    *) tar -xzf "$archive" ;;
esac
rm "$archive"
cd "$programs"
if command -v cygpath > /dev/null; then cygpath -w "$PWD"; else pwd; fi
