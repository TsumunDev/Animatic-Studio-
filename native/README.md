# Geonexis · Studio natif

Interface Rust de Geonexis 0.7.0, construite avec eframe et egui. La carte et la navigation utilisent la bibliothèque Rust locale. Les exports lancent le moteur et, pour les scènes Blender, le pont de la même distribution. Voir [la construction Windows](../README.md) et [le guide de reprise](../docs/HANDOFF.md).

## Démarrer

`cargo run --release -- --geonexis CHEMIN_MOTEUR --world DOSSIER_MONDE`

Windows : `geonexis-native.exe` peut être placé à côté du moteur. Appeler avec `--blender EXE --python EXE --pipeline studio/pipeline.py` si la détection ne trouve pas les exécutables. La fenêtre « Outils » permet également d’indiquer leurs chemins. Le mode OBJ ne nécessite ni Blender ni Python.

- **Monde :** sélectionner la racine d’une sauvegarde Java ou un dossier de régions. Lecture seule.
- **Cadrage :** glisser gauche pour tracer une sélection inclusive ; glisser droit pour déplacer la carte ; molette ou +/− pour zoomer. « Aller à X Z » prend des coordonnées de blocs, y compris négatives. « Bornes » prend les quatre coordonnées de chunks.
- **Ressources :** choisir le JAR client local ou le dossier d’assets puis ajouter éventuellement des packs ZIP/dossiers. Le pack le plus haut est prioritaire. La base ne peut pas écraser un pack.
- **Exports** — OBJ, Blender simple, texturé compact ou par secteurs. Le mode compact accepte jusqu’à 4 096 chunks sous réserve des [budgets de scène](../docs/export-070.md). Le seuil de huit chunks texturés concerne le routage classique. Aucun fichier existant n’est remplacé.
- **Carte** — relief, biomes, altitude et couleurs de packs selon les ressources. La qualité de carte ne modifie pas le détail 3D. La découpe Y est facultative.

## Validation

Tests Rust : `cargo test --locked`. Pour un test réel de la fenêtre sur un poste graphique, fixer `GEONEXIS_NATIVE_SMOKE_WORLD` à un monde de test et `GEONEXIS_NATIVE_SMOKE_REPORT` vers un fichier JSON qui n’existe pas. Le programme charge la carte au démarrage, écrit le comptage des échantillons après le premier aperçu valide et ferme la fenêtre. Un échec ou un délai dépassé est indiqué dans le rapport. Utiliser un monde dont l’aperçu contient des surfaces.
