# Animatic Studio 0.7.0 · grandes cartes Minecraft Java

[Accueil](../README.md) · [Feuille de route](feuille-de-route-java.md) · [Parité MiEx](parite-miex.md) · [Relevés du banc](../benchmarks/qa-0.7.0/)

## Ouvrir la carte de référence

Ces fichiers de mesure restent sur la machine de test. Pour créer tes propres scènes depuis les sources, passe à la section suivante.

1. Lance [Animatic Studio pour Windows](../README.md). Dans **Ouvrir un .blend…**, choisis `Geonexis-Java-1024-Zones.blend`. Le fichier contient les images, les prototypes et 1 024 collections de secteurs. Aucune dépendance à un dossier de secteurs. La 0.6.5 et la 0.6.9 restent installées sur le poste de référence.
2. La vue démarre sur **Animatic Studio Foreground**, les 64 secteurs centraux. Dans l’Outliner, déplie **Animatic Studio Background** et active l’icône d’écran de la zone X/Z voulue. Les 16 zones portent les coordonnées Minecraft en blocs. Chaque zone contient au plus 8 × 8 secteurs. Les secteurs déjà au premier plan ne sont pas dupliqués. Survole la vue 3D et appuie sur **Début** pour recadrer les objets visibles. Masque les zones inutiles avec leur écran. Le filtrage de la colonne écran dépend des préférences si Blender ignore l’interface enregistrée.
3. L’écran agit sur la vue. Toutes les zones restent activées pour le rendu. Le fichier livré utilise le préréglage brut. Prévois le coût de la scène complète au rendu. **Solide / Texture** sert à naviguer. Vérifie les transparences en **Aperçu matériau**. Pour une zone plus petite entièrement affichée, le fichier de comparaison est `gx70dense.blend`.

## Exporter une autre sélection

Choisis **Monde…**, la dimension, le JAR client correspondant et les packs. Dans **Bornes…**, les coordonnées X/Z sont en chunks inclusifs. La découpe Y est en blocs. Laisse-la désactivée pour conserver toute la hauteur du monde. Vérifie les filtres et les exclusions voulus avant de lancer l’export.

- **Blender (.blend) → Textures Minecraft**. Le mode compact, les modèles répétés et **Partager les faces isolées** sont actifs au départ. Désactiver le partage revient aux seules instances de modèles. Désactiver les instances produit des maillages directs par secteur. Ces réglages ne changent pas la précision des UV.
- **N’afficher que le premier plan à l’ouverture** est désactivé au départ. Pour une grande carte, utilise **Éditer FG**, clique sur les secteurs à montrer, puis coche cette option. Il faut au moins un secteur marqué contenant de la géométrie. Le clic avec Ctrl exclut un secteur de l’export, il ne sert pas au marquage. Le cadrage du premier plan ne modifie pas la caméra de rendu. Les préréglages natifs enregistrent les options et les cases.
- Coche **Ouvrir Blender après l’export** si souhaité. **Exporter…** demande un nom neuf, hors des sauvegardes. La barre du bas affiche la lecture, les secteurs terminés puis l’enregistrement. **Annuler** demande l’arrêt au prochain point de contrôle. La lecture initiale et l’écriture temporaire peuvent prendre plusieurs secondes. Après publication, la scène est conservée. Le flux compact ne reprend pas au dernier secteur. Le parcours classique par secteurs reste disponible pour la reprise.

## Mesures Windows

Windows 11, Ryzen 5 7535HS, 31,32 Gio, Blender 5.3.1, copie fermée de l’Overworld Java 26.3. Secteurs de 2 × 2 chunks. Hauteur intégrale −64…319. Aucune coupe de grottes, exclusion, entité, animation ou réduction de détail. Les deux modes Animatic Studio utilisent le client 26.3 et les mêmes règles de visibilité sur 512². Le témoin MiEx est celui du [banc précédent](export-069.md), commit `631e9fc2fde8c749bf59d4c3495492e62a83ef6c`, base 26.3 et BlenderEEVEE. Il passe par USD et l’extension Blender. Sa recompression est hors chronométrage. La colonne 1 024² porte sur quatre fois la surface.

