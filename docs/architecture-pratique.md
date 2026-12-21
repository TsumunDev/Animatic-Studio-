# Architecture pratique et contrôle qualité

[Retour à la documentation](README.md)

## Plan du projet

| Emplacement | Rôle |
| --- | --- |
| `src/` | Moteur Rust : lecture Anvil/NBT et index des régions, aperçus du terrain, modèles intermédiaires, maillage simple et export OBJ. |
| `native/` | Application Rust : démarrage/état dans `src/main.rs`, carte dans `src/map.rs`, préréglages dans `src/presets.rs`, commandes moteur sans shell dans `src/backend.rs`, écran, tâches et export dans `src/studio/{ui,jobs,export}.rs` à partir de 0.6.5. |
| `studio/` | Pont Python avec Blender : modèles Java et ressources, création de scènes simples ou texturées, groupes de secteurs, présélections caméra / éclairage. |
| `releases/1.0.0-java/`, `releases/1.5.0-studio/` and `releases/1.5.1-plateau/` | Java baseline, rollback studio and active Windows studio. Each bin directory stays next to its matching studio directory. |
| `native/src/studio/home`, `landing.rs` | Profile catalogue, bounded asynchronous PNG decoding, pinning and project opening through the existing desk. |
| `native/src/stage` | Read-only Anvil mesh worker, wgpu viewports, Java-space motion, scene camera storage and checked Blender handoff. |
| `native/src/stage/story` | `model` owns the frame math and source handles. `storage` publishes under the project lock. `transport` drives one playhead. `panels` and `timeline` display it. `renders` and `audio` read local preview media. The stage GPU pipeline supplies cached camera stills. |
| `native/src/stage/performance` | `Cast` is part of the edit, stored with frame keys, versioned models and local Blockbench snapshots. `floor` derives a surface height map from the Java mesh. `pose` evaluates hierarchical XYZ rotations once for the two live views. `sets` reads and publishes location snapshots. `export` uses identical joint transforms for Blender. |
| `native/src/stage/cameras/*.py` | Embedded bridge for camera snapshots, timeline markers, rigidly skinned meshes, armatures, animation baking and optional links to verified terrain. No desktop automation. |
| `native/src/project`, `scout`, `takes` | Source binding, shared revision checks, bounded terrain reads and checked Blender publication. The desktop and stdio connector use the same services. |
| `native/src/studio/director`, `connector`, `welt` | Project dock, optional project-scoped MCP process and separate interactive terrain editor bridge. |
| `tests/`, `fixtures/`, `studio/tests/` | Tests et petites sauvegardes synthétiques générées à la demande. |
| `benchmarks/` | Mesures et contrôles de scènes ; voir le [mode d'emploi des résultats](../benchmarks/README.md). |
| `docs/` | Guides opératoires, journal consolidé et audit MiEx. Les dossiers de preuves ne remplacent pas ces guides. |

Le [schéma historique du moteur](architecture.md), l'[audit initial](audit.md) et les [mesures récentes](export-071.md) décrivent l'état de leurs versions. Les contraintes du projet, notamment **ne jamais écrire dans une sauvegarde**, sont dans [AGENTS.md](../AGENTS.md).

Les [exceptions par texture](../native/src/presets/fusion.rs) suivent le préréglage et la requête d’export jusqu’au pont, qui renseigne la capacité de répétition lors de la résolution du matériau. Le moteur [vérifie les axes](../src/blocks/compact/geometry.rs) et choisit les rectangles. Les sommets, les UV, les découpes et l’occlusion restent des décisions distinctes. Le pont écrit le nombre de quads par zone. L’opérateur progressif s’en sert pour estimer le coût du prochain lot et interroge la RAM Windows disponible.

Le profil [Navigation](../native/src/navigation.rs) conserve l’emprise du premier plan. [Le moteur Rust](../src/blocks/compact/bundles.rs) choisit les combinaisons répétées. Le [journal de géométrie](../src/blocks/compact/checkpoint.rs) est facultatif et réservé à un dossier de confiance. Contrôle de cohérence et somme de contrôle ne prouvent pas l’authenticité d’un fichier tiers. Le [lecteur](../src/blocks/compact/replay.rs) valide les trames de géométrie, le CRC et la continuité des indices. Il n’ouvre aucun script ni bibliothèque Blender. Les journaux gx1 des anciennes versions sont conservés à part. Le [lanceur](../native/src/backend.rs) fournit directement à Blender [l’opérateur de navigation](../studio/blender_navigation.py) compilé dans le frontal, avec exécution automatique désactivée. L’opérateur n’enregistre rien.

La [prévision Rust](../native/src/estimate.rs) calcule le coût du cadre et des secteurs visibles, avec avertissement avant la boîte de destination. Le [flux compact 0.7.1](export-071.md) passe par native/src/compact.rs et Tools::export_compact. La grille de sections, les variantes, les masques de voisins, la fusion et les instances sont dans src/blocks/compact.rs et ses sous-modules. studio/compact_palette.py résout la palette et studio/blender_compact.py l’inscrit dans Blender. La lecture ordonnée sur un à huit fils selon le processeur, la RAM libre au départ et le nombre de chunks est dans src/blocks/compact/reader.rs. section.rs encode les palettes de sections. Progress transmet les étapes et la demande d’annulation au pont par un dossier temporaire vide propre à chaque tâche.

Les contrôles de contenu sont dans `native/src/filters.rs` et les règles partagées dans `src/rules.rs`. Les lecteurs OBJ et texturé s’appuient sur le masque de `src/caves.rs`. Le flux de `src/blocks.rs` fournit à Blender les éléments statiques définis dans `src/special.rs`. Le lecteur de packs garde la priorité pour les modèles explicites. Le choix du parcours passe par `native/src/studio/export.rs`, `backend.rs` et `sectors.rs`. Les rapports et les limites sont décrits dans [la livraison 0.6.8](export-068.md).

Le chemin de carte de la 0.6.7 lie la bibliothèque Rust locale au frontal par Cargo. Les deux espaces de travail conservent leurs verrous. Le lecteur de surfaces est dans `src/terrain/atlas.rs`, le cache des vues dans `native/src/map/frames.rs` et les couleurs dans `native/src/map/relief.rs`. Les commandes CLI de carte restent disponibles pour le diagnostic et la comparaison. Voir le [protocole Windows](carte-067.md).

### Ce qui doit rester indépendant

- **Carte 2D** : cherche les chunks existants et demande des tuiles ou fenêtres limitées au moteur ; l'aperçu ne contient que des échantillons de surface. Les tuiles ne doivent pas survivre à un changement de monde/dimension au mauvais endroit.
- **Lecture de terrain et export** : accède aux blocs enregistrés, indépendamment du zoom. N'ouvre jamais une archive Minecraft comme programme et ne publie pas les ressources intégrées au projet.
- **Assemblage Blender** : applique les décalages du manifeste et, si demandé, une caméra et des lumières uniques. Lisez le guide d'export avant de modifier le repère ou les règles de jointure.

## Compiler et vérifier

Pour construire une installation Windows depuis une copie neuve, lancer `.\build-windows.ps1` à la racine. Le script utilise le dossier cible partagé indiqué par CARGO_TARGET_DIR ou le dossier target du projet. Les programmes produits et les copies du pont restent locaux.

Utiliser Rust stable compatible avec `native/Cargo.toml` et les dépendances verrouillées. Depuis la racine :

```text
cargo fmt --all -- --check
cargo check --locked
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release

cargo fmt --manifest-path native/Cargo.toml --all -- --check
cargo check --manifest-path native/Cargo.toml --locked
cargo clippy --manifest-path native/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path native/Cargo.toml --locked
cargo build --manifest-path native/Cargo.toml --locked --release

python -m unittest discover -s studio
python -m unittest discover -s studio/tests
```

Sous Windows, le moteur compilé est `target/release/animatic-studio-engine.exe` et la fenêtre `native/target/release/animatic-studio-native.exe` si aucun `CARGO_TARGET_DIR` commun n'a été spécifié. Pour un test réel du pont, indiquer Blender lorsque le test l'exige et vérifier que le rapport n'a pas simplement sauté ce test faute d'exécutable.

### Régressions utiles avant une livraison

1. **Terrain** : lancer `fixtures/check-map-terrain.py` avec le binaire moteur en argument. Examiner coordonnées négatives, régions clairsemées, trous, contrôles d'intégrité et changements de dimension. Sur un monde de test Java réel, vérifier le relief **sans zoom manuel** après ouverture et affiner jusqu'au bloc.
2. **Biomes et textures** : comparer une même portion en terrain puis biomes. Vérifier une vraie frontière, un nom au survol et un nom ou pack moddé ; distinguer non disponible et vide. Vérifier aussi qu'un client de version différente n'a pas été auto-sélectionné.
3. **Blender** : contrôle d'une petite scène texturée, puis d'un assemblage de deux secteurs adjacents. Vérifier images intégrées, types de blocs, calage dans le fichier, profil de scène et limites FG/BG. [Fixtures de fidélité](../fixtures/FIDELITY.md).
4. **Performance** : relever séparément première image utilisable, chargement des tuiles fines, durée d'export et mémoire. Refaire cache froid puis chaud, même carte et paramètres documentés. Pour tester 0.6.5, comparer **Éco/Équilibré/Détail** sur le même trajet de navigation et **1/2 secteurs parallèles** avec mêmes packs, bornes et préréglage ; vérifier séparément que les scènes et manifestes ne perdent pas de géométrie ou de textures. Pour comparer à MiEx, vérifier auparavant que la sélection, la fidélité, les textures et le niveau de détail sont équivalents. Pas de « plus rapide » déduit d'un compteur de faces ou de deux formats différents.
