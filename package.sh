#!/usr/bin/env bash
# =============================================================================
# package.sh
# Ejecuta `npm run tauri build` y, si la versión en tauri.conf.json es una
# pre-release del estilo X.Y.Z-N-alpha (o beta/rc), reempaqueta el .deb
# cambiando el primer "-" por "~" (X.Y.Z~N-alpha) tanto en DEBIAN/control como
# en el nombre del archivo .deb, para que Debian/APT lo ordene por debajo de
# la versión estable X.Y.Z.
#
# El .deb se deja en ~/Descargas/SoplosApps/ y, si todo ha ido bien, se borra
# src-tauri/target. Si algo falla antes, target se conserva.
#
# Ejemplos:
#   3.0.0-1-alpha  ->  3.0.0~1-alpha
#   3.0.0-2-beta   ->  3.0.0~2-beta
#   3.0.0          ->  3.0.0 (sin cambios)
#   3.0.0-1        ->  3.0.0-1 (sin cambios)
#
# Uso: ./package.sh
# =============================================================================

set -euo pipefail

PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TARGET_DIR="$PROJECT_DIR/src-tauri/target"
DEB_DIR="$TARGET_DIR/release/bundle/deb"
DEST_DIR="$HOME/Descargas/SoplosApps"

cd "$PROJECT_DIR"

CODE_VERSION="$(sed -n 's/^[[:space:]]*"version":[[:space:]]*"\([^"]*\)".*/\1/p' src-tauri/tauri.conf.json | head -n 1)"
if [[ "$CODE_VERSION" =~ ^([0-9]+\.[0-9]+\.[0-9]+)-([0-9]+-[a-zA-Z0-9.]+)$ ]]; then
    DEB_VERSION="${BASH_REMATCH[1]}~${BASH_REMATCH[2]}"
else
    DEB_VERSION="$CODE_VERSION"
fi

echo "Versión en código: $CODE_VERSION -> Versión en .deb: $DEB_VERSION"

npm run tauri build

DEB="$(find "$DEB_DIR" -maxdepth 1 -name "*_${CODE_VERSION}_*.deb" -print -quit)"
[[ -n "$DEB" ]] || { echo "ERROR: no se encontró el .deb para $CODE_VERSION en $DEB_DIR" >&2; exit 1; }

if [[ "$DEB_VERSION" != "$CODE_VERSION" ]]; then
    WORK="$(mktemp -d -p "$PROJECT_DIR" .repack.XXXXXX)"
    trap 'rm -rf "$WORK"' EXIT

    dpkg-deb -R "$DEB" "$WORK/pkg"
    sed -i "s/^Version:.*/Version: $DEB_VERSION/" "$WORK/pkg/DEBIAN/control"

    PACKAGE="$(dpkg-deb -f "$DEB" Package)"
    ARCH="$(dpkg-deb -f "$DEB" Architecture)"
    NEW_DEB="$DEB_DIR/${PACKAGE}_${DEB_VERSION}_${ARCH}.deb"

    dpkg-deb --root-owner-group -b "$WORK/pkg" "$NEW_DEB" > /dev/null
    rm -f "$DEB"
    DEB="$NEW_DEB"
fi

mkdir -p "$DEST_DIR"
cp "$DEB" "$DEST_DIR/"
echo "Generado: $DEST_DIR/$(basename "$DEB") (Version: $(dpkg-deb -f "$DEB" Version))"

rm -rf "$TARGET_DIR"
echo "Eliminado: $TARGET_DIR"
