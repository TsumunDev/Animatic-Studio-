# MiEx et Animatic Studio · matrice de parité

Référence du 19 décembre 2026, clone [Development/MiEx](https://github.com/BramStoutProductions/MiEx/tree/631e9fc2fde8c749bf59d4c3495492e62a83ef6c), branche main, commit `631e9fc2fde8c749bf59d4c3495492e62a83ef6c`. La première lecture correspond à Animatic Studio 0.6.6. La carte et la navigation ont été réévaluées en 0.6.7 Windows. Voir [mesures, écarts et reproduction](carte-067.md) et [réévaluation 0.6.8 sur l’export et les filtres](export-068.md).

**Lecture.** Chaque ligne porte sur le résultat décrit. « vérifiée » exige un essai du périmètre indiqué, « partielle » couvre aussi les fonctions présentes dont la fidélité reste à mesurer et « absente » signale l’absence de parcours raccordé. La colonne MiEx distingue le code lu et les essais effectués. Aucune parité générale de rendu n’est acquise. Les chemins MiEx sans préfixe partent de [src/nl/bramstout/mcworldexporter](https://github.com/BramStoutProductions/MiEx/tree/631e9fc2fde8c749bf59d4c3495492e62a83ef6c/src/nl/bramstout/mcworldexporter), extension .java implicite. Les chemins Animatic Studio partent de [la racine](../). Les tests proposés restent à faire sauf preuve citée.

**Périmètre et licence.** Inspection de l’arborescence, du registre de commandes, des menus et de leurs lecteurs, des ressources par défaut et des intégrations. Les essais Windows portent sur Anvil 26.3, USD et Blender. Bedrock, Hytale, les anciens mondes et les autres logiciels ont été étudiés sur source. [Licence BSD à trois clauses](https://github.com/BramStoutProductions/MiEx/blob/631e9fc2fde8c749bf59d4c3495492e62a83ef6c/LICENSE), Bram Stout Productions. Les adaptations de compilation et de mesure sont privées, hors du clone. Aucun code Java ni extension MiEx embarqué. En cas de redistribution de code dérivé, conserver copyright, conditions et avertissement dans les sources, ou dans la documentation accompagnant les binaires. Aucun parrainage implicite. Les packs et JAR ont leurs propres droits.

## Réévaluation 0.7.1 Orbit

Dans `ChunkExporter.flushMeshes`, le commutateur global MiEx précède les optimisations de faces et de rayons. Animatic Studio respecte cette désactivation et importe `runRaytracingOptimiser`, y compris au niveau de la région. Le [partitionnement Rust](../src/blocks/compact/rays.rs) cherche une réduction de plus de 25 % de la surface des boîtes pondérée par le nombre de sections. Il teste sept coupures par axe et descend sur deux niveaux. La référence MiEx utilise une hiérarchie sur les primitives. Ses seuils de remplissage avant/arrière et `raytracingOptimiserUseMeshSubsets` ne sont pas reproduits.

Les [lots](../native/src/studio/regions.rs) produisent une scène compacte indépendante par région. Le monde et la pile de ressources restent communs. Les paramètres compatibles peuvent être ajoutés depuis le dialogue MiEx, sans commande ou chemin exécutable. Les exclusions croisées, la priorité spatiale entre deux régions et les secteurs désactivés ne sont pas transférés comme un assemblage.

Le [lecteur NBT](../src/world/pots.rs) traite `sherds` et l’ancien `shards` pour les pots décorés. Le [modèle statique](../src/special/pot.rs) utilise les dimensions du client Java 26.3, son atlas de base et une texture par côté. Le modèle d’un pack contenant des éléments reste prioritaire. Les inventaires, animations et autres modèles pilotés par NBT ne sont pas généralisés.

## Nouvelle lecture pour la 0.7.1 Navigation

La relecture du même commit MiEx couvre les 78 paramètres statiques déjà inventoriés dans `Config`, les lecteurs d’export, les menus et le registre de 34 commandes. Les priorités suivantes viennent des comportements des lecteurs. La présence d’une clé ne suffit pas à démontrer la prise en charge. [Mesures Windows](export-071.md) et [suivi des travaux](feuille-de-route-java.md).

| Fonction MiEx et point d’entrée | État Animatic Studio et essai à mener |
|---|---|
| `Exporter` vers la ligne 175 adapte le coût par fil à la taille du secteur. `ChunkExporter` 1795–1815 distingue les seuils de remplissage du premier plan et du fond, l’optimisation des faces et le partitionnement pour les rayons. | J07/J29/J35. Prévision et découpage manuel disponibles. Mesurer le pic de chaque lot, limiter le nombre de tâches simultanées et comparer les seuils à surfaces constantes. Vérifier séparément le coût en vue 3D et au rendu. |
| `FaceOptimiser` 61–113, `noFaceOptimisation` par matériau, animation, `MeshMergerMode`, attributs UV et normales indexés, `useSinglePointInstancer`. | J35/J20/J28. La grille de huit chunks regroupe des combinaisons répétées. Exceptions par texture disponibles. Comparer les modes sur feuilles, verre et textures animées. Vérifier les coutures UV avant de mutualiser les attributs. Les paramètres USD n’ont pas d’équivalent direct dans Blender. |
| `ExportData.fromApp`, `CommandGetExportSettings`, `ExportBounds` et gestionnaire de régions. | J13/J14. Lecture du conteneur `settings` et choix d’une seule entrée de `exportRegions`, jusqu’à 128 régions. Une région multiple sans cadre exploitable est refusée. L’ordre, les exclusions croisées, les secteurs désactivés et les réglages indépendants restent à reproduire ensemble. Comparer deux cadres qui se recouvrent en inversant l’ordre. |
| Barre d’outils, chargement depuis un export, chargement des seuls réglages et réexport. | J14/J29. Le journal de visibilité local n’est valable que pour un calcul compatible. Ajouter la récupération contrôlée des paramètres et le réexport vers une destination neuve, sans exécuter de commande ni charger automatiquement un chemin importé. |
| Propagation dans les grottes, atlas via `AtlasCreatorDialog`, modèles NBT, éclairage, animations et gestion de packs. | J15 à J23 et J30 à J33. Conserver les tests de frontière, les motifs des pots, la priorité des packs et la comparaison de plusieurs instants. Ne pas confondre l’atlas de la carte 2D et un atlas de matériaux pour le rendu. |

**Précaution sur les réglages JSON.** Dans cette révision, `ExportData.toJson` compare des types enveloppes à des champs primitifs. `ExportBounds.toJson` manipule des types génériques, et `Pair.toJson` traite les chaînes. Vérifier sur des fichiers réels la présence des valeurs numériques et des paires de `disabledChunks` avant d’affirmer qu’un aller-retour est complet. C’est un risque repéré à la lecture des sources. Les tests de lecture Rust sur JSON construits ne prouvent pas ce que produit chaque version de MiEx.

## Monde et carte

| Fonction | Comportement MiEx | Animatic Studio | Sources MiEx · Animatic Studio | Épreuve |
|---|---|---|---|---|
| Bibliothèque | Onglets des lanceurs, icônes, choix manuel, racines Java, Bedrock, MultiMC, Technic, Modrinth, Hytale et dossiers supplémentaires | partielle · choix manuel, recherche distincte des clients | launcher/LauncherRegistry, ui/WorldBrowser · native/src/main.rs, native/src/studio/ui.rs | Deux profils homonymes, même version |
| Anvil | Cherche region récursivement, DIM-1, DIM1 et dimensions. Peut réécrire session.lock | partielle · inventaire Java en lecture seule | world/anvil/WorldAnvil:162–219 · src/inventory.rs, src/world.rs | Ancien et nouveau monde, trois dimensions, dimension personnalisée, hachage avant/après sur copies |
| Chunks et versions | Sélection des lecteurs, traduction des identifiants historiques, registres de blocs et de biomes | partielle · palettes modernes, limites NBT | world/anvil, translation · src/world.rs, src/blocks.rs | États sans palette standard, section négative, région tronquée et limite de décompression |
| Bedrock | LevelDB, overworld, the_nether et the_end | absente | world/bedrock/WorldBedrock:190, world/bedrock · src/world.rs | Trois dimensions, sous-chunks et palette persistante sur copie |
| Hytale | Instances et dimensions découvertes, ressources propres | absente | world/hytale/WorldHytale, resourcepack/hytale · src/inventory.rs | Deux instances et noms distincts |
| Carte | Vue 2D et chargement de chunks, zoom 0 à 8 par puissances de deux, retour à 4, déplacement droit | partielle · zoom continu ancré, panoramique droit, grille, échelle, Vue monde, cadrage de sélection et retour à 1 pixel physique par bloc | ui/WorldViewer2D:140,859 · native/src/map.rs, src/terrain.rs | Zoom au curseur, coordonnées négatives, survol et trous |
| Couleurs de carte | Aperçu selon ressources et biomes | partielle · palette de textures, vue biomes et survol distincts du rendu Blender | ui/WorldViewer2D, world/Chunk · studio/map_palette.py, src/preview.rs | Même bloc dans deux biomes, pile inversée, cache après rechargement |
| Cache de surface | Images de chunk 16, 8, 4, 2 et 1 px, indexées par zoom. Réutilise les pixels déjà peints au déplacement | vérifiée · réutilisation des surfaces entre 16, 4, 2 et 1 bloc par échantillon et cache des vues rapprochées. Mesures sur 24 fenêtres, deux jeux de ressources | world/Chunk:523–723, ui/Renderer2D:181–266 · src/terrain/atlas.rs, native/src/map/frames.rs | Tests map_route, map_render_route et changement de révision. Refaire sur un trajet dépassant 8 192 chunks |
| Altitude et pointeur | Tampon de hauteurs, lecture sous la souris et X/Y/Z | partielle · X/Z en blocs signés et Y de surface. ≈Y et pas de la grille si agrégée. Pas de Y dans un trou. Vue Altitude propre à Animatic Studio avec courbes de 16 blocs | ui/Renderer2D:286,461,559, ui/WorldViewer2D:433 · native/src/map.rs, native/src/map/relief.rs, native/src/studio/ui.rs | Comparer un sommet, une colonne vide et une coordonnée négative avec les blocs bruts |
| Ombrage | Post-traitement de la hauteur avec les voisins horizontaux et verticaux | partielle · pente sur les quatre voisins, creux et altitude. Dérivée limitée aux voisins présents dans la tuile | ui/Renderer2D:461–490 · native/src/map/relief.rs | Traverser une arête et une limite de tuile, comparer aussi la neige en plein soleil |
| Eau | Mélange la couleur du liquide avec la première surface solide sous-jacente | partielle · profondeur de la colonne d’eau, courbe de teinte saturée à 16 blocs, variantes de climat. La couleur réelle du fond reste à calculer | world/Chunk:596–631 · src/terrain/atlas.rs, native/src/map/relief.rs | Même biome, bassins de profondeur 1, 4 et 16, fonds contrastés |
| Végétation et teinte | État, couleur du bloc et biome mélangé, plusieurs couches possibles | partielle · biome stocké à Y, teintes approchées par famille et modulation des moyennes des packs. Aucune interpolation inter-biomes | world/Chunk:485–553, resourcepack · native/src/map/relief.rs, studio/map_palette.py | Changer l’ordre de deux packs puis franchir jungle, savane, taïga et marais |
| Vue des cavités | Sous le seuil Y 320, cherche de l’air puis une surface sous le plafond, accepte aussi le liquide | absente · la carte montre la surface extérieure. Les bornes Y de sortie ne changent jamais l’aperçu en secret | world/Chunk:565–591 · src/preview.rs, native/src/map.rs | Grotte fermée, passage sous l’eau, Nether et limite Y négative |
| Geste et réactivité | Tampons avant et arrière. Reprojection des pixels à la nouvelle transformation | partielle · réutilisation des textures déjà à l’écran, fondu et préparation sur travailleurs, révision par dimension | ui/Renderer2D:181–266,315–379 · native/src/studio/jobs.rs, native/src/map.rs | Parcours motion sur 180 intervalles, chronométrer le retour du détail après un saut lointain |
| Téléportation | X/Z ou joueur avec dimension | partielle · X/Z centre le bloc exact depuis la 0.6.7, sans liste de joueurs | ui/TeleportDialog · native/src/main.rs | Joueur Nether, TP −1 −17, changer de dimension |
| Pause et reprise | Pause Loading bloque les deux exports. Annulation dans l’exporteur. Re-export après chargement | partielle · progression, annulation et reprise facultative de la visibilité des secteurs terminés, maillages reconstruits | ui/ToolBar:532–632,905–972 · native/src/compact.rs, native/src/studio/jobs.rs, studio/blender_compact.py | Annuler pendant conversion, ressources libérées et absence de sortie partielle |

## Sélection, origine, régions et préréglages

| Fonction | Comportement MiEx | Animatic Studio | Sources MiEx · Animatic Studio | Épreuve |
|---|---|---|---|---|
| Cadre XYZ | Poignées en blocs inclusifs. Alt aligne sur les chunks. Y initial −64 à 320 inclus | partielle · X/Z par chunks avec affinement au bloc par volumes, Y optionnel, champs −64…319. Aucune coupe par défaut | ExportBounds:153, ui/WorldViewer2D:478,650 · native/src/main.rs, native/src/map.rs | −17…1, bornes inclusives, Alt et section haute |
| Origine automatique | Centre de la première région ou de son LOD, Y initial 64 puis terrain +1. Bord rouge si hauteur indéterminée. Édition manuelle désactive auto | partielle · coin minimal X/Z, zéro Y, saisie XYZ dès l’export Blender ou au regroupement | ui/ToolBar:713,1057 · native/src/sectors.rs, studio/assemble_tiles.py | Sur test3 MiEx a recalculé 2303,241,−392. Comparer les positions monde après inversion de la transformation |
| Plusieurs régions | Ajouter, retirer, activer. Une région suivante exclut la précédente si actAsExcludeRegion, vrai initialement | partielle · union ou exclusion de volumes, choix d’une seule région MiEx nommée sans gestion des interactions | ui/ExportRegionsManager, ExportBounds:221 · native/src/main.rs | Inverser les régions qui se chevauchent |
| Exclusions | Volumes XYZ inclusifs. excludeRegionsAsAir faux, modifie le traitement du bord | partielle · 16 volumes, mode air et intérieur, projection couleur | ui/ExcludeRegionsManager, ExportBounds · src/rules.rs, native/src/filters.rs | Découper un tunnel et compter les parois |
| Taille et cellules désactivées | 1 à 1024 chunks de côté, défaut 16. Ctrl-clic retire une cellule avant production | partielle · 1 à 8, défaut 2. Ctrl+clic avant export et sélection après production, toutes les subdivisions d’une case restent ensemble | ui/ToolBar:377, ui/WorldViewer2D:571 · studio/tiled_export.py, native/src/sectors.rs | Bord incomplet, case vide, sous-parties et retrait central |
| Premier plan | Edit FG utilise chunk_1_1 au coin min, terme propre à une région. Exporter construit le nom et le groupe | partielle · marquage carte, import et sauvegarde des cases, collections Blender, ouverture facultative cadrée sur les secteurs marqués sans retirer le reste au rendu. Sans marquage, tous au premier plan | export/Exporter:246, ui/WorldViewer2D:628 · native/src/presets.rs, native/src/studio/ui.rs, studio/tiled_export.py | Test miex_fg_is_one_based_and_includes_partial_edges, puis ouvrir le lot marqué et vérifier les collections |
| LOD spatial | Maj-glisser, désactivé au départ. Demi-largeur et demi-profondeur plafonnées à 1024 sur zone invalide. Y 4 de 1 à 16, base 0 | absente · le détail de carte et les groupes FG/BG ne réduisent aucun maillage | ExportBounds:568, ui/AdvancedSettingsPanel:388, export/LODCache · native/src/map.rs | Déplacer le centre et comparer le nombre de faces à chaque distance |
| Presets | Six familles facultatives, taille, optimisation, grottes, remplissage, blocs seuls, UUID de packs. Une pile fournie remplace la précédente. Application de la taille et des blocs seuls aux régions | partielle · JSON natif et sous-ensemble MiEx, taille, région, Y, premier plan, origine complète, objets individuels, adaptation des grottes et fusion par texture. Pas d’ouverture automatique de chemins | Preset:197–301, ui/ResourcePackManager:188 · native/src/presets.rs | Preset partiel, vide, UUID absents, taille 128 et région exclue |
| Reprise de l’export | Load From Export et Load Settings From Export distincts, données sérialisées versionnées | Partial · compact recovery and selection replay from USD settings.json. World and packs must be selected independently. | export/ExportData, ui/ToolBar · native/src/backend.rs, native/src/sectors.rs | Export sans monde disponible, fichier déplacé, lot incomplet |
| Sélection à détail constant | Zone et secteurs MiEx, export variants et payloads | vérifiée · regroupement test3 entier et centre 3 × 3, mêmes coordonnées, UV et images packées. Contrôle limité aux secteurs déjà produits | export/Exporter, export/usd/USDConverter · studio/assemble_tiles.py, benchmarks/verify_sectors.py | 81 et 9 secteurs, comparer empreintes par objet et texture |

## Packs, ressources et modèles

| Fonction | Comportement MiEx | Animatic Studio | Sources MiEx · Animatic Studio | Épreuve |
|---|---|---|---|---|
| Pile | Base en dernier, chargement et post-traitement en sens inverse, première ressource trouvée prioritaire | partielle · première ligne prioritaire, transmise à l’envers au lecteur, JAR, dossiers et ZIP | resourcepack/ResourcePacks:225–285,425,518 · native/src/studio/export.rs, studio/assets.py | Deux packs conflictuels, texture puis modèle, inverser et supprimer |
| Installation | Sources des lanceurs, mods, filtres et installation nommée. Ancienne entrée d’extraction de modpack commentée | absente · sélection locale uniquement | ui/ResourcePackInstallerDialog, ui/ResourcePackManager:138 · native/src/studio/ui.rs | ZIP imbriqué, choix de deux mods, doublon de nom |
| Maintenance | Reload, base Java et Hytale, extraction JAR, Patcher, inférence, fichiers intégrés, exemples et vérification des packs du monde | partielle · client local, règles vanilla, aucun téléchargement | resourcepack/ResourcePackDefaults:87,190, BuiltInFiles, ui/BuiltInFilesDialog · studio/vanilla_defaults.py | Copie hors ligne, mise à jour et personnalisation locale |
| Atlas | Répétitions 4 [1,64], marge 1 [0,64], destination et remise à zéro | absente | ui/AtlasCreatorDialog:111,188 · studio/assets.py | Textures animées, couture sous filtrage et résolution maximale |
| Générateur PBR | Couches voisines ou pack séparé, gabarits de matériaux selon cible | absente | ui/PbrGeneratorDialog, materials/Materials · studio/blender_textured.py | Normale, rugosité, émission et couche manquante |
| Java | Variants pondérés, multipart, parents, références de texture, rotations, UV et modèles OBJ | partielle · modèles JSON, pas toute la chaîne des formats | resourcepack/java/BlockStateHandlerJavaEdition, BlockStateMultiPart, ModelHandlerJavaEdition, ModelHandlerObj · studio/assets.py | Escalier, barrière multipart, uvlock, rotation et parent cyclique |
| Connexions | Règles de voisins, assemblage des états, tags, traductions. OptiFine CTM, biome, altitude, overlays | partielle · états stockés et couches, pas de CTM complet | resourcepack/connectedtextures/OptifineLoader, translation · studio/assets.py | Vitre entre deux secteurs, CTM aléatoire et pack remplaçant le voisin |
| Liquides | Surface et état waterlogged dédiés | partial · sloped fluids and waterlogged overlays in Rivage | model/builtins/BakedBlockStateLiquid, model/builtins/BuiltInBlockStateRegistry · studio/assets.py | Eau en pente, lave, seagrass et dalle immergée |
| Blocs spéciaux | Registre de modèles internes, bannières composites, coffres et têtes | partielle · coffres et crânes de squelette statiques sur les modèles Java sans éléments, repli signalé pour les autres cas | model/builtins, resourcepack/BannerTextureCreator · src/special.rs, studio/assets.py, studio/blender_textured.py | Double coffre orienté, tête, bannière, panneau et comparaison du détail par identifiant |
| Objets | Composants et NBT, modèles composites, couleurs de potion, équipe et cartes | absente | resourcepack/java/ItemHandlerJavaEdition:156,451 · studio/assets.py | Cadre contenant carte et boussole avec propriétés |
| Biomes de rendu | Température par défaut 0,5, colormaps, exceptions swamp et dark_forest, mélange de voisinage | partial · 3D Java biome colours in compact exports | resourcepack/java/BiomeJavaEdition, export/BlendedBiome · studio/blender_textured.py, src/terrain.rs | Eau et feuillage à la frontière de deux biomes, pixel en rendu |
| Animation de texture | .mcmeta, taille, séquence, durée par image, interpolation fausse initialement | partial · optional native Blender texture animation | resourcepack/java/MCMetaJavaEdition:48 · studio/blender_textured.py | Lave à durées variables et première image non nulle |
| Bedrock et Hytale | Contrôleurs, géométries, animations, expressions et comportements spécifiques | absente | resourcepack/bedrock, resourcepack/hytale, molang · studio/assets.py | Géométrie conditionnelle, animation et texture de variante |

## Rivage import contract

The native preset reader accepts these MiEx keys at the root or in the selected region. Region values take precedence. The Rust [adapter](../native/src/presets/appearance.rs) and [bounds](../src/appearance.rs) are authoritative. Missing values use Animatic Studio defaults within an imported appearance group. An invalid group is reported and skipped.

| MiEx fields | Animatic Studio behaviour |
|---|---|
| `biomeBlendRadius`, `smoothBiomeColors`, `randomOffset`, `randomYOffset` | Radius in blocks and optional corner smoothing. Offset lists use explicit Java block IDs on open models. No tag expansion. |
| `removeCaves`, `fillInCaves` and `removeCavesSearchRadius`, `removeCavesSearchEnergy`, `removeCavesSurfaceRadius`, `removeCavesAirCost`, `removeCavesCaveBlockCost` | The five numerical settings enable a bounded depth test. It uses vertical costs and neighbourhood minima in a one-chunk halo. MiEx can classify winding tunnels differently. |
| `forceDoubleSidedOnEverything`, `preventZFighting`, `maxMaterialNameLength`, `vertexColorGamma` | Blender backface setting, layered model displacement, optional material naming limit and tint correction. Emission and alpha threshold are additional local controls. |
| `allowBlockAnimations`, `exportBlockAnimations`, `animatedTexturesFrameTimeMultiplier`, `animationFrameRate`, `animationStartFrame`, `animationEndFrame` | Applies to texture animation only. A pack veto disables playback. Scene FPS and frame interval are integral. The multiplier controls duration. |

Fluid geometry is a separate Animatic Studio switch. Neither animation nor cave removal is enabled silently as a performance optimisation. The MiEx comparison below includes historical observations from earlier versions.

## Réglages avancés, géométrie et animation

Le [panneau avancé](https://github.com/BramStoutProductions/MiEx/blob/631e9fc2fde8c749bf59d4c3495492e62a83ef6c/src/nl/bramstout/mcworldexporter/ui/AdvancedSettingsPanel.java) synchronise ses cases avec la configuration et la région active aux lignes 505–526. La construction seule donnerait à tort « désactivé » pour les animations de blocs et la région agissant comme exclusion. Les réglages de packs du tableau suivant complètent les contrôles visibles.

| Fonction | Comportement MiEx | Animatic Studio | Sources MiEx · Animatic Studio | Épreuve |
|---|---|---|---|---|
| Run Optimisers | Interrupteur global. Partitionnement pour lancer de rayons et fusion de faces distincts, seuil de remplissage FG 0,15 et BG 0,01 | partielle · proxy et fusion Rust de rectangles texturés opaques avec UV répétées, sans partitionnement raytracing | export/ChunkExporter:1798, export/processors/FaceOptimiser, RaytracingOptimiser · src/mesh.rs, src/blocks/compact/geometry.rs | Répéter avec UV, teintes et orientations différentes. Contrôler que la surface visible est inchangée |
| Occlusion | Opaque, feuilles, transparence, profil détaillé, aucune occlusion, bords du monde, faces transparentes décalées | partielle · grille commune et opacité des textures résolues en mode compact. Masque de cubes vérifiés sur le parcours classique | model/BlockState, export/ChunkExporter:411 · src/blocks.rs, src/blocks/compact.rs, studio/compact_palette.py | Mur entre secteurs, double vitre, feuille et pack qui change l’opacité |
| Remove Caves | Recherche à coût et énergie bornés depuis la surface, liste de blocs de grottes | partial · sealed cavities and an optional energy test in compact mode | export/CaveCache, export/ChunkExporter:1586–1731 · src/caves.rs | Grotte fermée, ouverture d’un bloc et voisin absent |
| Fill In Caves | Remplissage séparé du retrait, global et initialement inactif | partial · stone filling can be combined with hiding | export/ChunkExporter:246 · src/caves.rs | Les quatre combinaisons de retrait et remplissage |
| Individual Blocks | Option par région, liste des exceptions, instances, culling indépendant | partielle · une liste ou tous les blocs, pivots indépendants et coordonnées, sans instancier USD | export/IndividualBlock, export/ChunkExporter:479, export/usd/USDConverter:703 · src/blocks.rs, studio/blender_textured.py | Porte et coffres répétés. Déplacer une instance seule |
| Block Animations | Case globale et autorisation des packs, transformations avec déphasage XZ/Y. Fenêtre de 0 à 24000 à 24 i/s par défaut | absente | export/AnimatedBlock, modifier/AnimationModifiers, resourcepack/bedrock/BlockAnimationHandlerBedrock · studio/blender_textured.py | Algues et feu aux images 0, 24 et 48, graine stable |
| Modificateurs | Graphe de nœuds, positions et propriétés des blocs, biome, bruit et couleurs | absente | modifier/ModifierNodeRegistry:120, modifier/Modifiers, expression · studio/assets.py | Deux blocs identiques avec propriété ou biome différent |
| Éclairage | Lumière optionnelle, cache, addition de blocs lumineux, AO, UV de coins et subdivision | absente · éclairage de scène éditable seulement | lighting/BlockLightingCache, export/AmbientOcclusion, export/Mesh · studio/blender_scene_preset.py | Pièce scellée, torche et lumière du ciel, compter attributs par sommet |
| Entités enregistrées | Interface Entities, listes d’export, de simulation et de génération indépendantes. Présélection de cadres, tableaux, displays, porte-armure et entrées Hytale, dépendante des ressources | [Partial](HANDOFF/JAVA.md#equipment-and-motion). Seventeen type filters, [nine saved creature species](HANDOFF/JAVA.md#saved-creatures), visible frames, paintings, display transforms, wearable equipment, dyes and trims. Text omitted. | ui/EntityDialog:97,329, export/EntityExporter, entity · src/world/entities.rs | Compare rendered frames, paintings, equipped stands, mobs and duplicate suppression on a real save. |
| Génération | Images 0 à 1000, 24 i/s, graine 0, densité 1000, soleil 15. Budget sur volume × densité / (32³ × 1000) | absente | export/EntityExporter:306,364, resourcepack/bedrock/EntitySpawnerHandlerBedrock · src/main.rs | Rejouer deux fois la même graine puis modifier densité et soleil |
| Simulation et squelettes | Contrôleurs d’animation, IA, MoLang, hiérarchie, poses et transformations | Partial · saved poses, six stand pivots, optional salute, dropped-item loop, rigid skinning, idle and in-place walk cycles. No AI or entity generation. | resourcepack/bedrock/AnimationControllerBedrock, EntityAIHandlerBedrockEdition, entity, molang · studio/blender_textured.py | Déplacement, objet attaché, boucle, échantillonnage et vitesse |
| Texte et repères | Traductions, police et glyphes, points d’attache, génération de textures | absente | text, locators/PointLocators, export/GeneratedTextures · studio/assets.py | Panneau multilingue et repère attaché à un os |
| Ressources machine | Nombre de travailleurs dépend de la mémoire, cache et progression. Interface et export séparés | partielle · compact sur 1 à 4 fils de lecture, palettes locales et suivi par secteur. Un ou deux travailleurs en mode classique | export/Exporter:175, parallel/ThreadPool, Cache · src/blocks/compact/reader.rs, src/blocks/compact/section.rs, studio/tiled_export.py, native/src/studio/jobs.rs | Mesurer mémoire de l’arbre entier, puis dépasser une limite sans livrer de lot incomplet |

## Fichiers et intégrations

| Fonction | Comportement MiEx | Animatic Studio | Sources MiEx · Animatic Studio | Épreuve |
|---|---|---|---|---|
| Format intermédiaire | Registre des extensions miex et usd. Le convertisseur miex conserve le binaire, lecteur v3 et données de reprise versionnées | absente · JSON sectoriel propre | export/Converter:67,99, export/ExportData, export/Exporter · studio/tiled_export.py | Relire un .miex puis rejeter une version inconnue |
| USD | Scène maître, fichiers par secteur, matériaux, payloads, régions, variants proxy/render, subsets, instanciers, coordonnées et métadonnées. Sans usdcat, .usd ASCII observé | [Partial](HANDOFF/JAVA.md#usd-exchange) · single Z-up USDC stage, hierarchy, collection instances, relative PNGs and transform animation. No sector payloads or variants. | export/usd/USDConverter, export/usd/USDWriter · native/src/presets.rs | Charger le maître seul puis tous les payloads, contrôler unités, Y haut et temps |
| Matériaux | Cibles USD, MaterialX, JSON selon les gabarits actifs, préfixes et chemins portables. JSON non produit sans réseau approprié | Partial · Blender shaders, packed images, USD Preview Surface and optional MaterialX. Legacy Mix translation remains incomplete. | export/usd/USDConverter:2728, export/json/JsonMaterialWriter, export/materialx · studio/blender_textured.py | Déplacer le dossier, supprimer temporairement les packs d’une copie et rouvrir |
| Blender | Extension [MiExImport.py](https://github.com/BramStoutProductions/MiEx/blob/631e9fc2fde8c749bf59d4c3495492e62a83ef6c/extras/Blender/BlenderAddon/MiExImport.py) exige scene_materials.json. Choix proxy, render ou both. Échelle 1/16, limite 1000 images, normales plates, arrière-plan montré, masqué ou retiré | partielle · .blend autonome direct, fusion de rectangles et instances Geometry Nodes de blocs et de faces par secteur, ou assemblage classique. Rendu et animations différents | extras/Blender/BlenderAddon/MiExImport.py:313–442 · native/src/backend.rs, studio/blender_compact.py, studio/assemble_tiles.py | Même cadrage et détail, alpha, teintes, UV, matériaux, caméra et temps d’ouverture |
| Maya et Unreal | Scripts d’import Maya et Unreal 5.4/5.5, exemples par moteur | absente | extras/Maya/Maya_MiEx_Importer.py, extras/Unreal, extras/example_resource_packs · native/src/presets.rs | Import avec réseaux PBR et unités des deux cibles |
| OBJ et scène autonome | OBJ en entrée de modèles, aucune cible OBJ enregistrée dans Converter | vérifiée · sortie proxy OBJ propre à Animatic Studio et pont Blender testés, aucune équivalence USD implicite | resourcepack/java/ModelHandlerObj, export/Converter · src/export.rs, studio/test_pipeline.py | Relire indices aux frontières de section et comparer orientation |
| Console | Fichiers et entrée standard, commandes JSON, mode offline et autoquit. La commande export ajoute .usd puis active le bouton | partielle · CLI Rust, outillage Blender et ouverture native de fichiers, pas de protocole MiEx | commands/CommandRegistry, CommandSystem, CommandExport, MCWorldExporter · src/main.rs, native/src/main.rs | Vérifier les fichiers et les erreurs même si status=success |
| Diagnostics | Consultation bloc, biome, chunk, modèle, état précalculé, aperçu, versions, tags, packs et monde | partielle · inventaire, aperçu, terrain et flux de blocs | commands, preview/ChunkPreviewer · src/inventory.rs, src/terrain.rs, src/blocks.rs | Comparer les retours JSON avant et après déplacement du repère |
| Environnement | Dossiers, mises à jour, racines des lanceurs, logs, portable, préfixes, threads, réseau et génération. About et ReleasePanel | partielle · choix d’exécutables locaux et détection de chemins | Environment:81–135, ui/EnvironmentSettingsDialog, ui/AboutDialog, ui/ReleasePanel · native/src/backend.rs | Hors ligne sans client détecté, forcer le chemin puis vérifier les diagnostics |

### Comportements constatés sur le clone

- Compilation JDK 25.0.3 bloquée dans `launcher/LauncherSaveDir.java:43`. La classe concrète ne satisfait pas le contrat actuel de Launcher. Le banc d’essai ajoute les quatre méthodes manquantes sur une copie.
- `commands/CommandGetExportSettings` renvoie un succès même si `ExportBounds.toJson:809` échoue sur le type paramétré de disabledChunks. Les tests de classes enveloppes de toJson omettent les champs primitifs. La branche fromJson les accepte. Pour les essais, vérifier les bornes écrites dans le journal et l’USD.
- La première conversion a annoncé un succès avec des exceptions dans `materials/Materials.java:198` sur un type de nœud nul. Corriger le hachage sur copie et rechercher les erreurs avant de retenir un résultat.
- La pile de base seule a fourni un USD sans JSON de matériaux. La pile avec BlenderEEVEE, fournie dans extras, a produit ce JSON et permis l’import render. Le pack adapte notamment la gamme à sRGB et limite le nom des matériaux à 50 caractères.

## Inventaire des paramètres de configuration

Les valeurs ci-dessous décrivent [le JSON de base](https://github.com/BramStoutProductions/MiEx/blob/631e9fc2fde8c749bf59d4c3495492e62a83ef6c/builtin_files/base_resource_pack/miex_config_defaults.json), puis ConfigDefaults et Config quand la clé manque. Les nombres de listes précèdent la résolution des tags et les surcharges. Le lecteur est un point de contrôle, pas nécessairement le seul. Les options de la même famille partagent les tests de la matrice. Une déclaration sans consommateur trouvé reste à confirmer.

| Clé MiEx | Défaut | Point de contrôle MiEx | Animatic Studio | Contrôle ciblé |
|---|---|---|---|---|
| `liquid` | JSON × 2 | model/BlockState:100 | partielle | Observer une pente interrompue |
| `waterlogged` | JSON × 35 | world/Block:54 | partielle | Observer une pente interrompue |
| `transparentOcclusion` | JSON × 88 | model/BlockState:96 | partielle | Comparer faces visibles, normales et voisinage |
| `leavesOcclusion` | JSON × 10 | model/BlockState:97 | absente | Comparer faces visibles, normales et voisinage |
| `detailedOcclusion` | JSON × 98 | model/BlockState:98 | partielle | Comparer faces visibles, normales et voisinage |
| `noOcclusion` | JSON × 2 | resourcepack/java/BlockStateHandlerJavaEdition:85 | partielle | Comparer faces visibles, normales et voisinage |
| `bannedMaterials` | JSON × 1 | atlas/Atlas:162 | absente | Inspecter UV, marge et conflit de texture |
| `individualBlocks` | JSON × 11 | model/BlockState:99 | absente | Compter instances, objets et prototypes |
| `caveBlocks` | JSON × 155 | model/BlockState:101 | absente | Contrôler coupe, vide et coût de traversée |
| `randomOffset` | JSON × 35 | model/BlockState:102 | partial · compact adapter | Rejouer les mêmes coordonnées |
| `randomYOffset` | JSON × 5 | model/BlockState:103 | partial · compact adapter | Rejouer les mêmes coordonnées |
| `forceBiomeColor` | JSON × 1 | export/AnimatedBlock:295 | absente | Mesurer couleurs de frontière et attributs |
| `forceNoBiomeColor` | JSON × 3 | export/AnimatedBlock:319 | absente | Mesurer couleurs de frontière et attributs |
| `doubleSided` | JSON × 48 | model/BlockState:104 | partielle | Comparer faces visibles, normales et voisinage |
| `randomAnimationXZOffset` | JSON × 7 | model/BlockState:105 | absente | Comparer trois instants et la phase |
| `randomAnimationYOffset` | JSON × 3 | model/BlockState:106 | absente | Comparer trois instants et la phase |
| `lodNoUVScale` | JSON × 0 | model/BlockState:107 | absente | Comparer deux distances et l’échelle des UV |
| `lodNoScale` | liste vide | model/BlockState:108 | absente | Comparer deux distances et l’échelle des UV |
| `ignoreAtlas` | JSON × 1 | atlas/Atlas:164 | absente | Inspecter UV, marge et conflit de texture |
| `noFaceOptimisation` | liste vide | export/processors/FaceOptimiser:61 | partielle · liste exacte par identifiant de texture, 64 maximum | 152 132 surfaces contrôlées avec et sans exception pour la pierre |
| `separateMeshForBlocks` | liste vide | model/BlockState:110 | absente | Compter instances, objets et prototypes |
| `exportEntityAsBlocks` | 9 entrées | export/ChunkExporter:508 | absente | Compter instances, objets et prototypes |
| `lodPriority` | JSON × 11 | model/BlockState:109 | absente | Comparer deux distances et l’échelle des UV |
| `removeCaves` | false | export/ChunkExporter:1586 | partielle | Contrôler coupe, vide et coût de traversée |
| `fillInCaves` | false | export/ChunkExporter:246 | partielle | Contrôler coupe, vide et coût de traversée |
| `exportBlockAnimations` | true | export/ChunkExporter:478 | partial · compact adapter | Comparer trois instants et la phase |
| `runOptimiser` | true | export/ChunkExporter:1801 | partielle · import vers la fusion compacte, partitionnement de rayons non transféré | Contrôler la priorité du booléen global |
| `runRaytracingOptimiser` | true | export/ChunkExporter:1802 | partial · compact adapter | Comparer les surfaces et le partitionnement |
| `runFaceOptimiser` | true | export/ChunkExporter:1806 | partielle · import JSON et case dans Fusion par texture | Vérifier les quads avec la fusion désactivée |
| `raytracingOptimiserUseMeshSubsets` | true | export/processors/RaytracingOptimiser:541 | absente | Comparer les surfaces et le partitionnement |
| `fgFullnessThreshold` | 0.15 | export/ChunkExporter:1798 | absente | Comparer les surfaces et le partitionnement |
| `bgFullnessThreshold` | 0.01 | export/ChunkExporter:1798 | absente | Comparer les surfaces et le partitionnement |
| `chunkSize` | 16 | ExportBounds:174 | partielle | Compter secteurs et bord partiel |
| `defaultChunkSize` | suit chunkSize | Config | partielle | Compter secteurs et bord partiel |
| `biomeBlendRadius` | 8 | export/ChunkExporter:1015 | partial · compact adapter | Mesurer couleurs de frontière et attributs |
| `smoothBiomeColors` | true | export/ChunkExporter:1035 | partial · compact adapter | Mesurer couleurs de frontière et attributs |
| `removeCavesSearchRadius` | 4 | export/ChunkExporter:1676 | partial · compact adapter | Contrôler coupe, vide et coût de traversée |
| `removeCavesSearchEnergy` | 5 | export/ChunkExporter:1659 | partial · compact adapter | Contrôler coupe, vide et coût de traversée |
| `removeCavesSurfaceRadius` | 16 | export/ChunkExporter:1662 | partial · compact adapter | Contrôler coupe, vide et coût de traversée |
| `removeCavesAirCost` | 1 | export/ChunkExporter:1731 | partial · compact adapter | Contrôler coupe, vide et coût de traversée |
| `removeCavesCaveBlockCost` | 5 | export/ChunkExporter:1711 | partial · compact adapter | Contrôler coupe, vide et coût de traversée |
| `animatedTexturesFrameTimeMultiplier` | 1 | export/json/JsonMaterialWriter:288 | partielle | Comparer trois instants et la phase |
| `blockSizeInUnits` | 16 | export/ChunkExporter:1850 | partielle | Mesurer un bloc et son pivot |
| `blockCenteredXZOnOrigin` | true | export/ChunkExporter:1851 | absente | Mesurer un bloc et son pivot |
| `atlasMaxResolution` | 4096 | atlas/AtlasCreator:238 | absente | Inspecter UV, marge et conflit de texture |
| `atlasMaxTileResolution` | 256 | atlas/AtlasCreator:180 | absente | Inspecter UV, marge et conflit de texture |
| `exportVertexColorAsDisplayColor` | false | export/usd/USDConverter:1579 | absente | Mesurer couleurs de frontière et attributs |
| `exportDisplayColor` | true | export/usd/USDConverter:1579 | absente | Mesurer couleurs de frontière et attributs |
| `vertexColorGamma` | 1 | Config · lecture seule repérée | partial · compact adapter | Mesurer couleurs de frontière et attributs |
| `calculateAmbientOcclusion` | false | export/Mesh:462 | absente | Mesurer le coin ombré et une torche |
| `exportAmbientOcclusionAsDisplayOpacity` | false | export/usd/USDConverter:1636 | absente | Mesurer le coin ombré et une torche |
| `calculateCornerUVs` | false | export/Mesh:101 | absente | Relire les attributs aux coutures |
| `subdivideModelsForCorners` | false | export/ChunkExporter:619 | absente | Relire les attributs aux coutures |
| `renderGamut` | ACEScg | Config | absente | Mesurer couleurs de frontière et attributs |
| `memoryPerThread` | 1024 | export/Exporter:175 | absente | Mesurer le pic de l’arbre de processus |
| `forceDoubleSidedOnEverything` | false | model/BlockState:104 | partial · compact adapter | Comparer faces visibles, normales et voisinage |
| `minCubeSize` | -1 | resourcepack/java/ModelHandlerJavaEdition:162 | absente | Comparer faces visibles, normales et voisinage |
| `preventZFighting` | true | Config · lecture seule repérée | partial · compact adapter | Vérifier que le paramètre agit sur deux couches |
| `maxMaterialNameLength` | -1 | materials/MaterialWriter:93 | partial · compact adapter | Vérifier unicité après troncature |
| `useGeometrySubsets` | false | export/ChunkExporter:1816 | absente | Comparer les surfaces et le partitionnement |
| `useIndexedUVs` | true | export/usd/USDConverter:1484 | absente | Relire les attributs aux coutures |
| `useIndexedVertexColors` | true | export/usd/USDConverter:1580 | absente | Mesurer couleurs de frontière et attributs |
| `useIndexedNormals` | true | export/usd/USDConverter:1548 | absente | Relire les attributs aux coutures |
| `usePointInstancersForIndividualBlocks` | true | export/usd/USDConverter:703 | absente | Compter instances, objets et prototypes |
| `usePointInstancersForAnimatedBlocks` | true | export/usd/USDConverter:897 | absente | Comparer trois instants et la phase |
| `animatedBlocksPointInstancerTimeOffsetMergeRadius` | 6 | export/usd/USDConverter:990 | absente | Comparer trois instants et la phase |
| `useSinglePointInstancer` | true | export/usd/USDConverter:897 | absente | Compter instances, objets et prototypes |
| `individualBlocksOcclusionCulling` | false | export/ChunkExporter:479 | absente | Compter instances, objets et prototypes |
| `allowBlockAnimations` | true | export/ChunkExporter:478 | partial · compact adapter | Comparer trois instants et la phase |
| `animationFrameRate` | 24 | export/AnimatedBlock:203 | partial · compact adapter | Comparer trois instants et la phase |
| `animationStartFrame` | 0 | export/usd/USDConverter:263 | partial · compact adapter | Comparer trois instants et la phase |
| `animationEndFrame` | 24000 | export/usd/USDConverter:264 | partial · compact adapter | Comparer trois instants et la phase |
| `usdMetersPerUnit` | 1 | export/usd/USDConverter:260 | absente | Mesurer un bloc et son pivot |
| `defaultLocalisation` | "en_us" | resourcepack/ResourcePacks:672 | absente | Changer la langue du panneau |
| `fillWorldBorders` | false | export/ChunkExporter:411 | absente | Tester le dernier bloc généré |
| `calculateLighting` | false | export/ChunkExporter:285 | absente | Mesurer le coin ombré et une torche |
| `blockLightingAdditive` | false | lighting/BlockLightingCache:737 | absente | Mesurer le coin ombré et une torche |
| `moveTransparentFaces` | true | resourcepack/java/BlockStateHandlerJavaEdition:150 | partielle | Comparer faces visibles, normales et voisinage |

## Index des autres points d’entrée

Le registre [CommandRegistry](https://github.com/BramStoutProductions/MiEx/blob/631e9fc2fde8c749bf59d4c3495492e62a83ef6c/src/nl/bramstout/mcworldexporter/commands/CommandRegistry.java) contient 34 commandes. Leurs noms exacts permettent d’écrire les scénarios de reprise et de diagnostic sans inventer des boutons.

applyExportSettings, chunkPreview, createAtlases, downloadExampleResourcePacks, executeFile, export, extractModResourcePack, getActiveResourcePacks, getBakedBlockstate, getBiome, getBlock, getChunk, getEntityModel, getEnvironmentSettings, getExampleResourcePacks, getExportSettings, getHytaleVersions, getItemModel, getMinecraftVersions, getModel, getResourcePacks, getWorld, getWorlds, loadDimension, loadWorld, pbrGenerator, quit, reloadResourcePacks, resolveTags, setEnvironmentSettings, setActiveResourcePacks, updateBaseResourcePack, updateBaseResourcePackHytale, updateBuiltInFiles.

Les variables déclarées dans [Environment](https://github.com/BramStoutProductions/MiEx/blob/631e9fc2fde8c749bf59d4c3495492e62a83ef6c/src/nl/bramstout/mcworldexporter/Environment.java) se règlent aussi dans le dialogue d’environnement. MIEX_ENV_FILE choisit le fichier. Les threads UI valent 4 par défaut. Le mode portable, le mode hors ligne, l’écriture des textures générées dans la sortie et le contournement du contrôle de packs du monde sont initialement désactivés.

MIEX_HOME_DIR, MIEX_LOG_FILE, MIEX_LOG_FILE_ADD_DATETIME, MIEX_USDCAT_EXE, MIEX_RESOURCEPACK_DIR, MIEX_RESOURCEPACK_JSON_PREFIX, MIEX_RESOURCEPACK_USD_PREFIX, MIEX_ADDITIONAL_SAVE_DIRS, MIEX_MINECRAFT_ROOT_DIR, MIEX_MODRINTH_ROOT_DIR, MIEX_MULTIMC_ROOT_DIR, MIEX_TECHNIC_ROOT_DIR, MIEX_HYTALE_ROOT_DIR, MIEX_NUM_UI_THREADS, MIEX_PORTABLE_EXPORTS, MIEX_GITHUB_REPO, MIEX_OFFLINE_MODE, MIEX_STORE_GEN_TEX_IN_EXPORT, MIEX_GEN_TEX_RP_NAME, MIEX_BUILT_IN_FILES_SHOW_PROMPT, MIEX_SKIP_WORLD_RESOURCEPACK_CHECK.

[ModifierNodeRegistry](https://github.com/BramStoutProductions/MiEx/blob/631e9fc2fde8c749bf59d4c3495492e62a83ef6c/src/nl/bramstout/mcworldexporter/modifier/ModifierNodeRegistry.java) enregistre ces opérations. Leur exécution par un graphe compatible reste absente de Animatic Studio. Contrôler chaque famille avec un graphe minimal déterministe et un type d’entrée incompatible.

add, adjustHSV, and, cast, clamp, divide, equals, exp, exp10, getBiomeColor, getBiomeName, getBlockName, getBlockProperty, getBlockX, getBlockXYZ, getBlockY, getBlockZ, getFaceCenter, getFaceDirection, getFaceNormal, getFaceTintIndex, getTime, getVertexColor, getVertexPosition, getVertexTint, getVertexUVs, getW, getX, getXY, getXYZ, getXZ, getY, getYX, getYZ, getZ, getZW, getZX, getZY, greaterThan, greaterThanOrEquals, if, lerp, lessThan, lessThanOrEquals, log, log10, makeFloat2, makeFloat3, makeFloat4, match, max, min, multiply, noiseFloat, noiseFloat3, normalise, not, notEquals, or, pow, remap, setBiomeColor, setFaceNormal, setFaceTintIndex, setVertexColor, setVertexPosition, setVertexTint, setVertexUVs, subtract, switch.

## Lots et critères de sortie

- **Grandes cartes 0.7.1** · [mesures Windows et comparaison MiEx](export-071.md). La fusion contrôle les coins ordonnés, les UV et le matériau après résolution, et traite les feuilles à alpha binaire séparément de l’occlusion. L’estimation Rust reste indicative. Le flux ne réplique ni les instanciers USD ni le partitionnement pour lancer de rayons de MiEx.

- **1 024 secteurs en 0.7.0** · [fichier autonome, ouverture sélective et limites de mémoire](export-070.md). Le contrôle des surfaces compare deux modes de Animatic Studio. Aucune parité visuelle déduite avec MiEx.
- **Grandes sélections Java 0.6.9** · [comparaison avec MiEx](export-069.md) et [travail restant Java](feuille-de-route-java.md).
- **Filtres et fichier unique 0.6.8** · [essais, contrôles et limites](export-068.md).

0. **Carte 0.6.7** · [résultats de la navigation Windows et périmètre des tests](carte-067.md). Priorités ouvertes pour la carte, ligne de rive avec matériau du fond, interpolation des teintes, lecture des cavités et cas de limites de tuile.
1. **Assemblage et repère** · réalisé sur Windows. Rejouer les contrôles d’intégrité à chaque modification du pont ou du chargement des secteurs.
2. **Premier plan dans les presets** · import atomique des cases et sauvegarde native, tests Rust. Le contrôle final consiste à comparer les collections après un aller-retour via le menu.
3. **Densité des modèles avec packs** · subdivision également sur dépassement de faces dans Blender. Comparer les pièces et leurs origines. Mesurer séparément le coût des faces internes sous pack.
4. **Géométrie à qualité égale, lot distinct** · établir des scènes témoins avec liquide, coffre, tête, feuillage, dalle et coupe de secteur. Ne supprimer une face que si le modèle résolu du voisin prouve l’occlusion. Vérifier les textures alpha et les deux côtés de la coupe. Séparer durée de lecture, maillage et publication.
5. **Suite ouverte** · poignées au bloc, régions à paramètres distincts, reprise complète, biomes et modèles spéciaux, puis LOD et USD. Les instances statiques compactes existent dans Blender. Entités, animation et outils de packs restent des chantiers Java distincts. Aucune case « vérifiée » sur ces capacités sans fixture et rendu de référence.