| Mesure | Animatic Studio 0.6.9 512² | Animatic Studio 0.7.0 512² | MiEx 512² | Animatic Studio 0.7.0 1 024² |
|---|---:|---:|---:|---:|
| Export complet | 32,86 s | 18,44 s | 169,06 + 79,55 s | 67,97 s |
| Fichier compressé | 119 883 920 o | 41 304 089 o | 165 788 773 o | 151 445 767 o |
| Pic Rust échantillonné | 169,6 Mio | 57,7 Mio | — | 231,6 Mio |
| Pic Blender pendant la création | 1,52 Gio | 1,70 Gio | 3,38 Gio | 1,76 Gio |
| Faces stockées | 3 538 984 | 885 831 | 5 122 735 | 3 151 196 |
| Faces évaluées Animatic Studio | 6 821 094 | 6 821 094 | — | 26 863 119 |
| Premier dessin | 15,13 s | 12,32 s | 28,82 s | 14,90 s |
| Vue au démarrage | entière | entière | entière | 64 secteurs sur 1 024 |
| Images/s | 11,50 | 12,77 | 7,08 | 35,95 |
| Médiane / p95 | 88,05 / 92,96 ms | 78,95 / 86,00 ms | 144,63 / 153,57 ms | 28,05 / 31,71 ms |
| Pic Blender dans la vue | 3,27 Gio | 3,44 Gio | 5,63 Gio | 2,45 Gio |

Les bornes en blocs sont X 2048…2559 et Z −768…−257 sur 512², X 2048…3071 et Z −1024…−1 sur 1 024². L’origine du premier fichier est (2303,185,−512), celle du second (2559,185,−512).

Sur 512², la taille baisse de 65,5 % et la durée observée de 43,9 % comparées à la 0.6.9. Les pics Blender augmentent malgré la réduction du stockage et de la mémoire Rust. Sur 1 024², le moteur 0.6.9 a refusé la grille au-delà de 384 Mio. Une première version 0.7.0 avec un seul interrupteur d’arrière-plan a pris 49,00 s et 45,68 images/s au premier plan. La vue complète de ce premier fichier a dépassé la limite de sécurité de 9 200 Mio du banc. Le processus d’essai a été arrêté, sans mesure de fluidité complète. Le fichier livré subdivise cet arrière-plan en seize zones. La scène reste à pleine définition.

Chaque colonne rapporte un passage, cache non purgé. D’autres travaux pouvaient tourner sur la machine. Les écarts ne permettent pas d’attribuer un coût précis au zonage. Le pic Rust est un échantillonnage des processus moteur lancés pendant le banc, toutes les 90 ms environ. Les pics Blender utilisent le maximum résident Windows relevé durant le processus. Ils ne s’additionnent pas. La VRAM n’est pas mesurée. La vue tourne en Solide / Texture, 1 048 × 683, 35 dessins et 30 intervalles. MiEx et Animatic Studio n’ont pas les mêmes matériaux, biomes, fluides ou occlusions. Aucune conclusion de vitesse à rendu égal, aucun passage MiEx sur 1 024².

## Contrôles de détail et fonctionnement

- La [lecture Anvil](../src/blocks/compact/reader.rs) utilise jusqu’à quatre fils, une région ouverte par lecteur et une remise synchrone en ordre déterministe. Une [section de 16³](../src/blocks/compact/section.rs) utilise une valeur unique, des indices sur 4 ou 8 bits ou ses valeurs sur 16 bits. L’accès aux voisins et les bits d’exclusion sont conservés. Les 66 582 sections occupent 169 618 350 octets de grille comptabilisée, hors structures de recherche et allocations annexes.
- [Le maillage Rust](../src/blocks/compact.rs) essaie d’abord les rectangles. Les faces restantes sont indexées par état, variante et rang de face. Un prototype est créé à partir de 16 occurrences d’une face ou de 8 occurrences d’un modèle par lot. Les objets isolés explicitement restent indépendants. Les plafonds sont 4 096 chunks, 384 Mio de grille, 262 144 sections, 2 048 prototypes, 8 192 objets individuels, 48 millions de faces avant fusion, 10 millions stockées, 16 millions de positions avec partage de faces, 4 millions sinon. Au plafond de prototypes les nouvelles formes restent en maillage direct. Un dépassement de budget bloquant interrompt la production. Aucune nouvelle dépendance.
- [Contrôle des surfaces](../benchmarks/compact_surface.py) dans Blender sur le témoin sans optimisation 512² et sur quatre chunks du pack GXOverride. Après reconstruction des faces unitaires, aucun écart sur 8 138 893 et 74 313 faces respectivement. La comparaison conserve les doublons, les coins ordonnés, XYZ et UV au dix-millième, la teinte et l’empreinte des images intégrées. Elle ne juge pas les choix d’occlusion communs aux deux exports.
- [Réouverture de la carte entière](../benchmarks/compact_validate.py). Les 16 zones sont masquées dans la vue et actives au rendu. Les 1 024 secteurs ont été évalués par lots de 64 dans une session de contrôle sans réenregistrement. Vérifications des indices, UV finies, compte des quads, matériaux, 348 images embarquées, absence de bibliothèque externe et origine (2559,185,−512). 4 613 647 quads économisés par fusion et 14 010 272 positions d’instances. Aucune comparaison face à face exhaustive sur 1 024².
- La statue de golem en cuivre oxydé assise utilisait quatre faces de secours. [Le modèle Rust](../src/special.rs) fournit maintenant une approximation statique à onze volumes et utilise la texture du client si le pack ne fournit pas de géométrie. Aucun matériau de texture manquante après réouverture. Les autres poses, le contrôle visuel des UV de cette statue, les fluides à hauteur variable, les superpositions d’eau des blocs immergés, les teintes de biomes et les animations restent à travailler. Les alertes de cubes de substitution pour les fluides sont conservées.
- Le test natif réel compare le flux compact avec le maillage direct, le refus d’écrasement et six objets individuels sur neuf chunks. Il demande l’annulation après le premier signal de progression sur 256 chunks. Un premier essai de test attendait seulement quatre secondes, moins que le démarrage de Blender, et n’avait pas envoyé la demande. Le test attend désormais le signal effectif avec un délai limite de 90 secondes. Le dossier temporaire de suivi est propre à chaque tâche. La [publication](../studio/pipeline.py) refuse tout fichier déjà présent.

