# Suivi de l'ISS

Version Rust de `iss.html` : la Station spatiale internationale, la station chinoise
Tiangong et le télescope Hubble en direct sur un globe 3D, dans une fenêtre au look
Ubuntu « Human » de 2008.

## Installer

Télécharger le fichier `.deb` de la dernière version sur
https://github.com/jbandrivet/iss-tracker/releases/latest, puis :

    sudo apt install ./iss-tracker_1.2.1_amd64.deb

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

- On choisit le satellite suivi : ISS, Tiangong ou Hubble (menu « Satellite » ou les
  trois boutons à gauche). Le choix est gardé pour le lancement suivant.
- À chaque démarrage, puis toutes les 6 heures, elle télécharge les éléments d'orbite
  (TLE) des trois satellites : wheretheiss.at (ISS seulement), puis CelesTrak, puis
  tle.ivanstanojevic.me si les premiers ne répondent pas.
- La position est calculée sur l'ordinateur à partir des TLE. Pour l'ISS seulement,
  wheretheiss.at donne aussi la position en direct.
- Sans réseau, elle reprend la dernière copie enregistrée.
- Elle affiche la position, l'orbite à venir, le cercle de visibilité, le jour et la
  nuit, et le prochain passage au-dessus de chez vous. Hubble ne passe qu'au ras de
  l'horizon sud depuis la France (2° à Lyon), et jamais au nord de 51° de latitude.
- Au premier lancement, le lieu est estimé d'après la connexion Internet (ipwho.is,
  précision : la ville). Le bouton « Ma position » permet de le changer.

Réglages : `~/.config/iss-tracker/`. Copie des TLE : `~/.cache/iss-tracker/` (un fichier par satellite).

## Reconstruire le paquet et publier

    ./packaging/make-deb.sh
    gh release create v1.2.1 iss-tracker_1.2.1_amd64.deb iss-tracker_amd64.deb

Le numéro de version se change dans `Cargo.toml`. Le nom du fichier doit rester
`iss-tracker_<version>_amd64.deb` et le tag `v<version>`, sinon la mise à jour
automatique ne le trouve pas. `iss-tracker_amd64.deb` est le même paquet sous un nom fixe,
pour la page de téléchargement du site GotoAndrivet.

La compilation se fait dans un conteneur Ubuntu 22.04 pour que le paquet marche aussi
sur les anciens systèmes (Docker requis).

## Vérifier

    cargo test --release
    cargo build --release --features essai --target-dir target/essai

La version d'essai rejoue des clics et prend des captures : voir `src/essai.rs`.

## Crédits

Images de la Terre : NASA (Blue Marble, Black Marble), via le paquet three-globe.
Icônes : Tango (domaine public). Police : DejaVu.
