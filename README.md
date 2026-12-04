# Suivi de l'ISS

Version Rust de `iss.html` : la Station spatiale internationale en direct sur un
globe 3D, dans une fenêtre au look Ubuntu « Human » de 2008.

## Installer

Télécharger le fichier `.deb` de la dernière version sur
https://github.com/jbandrivet/iss-tracker/releases/latest, puis :

    sudo apt install ./iss-tracker_1.1.0_amd64.deb

L'appli se trouve ensuite dans le menu, sous « Suivi de l'ISS ».

## Mises à jour

À chaque démarrage, l'appli regarde s'il existe une version plus récente sur GitHub.
S'il y en a une, elle l'installe toute seule, sans mot de passe, et le note dans le
journal : la nouvelle version sert au prochain lancement.

L'installation passe par `/usr/libexec/iss-tracker/auto-maj`, lancé par pkexec. Ce
script ne télécharge que depuis ce dépôt et n'accepte qu'un paquet `iss-tracker` plus
récent que celui installé. La règle polkit `org.isstracker.automaj` le permet sans mot
de passe à la personne assise devant l'ordinateur.

## Ce qu'elle fait

- À chaque démarrage, elle télécharge les éléments d'orbite (TLE) de l'ISS depuis
  wheretheiss.at, ou CelesTrak si le premier ne répond pas, puis toutes les 6 heures.
- Sans réseau, elle reprend la dernière copie enregistrée et calcule la position elle-même.
- Elle affiche la position en direct, l'orbite à venir, le cercle de visibilité,
  le jour et la nuit, et le prochain passage au-dessus de chez vous.
- Au premier lancement, le lieu est estimé d'après la connexion Internet (ipwho.is,
  précision : la ville). Le bouton « Ma position » permet de le changer.

Réglages : `~/.config/iss-tracker/`. Copie des TLE : `~/.cache/iss-tracker/`.

## Reconstruire le paquet et publier

    ./packaging/make-deb.sh
    gh release create v1.1.0 iss-tracker_1.1.0_amd64.deb

Le numéro de version se change dans `Cargo.toml`. Le nom du fichier doit rester
`iss-tracker_<version>_amd64.deb` et le tag `v<version>`, sinon la mise à jour
automatique ne le trouve pas.

La compilation se fait dans un conteneur Ubuntu 22.04 pour que le paquet marche aussi
sur les anciens systèmes (Docker requis).

## Vérifier

    cargo test --release
    cargo build --release --features essai --target-dir target/essai

La version d'essai rejoue des clics et prend des captures : voir `src/essai.rs`.

## Crédits

Images de la Terre : NASA (Blue Marble, Black Marble), via le paquet three-globe.
Icônes : Tango (domaine public). Police : DejaVu.
