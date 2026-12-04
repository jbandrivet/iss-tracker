#!/bin/sh
# Construit iss-tracker_<version>_amd64.deb à la racine du projet.
# Compile dans Ubuntu 22.04 : le binaire n'exige alors qu'une ancienne glibc.
set -eu
cd "$(dirname "$0")/.."

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
DEB="iss-tracker_${VERSION}_amd64.deb"
ROOT=target/deb/iss-tracker
IMAGE=iss-tracker-construction

docker build -q -t "$IMAGE" packaging/ >/dev/null
docker run --rm --user "$(id -u):$(id -g)" \
    -v "$PWD:/projet" -w /projet \
    -v "$HOME/.cargo/registry:/cargo/registry" \
    -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=target/ubuntu2204 \
    -e PATH=/opt/rust/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin \
    "$IMAGE" /opt/rust/bin/cargo build --release

BIN=target/ubuntu2204/release/iss-tracker
rm -rf "$ROOT"
install -Dm755 "$BIN" "$ROOT/usr/bin/iss-tracker"
install -Dm755 packaging/auto-maj "$ROOT/usr/libexec/iss-tracker/auto-maj"
install -Dm644 packaging/org.isstracker.policy "$ROOT/usr/share/polkit-1/actions/org.isstracker.policy"
install -Dm644 packaging/iss-tracker.desktop "$ROOT/usr/share/applications/iss-tracker.desktop"
for taille in 16 24 32 48 64 128 256 512; do
    install -Dm644 "assets/icons/iss-tracker-$taille.png" \
        "$ROOT/usr/share/icons/hicolor/${taille}x${taille}/apps/iss-tracker.png"
done
install -Dm644 README.md "$ROOT/usr/share/doc/iss-tracker/README.md"
cat > "$ROOT/usr/share/doc/iss-tracker/copyright" <<COPYRIGHT
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: iss-tracker

Files: *
Copyright: 2026 Jean-Baptiste Andrivet
License: MIT
$(sed 's/^$/./; s/^/ /' LICENSE)

Files: assets/textures/*
Copyright: NASA (domaine public)
License: public-domain

Files: assets/icons/actualiser.png assets/icons/moi.png assets/icons/terre.png
 assets/icons/position.png assets/icons/quitter.png
Copyright: Projet Tango
License: public-domain

Files: assets/fonts/*
Copyright: Bitstream, Tavmjong Bah et les auteurs de DejaVu
License: Bitstream-Vera
 Voir https://dejavu-fonts.github.io/License.html
COPYRIGHT

GLIBC=$(objdump -T "$BIN" | grep -oE 'GLIBC_[0-9.]+' | sed 's/GLIBC_//' | sort -Vu | tail -1)
mkdir -p "$ROOT/DEBIAN"
cat > "$ROOT/DEBIAN/control" <<CONTROL
Package: iss-tracker
Version: $VERSION
Section: science
Priority: optional
Architecture: amd64
Installed-Size: $(du -sk "$ROOT/usr" | cut -f1)
Depends: libc6 (>= $GLIBC), libgcc-s1, libgl1, libegl1, libxkbcommon0, libwayland-client0, libwayland-cursor0, libwayland-egl1, libx11-6, libxcursor1, libxi6, libxkbcommon-x11-0, ca-certificates, curl, apt, pkexec | policykit-1, polkitd | policykit-1
Maintainer: Jean-Baptiste Andrivet <jeanbaptisteandrivet@gmail.com>
Description: Suivi en direct de la Station spatiale internationale
 Affiche la position de l'ISS sur un globe 3D, son orbite à venir, le jour et
 la nuit, et le prochain passage au-dessus de chez vous, dans une fenêtre au
 look Ubuntu d'autrefois. Les éléments d'orbite sont rechargés à chaque
 démarrage ; sans réseau, la position est calculée sur l'ordinateur.
CONTROL

dpkg-deb --root-owner-group -b "$ROOT" "$DEB"
# Même paquet sous un nom fixe : le site GotoAndrivet le prend à
# releases/latest/download/iss-tracker_amd64.deb (la mise à jour de l'appli, elle,
# cherche le nom avec la version).
cp "$DEB" iss-tracker_amd64.deb
echo "$DEB (glibc >= $GLIBC)"
