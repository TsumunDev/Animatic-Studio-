# Handoff Geonexis · reprise après 0.7.0

[Accueil](../README.md) · [Prochaines versions et backlog Java](feuille-de-route-java.md) · [Matrice MiEx](parite-miex.md) · [Mesures](export-070.md)

## Décision de reprise

**Commencer par la mémoire de la vue Blender et l’estimation avant export.** La 0.7.0 sait créer une scène autonome de 4 096 chunks. Son coût principal à l’ouverture vient de la géométrie évaluée par Blender. Mesurer ce coût avec le même cadrage et la même couverture avant de modifier les seuils d’instanciation. Conserver la pleine hauteur, les coordonnées absolues, les UV et les filtres choisis. Aucun changement de qualité implicite.

La cible produit est Minecraft Java, interface et calcul en Rust, pont Blender limité aux opérations qui le nécessitent. Les résultats Bedrock et Hytale de l’audit restent documentaires. Le dernier témoin MiEx est [631e9fc2](https://github.com/BramStoutProductions/MiEx/tree/631e9fc2fde8c749bf59d4c3495492e62a83ef6c). Le dépôt Geonexis ne contient ni ses sources ni ses ressources. Utiliser une copie jetable du monde pour MiEx, qui peut écrire dans la sauvegarde.

## Ce qui fonctionne

| Parcours | État observé sur Windows |
|---|---|
| Fenêtre Rust | [Lanceur](../Lancer-Geonexis.cmd) en 0.7.0, fenêtre dessinée sur 4 096 chunks. Les versions locales 0.6.5 et 0.6.9 restent indépendantes. |
| Carte | Cache par dimension, affinage au zoom, relief, biomes, altitude, TP et sélection par chunks. La qualité de l’aperçu ne détermine pas celle du maillage. |
| Export compact | Lecture ordonnée avec jusqu’à quatre fils, sections compressées, fusion UV, prototypes de modèles et de faces, un processus Blender de création, publication sans écrasement. |
| Contenu | Découpe Y explicite, exclusions et volumes, familles de blocs, objets séparés, préréglages, marquage du premier plan. Le mode classique permet de reprendre des secteurs. |
| Suivi | Progression par secteur et annulation avant publication testées. La reprise du flux compact après interruption reste à développer. |

Le numéro de livraison **0.7.0** est celui de l’application Windows. Les paquets Cargo conservent leurs versions internes distinctes. Pour changer de version de distribution, vérifier ensemble le titre de la fenêtre, le script de construction, le lanceur et le banc `benchmarks/map-window.ps1`.

## Témoins à conserver

Même copie fermée d’Overworld Java 26.3, client correspondant, Y −64…319, secteurs de deux chunks de côté, préréglage brut. Les fichiers ci-dessous sont locaux et non distribués. Les paramètres et les résultats condensés sont dans [qa-0.7.0](../benchmarks/qa-0.7.0/).

| Cas | Bornes en chunks et origine XYZ | Résultat et limite |
|---|---|---|
| `gx70dense.blend` | X 128…159, Z −48…−17, origine (2303,185,−512) | 41 304 089 octets, 18,44 s, 12,77 images/s en vue entière. Les 8 138 893 surfaces unitaires concordent avec le témoin Geonexis sans optimisation. |
| `Geonexis-Java-1024-Zones.blend` | X 128…191, Z −64…−1, origine (2559,185,−512) | 151 445 767 octets, 67,97 s, 348 images intégrées. Premier dessin en 14,90 s et 35,95 images/s avec **64 secteurs visibles sur 1 024**. |
| Surcharge de pack | X 135…136, Z −33…−32, origine (2160,0,−528) | 74 313 surfaces comparées sans écart. Vérifier les herbes inclinées, les UV et la priorité de la surcharge. |
| Blocs individuels | X 145…147, Z −42…−40, origine (2344,64,−648) | Six objets séparés. Les 114 343 faces reconstruites concordent avec le mode direct. |

Sur le grand cas, les indices de premier plan vont de 12 à 19 sur les deux axes. Les seize zones de fond restent activées au rendu. La première tentative d’affichage de toute la scène a dépassé 9 200 Mio sur la variante précédant le découpage en zones. Cette valeur est le seuil d’arrêt du banc. Le pic final, la VRAM et la fluidité de la scène entière restent inconnus. La vérification des 26 863 119 faces évaluées par lots ne vaut pas comparaison exhaustive des surfaces sur 1 024². Le [banc MiEx sur 512²](export-069.md) reste le dernier point commun.

## Où intervenir

| Besoin | Parcours à suivre |
|---|---|
| Export et paramètres | [Interface](../native/src/studio/ui.rs) → [requête](../native/src/studio/export.rs) → [lancement](../native/src/backend.rs) → [résultat](../native/src/studio/jobs.rs). Vérifier [les préréglages](../native/src/presets.rs) et [l’annulation](../native/src/compact.rs). |
| Grille Rust | [Lecture](../src/blocks/compact/reader.rs), [sections](../src/blocks/compact/section.rs), [voisins et exclusions](../src/blocks/compact/grid.rs). Respecter l’ordre des chunks et les bits d’exclusion. |
| Coût de la géométrie | [Batch et prototypes](../src/blocks/compact.rs), [rectangles](../src/blocks/compact/geometry.rs), [palette](../studio/compact_palette.py), [instancer et zones](../studio/blender_compact.py). Le nœud de réalisation matérialise les copies à l’évaluation de chaque secteur visible. |
| Apparence | [États Java](../studio/assets.py), [matériaux](../studio/blender_textured.py), [modèles statiques](../src/special.rs). Les packs explicites priment. Les liquides restent unitaires et la pose assise de la statue de golem est approximative. |
| Carte 2D | [Terrain](../src/terrain/atlas.rs), [cache des vues](../native/src/map/frames.rs), [relief](../native/src/map/relief.rs). Mesurer les déplacements séparément de la scène Blender. |

## Première séance de travail sur la prochaine version

1. Construire depuis une copie neuve avec [build-windows.ps1](../build-windows.ps1). Rejouer les [contrôles Rust et Python](architecture-pratique.md) et le test externe `real_compact` sur des destinations neuves. Les [résultats enregistrés](../benchmarks/qa-0.7.0/tests.txt) distinguent tests exécutés et ignorés.
2. Sur 512², comparer maillages directs, modèles seuls, puis modèles et faces. Fixer la même origine, le même JAR et le même champ de vue. Relever les pics de création et de navigation séparément, la médiane et le p95 des durées de dessin. Consigner la VRAM seulement si elle est réellement mesurée.
3. Sur 1 024², activer progressivement les zones. Relever le nombre de secteurs et de faces réellement visibles à chaque palier, puis vérifier que masquer à nouveau les zones libère la mémoire attendue. Ne pas relancer une vue entière sans surveillance mémoire. Garder la 0.7.0 comme témoin.
4. Contrôler les surfaces avec [compact_surface.py](../benchmarks/compact_surface.py) sur les petits cas et 512², et les lots avec [compact_validate.py](../benchmarks/compact_validate.py) sur 1 024². Rejouer le refus d’écrasement et l’annulation. Publier les régressions et les résultats négatifs avec les gains.
5. Compléter les mesures par un contrôle visuel des raccords de zones, de l’eau, du verre, des feuilles et des objets séparés. L’essai réel de l’interface par l’utilisateur et les rendus comparés à MiEx restent ouverts.

Pour la suite, mettre à jour ce handoff, la [feuille de route](feuille-de-route-java.md) et le rapport de la version concernée. Préserver les installations antérieures, les mondes, les exports et les ressources privées hors du dépôt public.