## Reproduire les mesures

Ces commandes de développement ne sont pas nécessaires pour ouvrir les scènes. Depuis Animatic Studio, fournir dans PowerShell les chemins locaux de Blender 5.3.1, du JAR 26.3, de la copie fermée du monde et d’un dossier de sortie distinct. Le banc démarre le chronomètre avant Blender et le termine à sa fermeture.

```powershell
$engine = "releases/0.7.0/bin/geonexis-studio.exe"
$bridge = "releases/0.7.0/studio/blender_compact.py"
$base = @("-b","--factory-startup","--disable-autoexec","--offline-mode","--python-exit-code","1","--python",$bridge,"--",$world)
$flags = @("--geonexis",$engine,"--assets",$jar,"--side","2","--scene-preset","raw","--y-range=-64,319","--dense")
$fg = foreach ($x in 12..19) { foreach ($z in 12..19) { "--foreground"; $x; $z } }
& $blender @base "$out/512.blend" 128 -48 159 -17 @flags --origin 2303 185 -512
& $blender @base "$out/1024.blend" 128 -64 191 -1 @flags --origin 2559 185 -512 --focus @fg
& $blender @base "$out/herbes.blend" 135 -33 136 -32 --geonexis $engine --assets $jar --origin 2160 0 -528 --pack $pack --scene-preset isometric --dense
& $blender -b --factory-startup --disable-autoexec --offline-mode "$out/1024.blend" --python-exit-code 1 --python benchmarks/compact_validate.py
& $blender -b --factory-startup --disable-autoexec --offline-mode --python-exit-code 1 --python benchmarks/compact_surface.py -- $reference512 "$out/512.blend"
$start = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()/1000
& $blender --factory-startup --disable-autoexec --offline-mode -p 25 25 1280 800 "$out/1024.blend" --python-exit-code 1 --python benchmarks/viewport.py -- "$out/1024.viewport.json" $start
```

Le témoin Animatic Studio utilise les mêmes bornes, le même JAR et la même origine avec `--expanded` à la place de `--dense`. Pour MiEx, les [commandes et réglages antérieurs](../benchmarks/qa-0.6.9/) font foi. Le banc de la vue ne doit être lancé que dans un processus de test dédié. L’option de test `--all-tiles` peut dépasser la mémoire disponible.

Les deux projets Rust ont passé `cargo fmt`, `cargo check --locked --release`, `cargo test --locked --release`, `cargo clippy --locked --release --all-targets -- -D warnings` et `cargo build --locked --release` à la racine puis avec le manifeste natif. Le test externe `real_compact` utilise les variables définies dans [son scénario](../native/src/compact.rs). Les suites Python utilisent `python -B -m unittest discover -s studio` puis `-s studio/tests` avec le moteur, Blender et le JAR locaux. Le test de sortie de dossier par lien symbolique est ignoré sur ce Windows faute de prise en charge disponible. Les [résultats ciblés](../benchmarks/qa-0.7.0/tests.txt) distinguent les tests ignorés des tests exécutés.