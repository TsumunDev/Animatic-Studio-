# Handoff Geonexis · 0.7.1

[Accueil](../README.md) · [Rapport et commandes 0.7.1](export-071.md) · [Feuille de route](feuille-de-route-java.md) · [Parité MiEx](parite-miex.md)

## Current handoff · 0.7.1 Rivage

The active Windows build is `releases/0.7.1-rivage/`. Launch `Lancer-Geonexis.cmd`. Orbit and older installations remain separate. Use `bench071e/entire.blend` for **Explorer de près…**, `bench071e/shore.blend` for the animated water and biome check, and `bench071e/packed.blend` for the 256² recovery check. Test files and the client stay local. See the [Rivage report](export-071.md), [Java P2 scope](feuille-de-route-java.md) and [MiEx adapter](parite-miex.md#rivage-import-contract).

The default path keeps the Orbit buffers. The optional profile travels through `Appearance`, the native editor, presets and region requests into the compact Rust command. GX1 is static, GX2 carries a colour and fluid table, GX3 carries settings only. Rust emits colour-bearing batches C and D. The Blender bridge uses a corner attribute and native animation curves. Rebuild the desktop app after changing its embedded navigation operator.

A close orbit activates 16,154,345 of 28,222,698 quads on the six-region map and measured 15.95 FPS in the median. No omissions were detected during the five measured close orbits. The four-stop travel check completed with a 3.77 s worst transition. The full panorama reached 9.02 FPS. Future work should target cache residency between distant views, full panorama performance under the RAM guard and verification of advanced appearances in Material Preview. Keep the 30 FPS target open. Compare with the same-session control as well as archived results. Never compare a filtered scene with the unfiltered reference as a speedup.

Run `benchmarks/compact_buffers.py` for unchanged batches and `compact_surface.py` after changing the batching strategy. Run `benchmarks/check_appearance.py` on the two static-world selections with the same animated options. The proof covers stored corner colours and actual time-varying offsets. Pixel parity with the Java client, arbitrary pack shaders, per-block motion and complex waterlogged shapes remain open.

## Archive · 0.7.1 Orbit

La distribution Windows active est `releases/0.7.1-orbit/`. Utiliser **Explorer de près…** sur `bench071d/entire.blend` pour naviguer, ou **Ouvrir toute la carte par zones…** pour comparer les 96 secteurs actifs. Le fichier 1 024² est `bench071d/pair.blend`. Garder les anciennes distributions intactes. Voir le [guide des commandes](utilisation.md#export-071).

Banc Windows 11 / Blender 5.3.1. Sur le même fichier 1 536 × 1 024, comparer `follow` à `progressive-close` pour le cadre proche et `progressive` pour le panorama. Médianes respectives de 18,51, 9,07 et 12,11 images/s. Le trajet `travel` retrouve 57 secteurs au retour et le premier plan à la sauvegarde sur copie. Le saut le plus lent prend 2,99 s. Sur 1 024², le panorama est à 19,26 images/s pour 5,44 Gio, contre 20,01 et 5,46 sur le témoin adaptatif remesuré. La cible historique de 21,15 reste ouverte. Les mesures de la série 512² sont des passages uniques. [Protocole, écarts et suite](export-071.md).

Sur les six régions, `compact_surface.py` donne 96 secteurs et 47 440 392 surfaces sans écart entre le témoin Orbit avec pots et le regroupement final. Sur 512², 8 138 893 surfaces correspondent au témoin adaptatif. Le lot sur deux cadres superposés produit deux fichiers et les 2 388 857 surfaces du 256² correspondent avec et sans partitionnement. Après annulation, 5 secteurs sur 16 sont réutilisés et le contrôle de surface à neuf passe. Avec une autre origine, aucun secteur réutilisé. Aucun essai de saturation du disque ou de coupure électrique. La prochaine passe doit cibler le coût de réactivation après translation, les pics sur les petites cartes graphiques et la fidélité des pots orientés avec pack.

Les boîtes par secteur sont calculées dans `Builder.extent`, y compris les prototypes. Contrôler leur portée dans `benchmarks/compact_validate.py`. L’opérateur de vue mesure le champ, prépare une orbite et rétablit l’état au retour à l’édition. Le lanceur est compilé avec le script. Reconstruire le frontal après toute retouche. Les palettes locales, le regroupement Blender après réalisation et les lots Rust de 700 000 entrées n’ont pas apporté de gain stable. Conserver les valeurs de référence du rapport pour les prochains essais. Sur le grand cadre, vérifier les motifs des pots en plus du décompte des faces.

Le journal gx2 de `checkpoint.rs` et `replay.rs` remplace la reprise de visibilité. Conserver le contrôle d’annulation, de changement d’origine et de comparaison à neuf. Les lots de régions passent par `native/src/studio/regions.rs`, la coupe spatiale optionnelle par `rays.rs` et les pots par `world/pots.rs` et `special/pot.rs`. La pile de packs et le monde se choisissent au lancement du lot. Ne pas redistribuer les ressources de test.

## Archive de la série adaptative

La distribution Windows reconstruite est `releases/0.7.1-adaptive/`. Le lanceur de cette série la sélectionnait. Les paquets Cargo conservent leurs numéros internes et les distributions précédentes restent séparées. Aucun monde, JAR, asset ou binaire à versionner. Toujours donner à MiEx une copie jetable du monde.

Pour essayer directement le 1 024², utiliser **Ouvrir toute la carte par zones…** avec le fichier local `bench071c/wide.blend` du répertoire d’essais Geonexis. Pour les six régions, `bench071c/tuned.blend`. Les fichiers s’ouvrent directement sur quatre secteurs. Le lanceur attend plusieurs dessins et interroge la RAM libre avant chaque ajout sous Windows. Il peut interrompre les ajouts pour préserver une marge prévisionnelle de 3 Gio. Les zones restent actives au rendu. **Échap** arrête la progression. [Recette et limites](utilisation.md#export-071).

Le moteur regroupe les faces compatibles après résolution des variantes. Les prototypes de petits rectangles contiennent les UV répétées. Dans Blender, garder le retrait de gx_model après la sélection et les normales planes sur chaque maillage. La première variante avait des taches noires sur les feuilles malgré un contrôle de surface vert. Rejouer le cadrage de canopée du rapport à chaque modification des normales.

Sur Windows, les deux suites Rust ont passé fmt, check, clippy, test et build release. La fenêtre eframe a dessiné l’Overworld de 4 096 chunks et real_compact a vérifié la publication, l’annulation et les blocs séparés. Le premier essai local de liaison avec LLVM et link-self-contained forcé plantait avant les tests. La chaîne fonctionnelle est Rust stable x86_64-pc-windows-gnu avec l’éditeur fourni par Rust, dlltool de cette chaîne et as.exe local, sans gcc externe sur le PATH. Utiliser des dossiers de sortie neufs. Le script de construction retente brièvement le renommage en cas de verrou Windows.

Les [mesures de navigation](export-071.md) sous Windows 11 et Blender 5.3.1 donnent 11,51 images/s en médiane sur trois ouvertures du 1 536 × 1 024 avec les 24 zones visibles. Le témoin Navigation relancé donne 6,87 images/s. Le pic RAM médian descend à 8,35 Gio mais la mémoire dédiée reste presque pleine. Le fichier atteint 176,4 Mo. Le 1 024² donne 20,31 images/s contre 21,15 précédemment et consomme 5,37 Gio de RAM échantillonnée contre 6,23. La vue rapprochée du 1 536 × 1 024 atteint 8,98 images/s contre 8,87 sur le témoin en gardant les 24 zones actives. La fluidité générale reste à améliorer. Le contrôle exhaustif par lots sur le fichier adaptatif et le témoin Navigation a retrouvé les 47 439 741 surfaces sur 96 secteurs à la précision de 10⁻⁴. Les références 0.7.0 et MiEx sont celles des séries précédentes.

Pour la fusion, suivre `Palette.model`, `Face::repeat_axes`, `rectangles` et `Bundles::emit`. Les directions de répétition UV sont indépendantes de l’occlusion. Les 152 132 surfaces du cas avec exception `minecraft:block/stone` concordent entre fusion complète, exemption et fusion désactivée. Le lecteur [des paramètres MiEx](../native/src/presets/fusion.rs) adapte `runOptimiser` et `runFaceOptimiser` à la fusion compacte uniquement. Le contrôle [des tests courants](../benchmarks/qa-0.7.1/adaptive/tests.txt) complète celui de la série précédente.

La [qualification de la première reprise](../benchmarks/qa-0.7.1/navigation/tests.txt) inclut une annulation, un essai d’origine différente et la reprise de 5 secteurs sur 16 avec comparaison à neuf. Le journal réutilise la visibilité seule. Choix d’une région MiEx parmi plusieurs et lecture du conteneur `settings` couverts par les tests Rust. Le parcours de clics, Échap en cours de chargement, l’interruption brutale et le comportement avec d’autres pilotes restent à qualifier.

Pour la suite, isoler d’abord le coût des familles dans les 24 zones avec un autre terrain et un pack. Mesurer les appels de dessin et les pics lors du passage en aperçu de matériaux. Calibrer les estimations de coût par zone sur une autre machine et compléter le suivi de la mémoire GPU partagée. Les 159 faces de substitution de `minecraft:decorated_pot` ont été traitées dans Orbit. Voir les [écarts MiEx à reprendre](parite-miex.md) et les priorités J07, J13, J14, J18, J23, J29 et J35.

## Repères du code

| Besoin | Parcours à suivre |
|---|---|
| Export et paramètres | [Interface](../native/src/studio/ui.rs) → [requête](../native/src/studio/export.rs) → [lancement](../native/src/backend.rs) → [résultat](../native/src/studio/jobs.rs). Vérifier [les préréglages](../native/src/presets.rs) et [l’annulation](../native/src/compact.rs). |
| Grille Rust | [Lecture](../src/blocks/compact/reader.rs), [sections](../src/blocks/compact/section.rs), [voisins et exclusions](../src/blocks/compact/grid.rs). Respecter l’ordre des chunks et les bits d’exclusion. |
| Coût de la géométrie | [Batch et prototypes](../src/blocks/compact.rs), [rectangles](../src/blocks/compact/geometry.rs), [palette](../studio/compact_palette.py), [instancer et zones](../studio/blender_compact.py). Le nœud de réalisation matérialise les copies à l’évaluation de chaque secteur visible. |
| Apparence | [États Java](../studio/assets.py), [matériaux](../studio/blender_textured.py), [modèles statiques](../src/special.rs). Les packs explicites priment. Les liquides restent unitaires et la pose assise de la statue de golem est approximative. |
| Carte 2D | [Terrain](../src/terrain/atlas.rs), [cache des vues](../native/src/map/frames.rs), [relief](../native/src/map/relief.rs). Mesurer les déplacements séparément de la scène Blender. |

Le calcul de coût se trouve dans [estimate.rs](../native/src/estimate.rs). La limite de sélection est commune au moteur, au dialogue et à la progression. Les mesures d’une machine ne sont pas un budget garanti. Vérifier également les filtres et les packs. Le [profil](../native/src/navigation.rs), les [combinaisons de faces](../src/blocks/compact/bundles.rs), le [journal Rust](../src/blocks/compact/checkpoint.rs) et les [régions MiEx](../native/src/presets/regions.rs) sont distincts.

## Témoins historiques 0.7.0 à conserver

Même copie fermée d’Overworld Java 26.3, client correspondant, Y −64…319, secteurs de deux chunks de côté, préréglage brut. Les fichiers ci-dessous sont locaux et non distribués. Les paramètres et les résultats condensés sont dans [qa-0.7.0](../benchmarks/qa-0.7.0/).

| Cas | Bornes en chunks et origine XYZ | Résultat et limite |
|---|---|---|
| `gx70dense.blend` | X 128…159, Z −48…−17, origine (2303,185,−512) | 41 304 089 octets, 18,44 s, 12,77 images/s en vue entière. Les 8 138 893 surfaces unitaires concordent avec le témoin Geonexis sans optimisation. |
| `Geonexis-Java-1024-Zones.blend` | X 128…191, Z −64…−1, origine (2559,185,−512) | 151 445 767 octets, 67,97 s, 348 images intégrées. Premier dessin en 14,90 s et 35,95 images/s avec **64 secteurs visibles sur 1 024**. |
| Surcharge de pack | X 135…136, Z −33…−32, origine (2160,0,−528) | 74 313 surfaces comparées sans écart. Vérifier les herbes inclinées, les UV et la priorité de la surcharge. |
| Blocs individuels | X 145…147, Z −42…−40, origine (2344,64,−648) | Six objets séparés. Les 114 343 faces reconstruites concordent avec le mode direct. |

Sur le grand cas, les indices de premier plan vont de 12 à 19 sur les deux axes. Les seize zones de fond restent activées au rendu. La première tentative d’affichage de toute la scène a dépassé 9 200 Mio sur la variante précédant le découpage en zones. Cette valeur est le seuil d’arrêt du banc. Le pic final, la VRAM et la fluidité de la scène entière restent inconnus. La vérification des 26 863 119 faces évaluées par lots ne vaut pas comparaison exhaustive des surfaces sur 1 024². Voir la [nouvelle comparaison MiEx](export-071.md) pour les deux tailles.
