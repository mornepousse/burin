<div align="center">

<img src="release/burin.png" width="150" alt="Le logo de Burin : un bloc orange gravé, creusé d’une poche ronde">

# Burin

**Dessinez, puis usinez.**

Un logiciel de bureau pour dessiner des pièces, préparer des parcours d'outil
et écrire les fichiers de commande d'une machine CNC.

Linux · Windows · Navigateur · Français · English

**[Site](https://burin.cc/)** ·
**[Télécharger](https://github.com/mornepousse/burin/releases/latest)** ·
**[Essayer dans le navigateur](https://burin.cc/app/)** ·
[English version](README.md)

</div>

![Une pièce usinée dans l'aperçu 3D de Burin, dans une planche de hêtre](docs/apercu-3d.png)

> [!WARNING]
> **Burin n'a encore usiné que quelques vrais travaux.** Une erreur dans un fichier de coupe peut casser
> une fraise ou abîmer une pièce. Vérifiez chaque fichier dans un simulateur, puis faites-le tourner à
> vide, fraise bien au-dessus de la matière, avant de couper.

## Ce qu'il sait faire

| | |
|---|---|
| **Espaces de travail** | Deux, au choix en haut à gauche : **Dessin** pour dessiner et modeler, **Usinage** pour les parcours, l'aperçu et les fichiers machine. Chacun garde son panneau à gauche, ouvert depuis une bande d'icônes le long de la fenêtre, et Burin passe au bon quand vous ouvrez quelque chose de l'autre |
| **Se repérer** | Une apparence claire « atelier » ou sombre ; une couleur par famille d'outils ; **Ctrl+K** pour trouver une commande par son nom ; une fiche avec la position, la taille et le calque de la sélection, à modifier directement ; un écran d'accueil avec les dessins des projets récents et des modèles de départ (plaque à graver, sous-verre, petite boîte) |
| **Dessiner** | Lignes, courbes, arcs, cercles, ellipses, rectangles, polygones, étoiles, spirales, texte (polices de l'ordinateur, gras, italique, alignement, et 38 polices à trait unique pour la gravure), cotes, contraintes d'esquisse |
| **Modifier** | Déplacer, tourner et redimensionner à la souris (avec une valeur exacte tapée au clavier), décaler, souder, couper, aligner, copier en série, lisser les tracés, **créer une boîte** (panneaux à entailles, à tenons traversants ou en onglet à 45° ; couvercle posé, emboîté ou coulissant ; séparations dans des fentes ; poignées ; vis ou boulons à écrous captifs), **clés papillon** en travers d'un joint |
| **Organiser** | Calques, groupes, **pièces** (on sélectionne un seul trou sans rien dégrouper, mais la pièce se déplace d'un bloc), **plusieurs plaques** par travail, imbrication qui ajoute des plaques et peut tourner les pièces ; images importées pour être vectorisées listées sous les calques, pour les masquer, les retrouver ou les retirer |
| **Modeler** | Composants 3D, reliefs importés, cliparts, sculpture, estampage, balayage à deux rails, extrusion et tissage, copie du modèle visible, contour d'un composant, découpe à l'intérieur ou à l'extérieur de formes, échelle Z du modèle |
| **Usiner** | Contour, poche, perçage, gravure, gravure en V, ébauche et finition 3D, prisme, texture, moulure, cannelure, chanfrein |
| **Préparer** | Rampes, entrées et sorties, attaches, ordre de coupe, fusion de parcours, modèles de parcours réutilisables, poche à deux outils qui vide ce que le grand ne peut pas atteindre, **vidage adaptatif** (l'outil ne mord jamais plus que sa passe), anneaux de poche espacés également jusqu'au milieu, groupes optimisés qui choisissent ensemble l'ordre des coupes et le départ de chacune, contours traversants qui finissent là où il reste le plus de matière pour tenir la pièce, ralentissement dans les coins serrés |
| **Calculer** | Un calcul dans n'importe quel champ (`W/2`, `T-0.1`…), et des **variables du document** (`{epaisseur}`) : les profondeurs des parcours les suivent quand elles changent |
| **Vérifier** | Aperçu 3D de la coupe (rapides, plongées et remontées de couleurs différentes), estimation du temps, **vérification avant coupe** (vitesses à 0, outil trop court, rapides dans la matière, attaches trop fines, pièces si proches que la bande entre leurs coupes est mince ou disparue, attaches suggérées pour les pièces que peu de matière tiendrait…), fiche de travail |
| **Reprendre** | Après un arrêt, un fichier qui repart d'un passage choisi d'un parcours |
| **Écrire** | G-code générique, GRBL, Mach3, PlanetCNC, et vos post-processeurs `.pp` |
| **Échanger** | Lit les projets `.crv3d` et les fichiers G-code d'autres logiciels, importe SVG, DXF, PDF, Illustrator (.ai), EPS, STL, images et circuits imprimés (perçages Excellon : un calque par taille de foret ; Gerber : le cuivre en contours, le bord de la carte en lignes), exporte SVG, EPS, AI, PDF, STL, les pièces découpées en solides STEP ou en document SolidCraft modifiable (paramètres d'épaisseur et de profondeur, esquisses aux vrais arcs), imprime via un PDF (format du papier, taille réelle sur plusieurs pages ou réduit à une page) |

Le détail de ce qui manque est à la fin de cette page.

## En images

<table>
<tr>
<td width="50%"><img src="docs/poignees.png" alt="Une forme sélectionnée, avec ses poignées de taille et de rotation"><br><b>Poignées</b> : un clic sur la sélection les affiche. <kbd>Alt</kbd> tourne par pas de 15°, <kbd>Maj</kbd> agrandit depuis le centre.</td>
<td width="50%"><img src="docs/pieces.png" alt="Une pièce et sa liste dans l'onglet Couches"><br><b>Pièces</b> : nommées, listées, et enregistrables seules dans leur propre fichier machine.</td>
</tr>
<tr>
<td><img src="docs/preferences.png" alt="La fenêtre des préférences, avec la langue et les raccourcis"><br><b>Préférences</b> : anglais ou français, et toutes les touches modifiables.</td>
<td><img src="docs/fiche-de-travail.png" alt="Une fiche de travail avec le dessin et le réglage de la matière"><br><b>Fiche de travail</b> : le dessin, le réglage de la matière et chaque parcours, sur une seule page.</td>
</tr>
</table>

## Installer

### Linux

```sh
chmod +x Burin-*-x86_64.AppImage
./Burin-*-x86_64.AppImage
```

Ensuite, `Aide > Ajouter au menu des applications` place Burin dans le menu de votre bureau et lui
fait ouvrir les fichiers `.burin`. Un projet peut aussi être donné en argument, ou glissé sur la fenêtre.

Ou installez le paquet de votre système, qui met Burin dans le menu et se met à jour comme le reste :

```sh
sudo apt install ./Burin-*-amd64.deb       # Debian, Ubuntu, Mint
sudo dnf install ./Burin-*-x86_64.rpm      # Fedora (zypper install sur openSUSE)
```

### Mises à jour

Si vous l'autorisez, Burin cherche une nouvelle version à son démarrage. Le programme Windows et
l'AppImage proposent alors `Mettre à jour vers Burin …` sur la page d'accueil : la nouvelle version est
téléchargée, vérifiée avec la signature du projet (un fichier qui ne correspond pas est jeté), et mise en
place pour le prochain démarrage. Les outils de mise à jour d'AppImage (AppImageUpdate, Gear Lever…)
peuvent aussi mettre l'AppImage à jour. Les paquets `.deb` et `.rpm` montrent un lien vers la nouvelle
version à la place ; la version Mac aussi, pour l'instant.

### Mac (Apple Silicon)

Décompressez `Burin-*-macos-arm64.zip` et glissez `Burin.app` dans Applications. Il n'est pas signé par
Apple : la première fois, faites un clic droit dessus puis `Ouvrir` (ou lancez
`xattr -cr /Applications/Burin.app`). Il est fabriqué sur les Mac de GitHub et n'a pas encore été essayé
sur un vrai Mac.

### Avec Nix

Le dépôt est un flake :

```sh
nix run github:mornepousse/burin          # le lancer
nix profile install github:mornepousse/burin   # l'installer, avec son entrée de menu
nix develop                                # un shell avec Rust et les bibliothèques, dans le dépôt
```

Sur NixOS : `inputs.burin.url = "github:mornepousse/burin";` puis `inputs.burin.packages.${system}.default`
dans `environment.systemPackages`.

### Windows

Lancez `Burin-*-windows-x86_64-setup.exe` : il installe Burin pour vous seul (sans droits
administrateur), dans le menu Démarrer, ouvrant les fichiers `.burin`, et se désinstalle depuis la liste
des programmes de Windows. Ou lancez `Burin-*-windows-x86_64.exe` tel quel, sans rien installer. Aucun
des deux n'est signé pour Windows : il peut demander une confirmation (`Informations complémentaires >
Exécuter quand même`). Il n'a été essayé que sous Wine et sur un PC Windows 11.

### Depuis le code

Il faut [Rust](https://rustup.rs).

```sh
cargo run --release     # compiler et lancer Burin
cargo test --release    # tous les tests
```

Les tests n'ouvrent aucune fenêtre, même ceux qui cliquent dans l'interface.
Parmi eux, `crates/burin-cam/tests/reference/` écrit les fichiers machine de travaux inventés et les compare octet
par octet à ceux gardés dans `golden/`, à côté : un changement qui modifie le G-code se voit aussitôt.

`release/build.sh` fabrique l'AppImage, le `.exe` et son installateur, le `.deb` et le `.rpm` dans
`dist/`. Il ne demande que Nix. `release/sign.sh` les signe ensuite avec la clé du projet. `release/site.sh` fabrique le site web dans `dist-site/`.

### Dans un navigateur

La version web est en ligne sur [burin.cc/app](https://burin.cc/app/).
`release/web.sh` la fabrique dans `dist-web/` : une page et ses fichiers, à déposer tels quels
sur n'importe quel hébergement de pages (GitHub Pages, par exemple). Rien n'est installé et rien ne part de
l'ordinateur : tout se calcule dans la page.

Ce qui change par rapport au programme :

- **Ouvrir** passe par le sélecteur de fichiers du navigateur, ou en déposant le fichier sur la page.
- **Enregistrer** télécharge le fichier : projet, fichier machine, fiche de travail, image.
- Pas de copie automatique du travail non enregistré, ni de sauvegardes de projet, ni de rapports de
  plantage : un navigateur ne laisse pas une page écrire sur le disque. Enregistrez souvent.
- Les parcours se calculent à côté de la page et l'image 3D se fait petit à petit : la page continue de
  répondre, avec sa barre de progression et un bouton Arrêter qui marche. C'est encore plus lent que le programme.
- **Envoyer un retour** marche aussi, par burin.cc, sans compte.
- Les réglages (langue, raccourcis, vue 3D) sont gardés par le navigateur pour ce site. Au premier
  passage, la langue suit celle du navigateur.
- **Imprimer** télécharge le PDF, à imprimer depuis le lecteur de PDF.

## Si quelque chose ne va pas

Votre travail non enregistré est copié toutes les deux minutes et vous est proposé au lancement suivant
si Burin s'est mal fermé.

| Dans le menu Aide | |
|---|---|
| **Sommaire de l'aide** | Neuf courtes pages sur chaque partie du programme, sans connexion |
| **Envoyer un retour** | Un problème, une idée ou une question |
| **Rapports de plantage** | Ce que Burin a noté quand il s'est arrêté |
| **Détails pour l'assistance** | La version, le système, la carte graphique et le dernier démarrage, à copier |

**Burin n'envoie rien tout seul.** Les rapports restent sur votre ordinateur. Si vous choisissez de
signaler un problème, le formulaire montre exactement ce qui partirait ; ce texte ne part vers l'auteur
que lorsque vous appuyez sur Envoyer, par un petit relais sur burin.cc qui le transmet par e-mail. Un
brouillon sur la page GitHub du projet, ou copier le texte, sont les autres moyens. Votre travail, ses
noms de fichiers et le nom de votre dossier personnel n'y figurent jamais.

Sur sa page d'accueil, Burin demande une fois s'il doit chercher une nouvelle version à chaque démarrage
(réglable aussi dans les Préférences). Seulement si vous dites oui, il demande à GitHub le numéro de la
dernière version du projet, et affiche un lien quand une plus récente est sortie. Rien sur vous ni sur votre
travail n'est envoyé.

<img src="docs/retour.png" alt="La fenêtre pour envoyer un retour" width="640">

## Ce qui manque encore

- **Essais réels :** seuls quelques travaux (contours et poche) ont été usinés sur une vraie machine pour l'instant. Vérifiez chaque fichier avant d'usiner.
- **Menus :** une trentaine d'entrées restent grisées, surtout des outils de modélisation 3D et des vues
  (multi-faces, enroulée, vue colorée).
- **Calculs :** les parcours ne sont pas toujours identiques à ceux enregistrés dans les projets `.crv3d`, notamment l'ordre de coupe et les
  poches, qui lèvent l'outil plus souvent.

## Le dépôt

| | |
|---|---|
| `src/` | Le programme et son interface, en Rust avec [egui](https://github.com/emilk/egui) |
| `crates/` | Ce dont le programme est fait, chaque partie avec ses tests : `burin-base`, `burin-geometry` (formes), `burin-model3d` (3D), `burin-cam` (parcours), `burin-files` (fichiers d'autres logiciels) et `burin-project` |
| `lang/` | Les textes de l'interface dans chaque langue : [comment en corriger une ou en ajouter une](lang/README.fr.md), sans programmer |
| `testdata/` | Un projet inventé par version publiée, ouvert par un test |
| `assets/` | Les post-processeurs et les polices fournis avec Burin |
| `release/` | Le logo et les scripts qui fabriquent les programmes, la version web et le site |
| `site/` | La page du site web |
| `relay/` | Le petit relais qui transmet les signalements par e-mail |
| `docs/` | Les images de cette page |

[ARCHITECTURE.md](ARCHITECTURE.md) explique comment le code est organisé, et [CLAUDE.md](CLAUDE.md)
donne les règles pour le modifier (les deux en anglais).

Aucun fichier de travail réel n'est inclus : `.gitignore` écarte les projets et les fichiers machine.

## Licence

Burin est un logiciel libre, sous [licence publique générale GNU, version 3 ou ultérieure](LICENSE)
(GPL-3.0-or-later). Vous pouvez l'utiliser, l'étudier, le partager et le modifier ; si vous partagez une
version modifiée, vous en partagez le code sous la même licence. La liste des bibliothèques utilisées et
de leurs licences accompagne chaque version, dans `THIRD-PARTY.txt`.
