# Geonexis · feuille de route Minecraft Java

[Current handoff](HANDOFF.md) · [Mesures Windows](export-071.md) · [Matrice de parité MiEx](parite-miex.md)

## Current studio order

**Director decision • 20 December 2026.** Geonexis connects the director's creative tools around a Minecraft animatic. Codex is the conversational workspace. The native studio owns the visible project, staging, camera and timing decisions. Blockbench remains the model and rig editor. Blender remains the production and final rendering application. Keep detailed editing and finishing external. No fixed 30 fps target. Measure responsiveness at a stated quality.

[Complete implementation sprint](SPRINT-STUDIO.md) · [Current evidence and next action](HANDOFF.md#studio-151--plateau) · [Fresh conversation prompt](RESTART-STUDIO.md)

**Read this table first.** It supersedes the older delivery sequence as a priority list. The A–I labels refer to sections of one sprint. They are not promised release numbers. Preserve verified work, including the optional FilmCraft proof. Resume with the first unresolved result. An external dependency only blocks the work that needs it.

| Order | Result for the director | Baseline and next gate |
|---|---|---|
| [A · Library](SPRINT-STUDIO.md#a-project-library-and-daily-interaction) | Manage a project without hunting through folders | 1.4.6 separates pack names and controls and identifies the winner in conflict results. Physical mixed-display acceptance remains open. |
| [B · Codex and MCP](SPRINT-STUDIO.md#b-shared-context-and-mcp) | Ask for a camera proposal, edit manually and keep control | 1.5.1 adds the selected skeleton and reviewed root and joint edits in a single key. Check in a new chat and on an imported actor. Next verify source compatibility and reviewed shot changes. |
| [C · Java fidelity](SPRINT-STUDIO.md#c-minecraft-fidelity-from-the-same-scene-data) | Judge the real Minecraft opening, pose and silhouette | 1.5.1 adds adjustable cast shadows to the pilot previews. Compare dry openings against Java, then tackle multipart models, block lighting and waterlogged shapes. |
| [D · Stage](SPRINT-STUDIO.md#d-direct-manipulation-and-cameras) | Manipulate actors and cameras directly in the viewport | 1.5.1 adds local axes, yaw, uniform scale and optional ground following. Check physical input and DPI changes. Next work on camera paths and independent aspect variants. |
| [E · Blockbench](SPRINT-STUDIO.md#e-blockbench-actors-and-motion) | Replace one authored model while preserving approved shots | Test a versioned external edit, pivot and clip comparison, attachment remapping, equipment fit, poses and contact |
| [F · Animatic](SPRINT-STUDIO.md#f-animatic-timing-and-sound) | Reorder a shot knowing exactly what moves | Explicit action ownership, contact cues, annotations and overlapping temporary audio. Verify one-frame edits and long playback |
| [G · Terrain](SPRINT-STUDIO.md#g-terrain-continuity-and-welt) | Revisit a set at different story moments | Retain accepted versions and compare patches. J40 remains an external two-tile trial. Confirm that “Wild” means Welt before expanding the bridge |
| [H · Blender](SPRINT-STUDIO.md#h-production-handoff-and-return) | Open the matching production shot and bring back a preview | Fresh and continuity copies exist. Prove camera parity, manual edit preservation, per-shot return and stale detection |
| [I · Optional exchanges](SPRINT-STUDIO.md#i-other-tools-and-outputs) | Connect verified audio, effects, edit and image tools | Preserve the still review. Test animated handoff and independent outputs only after the native animatic and Blender loop |

### Proposed 2.0 acceptance for New World

Use one closed Java snapshot, one authored Blockbench actor, a prop and six shots at 24 fps. Pick the terrain after writing. A previous pilot can guide lighting without fixing the geography. Keep the same editable project throughout the [sprint exercise](SPRINT-STUDIO.md#end-to-end-exercise). Record each source revision, the approved frames and the result after reopening. These are proposed release criteria, pending a director run.

| In sprint order | Evidence required for the first production sequence |
|---|---|
| A | Open a fresh map on two display scales, resolve a pack conflict and reopen after moving the project. Compare two set versions. Account for every actor outside the crop without moving an intentional entrance. Recover a previous revision on a copy. |
| B | From a new chat, identify the active shot, frame and rig. Compare a camera, a gesture and a cut proposal. Invalidate an old proposal with a manual edit, revoke access and reconnect. |
| C | Match the Java camera at a doorway, connected fence, bank and waterline. Check transparency, pack priority, biome colour and lighting. List every visible substitution. Require a reviewed reference for the affected shot. |
| D | Track a moving actor with an editable camera path. Repeat a local rotation and ground move across a display change. Reopen separate landscape and portrait framings. |
| E | Reimport a texture, clip and renamed joint. Compare pivots, equipment, hand contact and feet. Resolve links explicitly and keep the original performance playable. |
| F | Move a cut one frame around frame 168. Keep the voice cue fixed, overlap ambience and a footstep, and show which keys follow a reordered shot. Undo and replay after reopening. |
| G | Extend the same bank by one adjacent tile with a stable origin. Compare the seam, retain local edits and restore the old set. Qualify Welt separately on two real tiles if used. |
| H | Match the first, contact and final frames in a Blender copy. Change a light there, update one camera and retain the light. Return a preview keyed by shot, frame, aspect and revision. Change the shot and flag the stale preview. |
| I | Reopen the Windows package without source overrides. Verify backup, interrupted work and rollback. Export an identified review with its media and timebase and reopen it in the chosen review tool. |

Keep automatic rig solving, comprehensive coverage of unseen blocks, a full editing suite and additional connectors outside the first acceptance run. Record failures against A–I here and in the handoff. A tool advertised by a host still needs a successful operation on the chosen project.

**Validation scene.** Revisit a river, direct an actor and a fox, move a cut around a fixed sound, change a Blockbench model, preserve a hand-edited Blender light and return a preview. Restart both the desktop and Codex. The project must explain what changed and which shot is active. See the [full exercise](SPRINT-STUDIO.md#end-to-end-exercise) and [design decisions](SPRINT-STUDIO.md#decisions-for-a-real-design-session).

## Historical qualification and Java backlog

The earlier targets below are retained for traceability. Checked work means the documented subset was exercised. A historical executable path identifies the measured build and may require a separate rebuild. Keep only the current studio, one known working predecessor and the independent Java baseline installed in the active release folder.

## 0.7.1 Rivage · P2 scope

The requested P2 controls are available for compact Java scenes. The broader J milestones below also cover other formats and rendering work. See the [usage guide](utilisation.md#rivage-settings-in-the-compact-textured-exporter) and [verification report](export-071.md).

| Area | Available | Remaining validation or scope |
|---|---|---|
| J17 water | Variable corner heights, flow UVs, lava, waterlogged overlays and slab limits | Complex submerged shapes and pack-specific flow orientation |
| J19 biomes | 3D quart samples, corner colours, pack colormaps, adjustable mixing, deterministic plant offsets | Custom biome rules missing from the client, swamp noise and comparison with Minecraft pixels |
| J23 caves | Two radii, energy, air and solid costs, combined hiding and filling | Compare winding cross-sector tunnels against MiEx and test missing neighbours |
| J21 materials | Double-sided display, layer separation, name limit, gamma, alpha threshold and emission | General PBR generation, gamut conversion and arbitrary pack shaders |
| J20 animation | Java texture timelines, variable duration, interpolation, phase, speed, FPS and frame interval | Animated block transforms, atlas packing and entity animation remain separate |
| J01–J06 navigation | Per-object frustum checks, bounded temporary arrays and staged activation | Document cold transitions at equal coverage. No frame rate gate. |

## Calendrier proposé

Java 1.0 is the local baseline after user acceptance of the Faune workflow. The table keeps the original J01–J35 targets, including unverified fidelity cases. [Studio 1.1 development](#codex-scene-memory-and-welt) covers J36–J40. Local checks and human acceptance are recorded separately.

| Version cible | Ce que l’utilisateur pourra faire | Critère de passage | Travaux |
|---|---|---|---|
| **0.7.1 · mémoire et diagnostic** | Connaître le coût estimé de l’export avant de lancer Blender, distinguer la scène stockée de la vue active et choisir le partage de géométrie. | Sur 512², comparer trois modes sans écart de surface. Sur 1 024², mesurer l’ajout et le retrait des zones, les pics RAM et le p95 à couverture égale. Documenter les estimations manquées et les arrêts. | J07, J29, J35 |
| **0.7.2 · exports interrompus** | Reprendre un calcul compact après annulation ou panne et choisir un répertoire de travail. | Interrompre en cours de calcul, redémarrer et comparer les surfaces au témoin. Refuser les secteurs périmés si monde, origine, packs ou options changent. Vérifier le nettoyage après réussite. | J07, J14, J29 |
| **0.7.3 · carte et sélection** | Garder une carte réactive pendant les déplacements, sélectionner au bloc et retrouver l’origine dans les dimensions atypiques. | Tester zoom et déplacement rapides, changement de dimension et de pack, coordonnées négatives et coupe au milieu d’un chunk. Contrôler que la dernière sélection seule détermine l’export. | J08 à J12, J27 |
| **0.8.0 · eau et biomes** | Exporter des pentes d’eau, des blocs immergés et des teintes cohérentes entre carte et scène. | Comparer des rives, escaliers immergés et transitions de biome aux frontières de chunks, avec et sans pack. Rejouer le même cadrage dans MiEx et Minecraft. | J10, J17, J19, J34 |
| **0.8.1 · filtres et occlusion** | Affiner les exclusions, les objets individuels et le traitement des grottes, du verre, des feuilles et des formes partielles. | Vérifier les deux côtés de chaque coupe, les cavités traversant deux secteurs, la priorité des exceptions et la conservation des faces visibles dans le fichier rouvert. | J18, J22, J23 |
| **0.8.2 · ressources et matériaux** | Diagnostiquer les conflits de packs et mieux restituer les modèles complexes, l’alpha, l’émission et les textures animées. | Inverser les packs et vérifier l’image réellement embarquée. Contrôler variantes, rotations UV, premières et dernières images, transparence et absence de scintillement. | J15, J16, J18, J20, J21, J26, J33 |
| **0.9.0 · régions et LOD** | Enregistrer plusieurs régions avec paramètres indépendants et activer volontairement une représentation allégée pour naviguer. | Recharger les préréglages, vérifier les chevauchements et les origines. Sans LOD, retrouver le détail du témoin. Avec LOD de vue, vérifier le rendu à pleine qualité. | J13, J14, J24, J25, J27 |
| **0.9.1 · entités et animation** | Choisir les entités, objets équipés, poses, mouvements et animations de blocs à exporter. | Tester listes autorisées et exclues, pivots, cadence et reproductibilité des images. Vérifier qu’aucune simulation n’est lancée implicitement. | J30 à J32 |
| **0.9.2 · USD et échanges** | Exporter une scène USD structurée et retrouver les réglages nécessaires à une reprise. | Réouvrir les références, instances, matériaux et transformations dans les logiciels cibles. Comparer les axes et l’échelle au fichier Blender. | J27 à J29 |
| **1.0 · qualification Java** | Utiliser un parcours documenté et reproductible sur des cartes de tailles et de styles différents. | Rejouer la matrice fonctionnelle et publier les écarts restants. Comparer 512², 1 024² et une carte avec packs sur plusieurs passages comparables. Signaler toute configuration hors budget. | J06, J34, J35 et écarts de la matrice |

**0.7.3 local candidate.** [Map and selection](utilisation.md#map-and-selection) covers launcher folders, saved map points, interrupted reads, palette refresh, exact compact crops and fixed surface anchors. [Reproduction and remaining checks](HANDOFF.md#map-and-selection) include tall dimensions and the Java 26.3 map. Legacy Anvil conversion, arbitrary POI records and a ceiling cutaway remain open.

**0.8.0 local candidate.** [Water and biomes](HANDOFF.md#water-and-biomes) covers Java stair voids and a river crossing two chunks with different biome colours. The map and compact scene read the same water colour field. The [MiEx probe](HANDOFF.md#rivage-shoreline-comparison) compares 479 shared water columns. Minecraft and MiEx visual comparisons, pack-specific stair models and other complex submerged shapes remain open.

**0.8.1 local candidate.** [Filters and occlusion](HANDOFF.md#filters-and-occlusion) covers family exceptions, individual objects, partial opaque boundaries, glass and two tunnels across a sector seam. General tag rules, arbitrary block entities and long cave networks still need work.

**0.8.2 local candidate.** [Texture priority](HANDOFF.md#texture-priority) records overlapping PNGs and checks which bytes and animation settings survive a pack reorder. Wider model, overlay, emission and PBR coverage remains open.

**0.9.0 development.** [Regions and viewport relief](HANDOFF.md#regions-and-viewport-relief) covers independent settings, optional aligned origins and a temporary coarse background in Blender Solid view. Small render controls cover Workbench, Cycles and warmed EEVEE. Variable LOD by distance, block-specific priorities, UV preservation and cold EEVEE reproducibility remain open.

**0.9.1 local candidate.** [Equipment and motion](HANDOFF.md#equipment-and-motion) extends [saved anchors](HANDOFF.md#saved-entity-anchors) with wearable shells, dyes, trims, frames, paintings, transformed displays, held items and optional keyframes. The stand has six pivots. Wind affects individually exported plants. [Saved creatures](HANDOFF.md#saved-creatures) covers nine species, native Blender bones, rigid skinning, held gear and optional idle and walk cycles. Additional species, real equipped stands, arbitrary pack controllers and simulation remain open.

**0.9.2 local candidate.** [USD exchange](HANDOFF.md#usd-exchange) covers portable textures, foreground and background, optional animation and MaterialX, Blender reimport and desktop selection replay. The companion shot layer uses one relative payload with content variants. The [skin probe](../benchmarks/check_mob_usd.py) checks pose and equipment trajectories. Per-region streaming, efficient terrain instancers and additional target applications still need work.

**1.0 local baseline.** [Windows reference cuts](HANDOFF.md#java-qualification) compare three full export and reopen passes per case and report the remaining Java fidelity gaps. Four closed 26.3 saves also cover the [creature sample](HANDOFF.md#saved-creatures). Resource tests used a 26.4 client. A genuine 26.4 save is still required for that qualification.

## Recette 0.7.1

[Résultats et limites](export-071.md).

1. **Mesurer avant de modifier.** Partir de la [recette de reprise](HANDOFF.md). Fixer le témoin 512² en vue entière et le témoin 1 024² à 64 secteurs. Relever au moins trois passages par mode avec la même vue. Séparer lecture Rust, construction Blender, sauvegarde, premier dessin et navigation.
2. **Tester les seuils.** Comparer les modèles seuls, les faces répétées et les maillages directs par famille de blocs. Évaluer le coût du nœud de réalisation, les appels de dessin et la mémoire rendue après masquage. Garder la version actuelle tant qu’un gain reproductible à géométrie identique n’est pas établi.
3. **Afficher une estimation honnête.** Présenter les hypothèses, les limites et l’incertitude avant export. Proposer le premier plan quand le coût estimé devient élevé. Ne retirer aucun secteur et ne changer ni hauteur ni qualité sans choix explicite.
4. **Livrer avec la preuve.** Conserver les mesures même en cas d’arrêt. Un changement de réglage par défaut exige des contrôles de surface, de ressources, de mémoire et de fluidité. Publier séparément l’écart à MiEx et le gain par rapport à Geonexis 0.7.0.

## Suivi des fonctions Java

La liste a été ouverte en 0.6.8 sur la référence MiEx `631e9fc2fde8c749bf59d4c3495492e62a83ef6c`. Une case ouverte peut contenir un premier sous-ensemble livré. La matrice précise ce qui a été vérifié.

### Un fichier Blender à pleine résolution

- [x] J01. Réduire les démarrages de Blender, les fichiers temporaires et les copies entre secteurs. Vérifier la réouverture sans les fichiers de travail.
- [x] J02. Calculer en Rust les faces visibles aux frontières de chunks et de secteurs. Conserver les coupes, les faces transparentes et les voisins dont la forme reste inconnue.
- [x] J03. Fusionner les faces texturées coplanaires compatibles. Interdire tout étirement, changement de sens UV, perte de teinte, mélange de matériaux ou fusion de surfaces superposées.
- [x] J04. Partager la géométrie des modèles répétés par instances. Respecter les variantes pondérées, l’orientation et la possibilité de manipuler les objets demandés individuellement.
- [x] J05. Borner le pic mémoire et transférer les maillages par lots compacts. Conserver l’origine XYZ, les collections, les images intégrées et les alertes.
- [x] J06. Comparer la grande zone Java de 512 × 512 blocs à MiEx, en hauteur complète. Relever temps, pic mémoire, taille, ouverture, fluidité, géométrie et écarts de rendu.
- [ ] J07. Ajouter progression, annulation sûre, reprise après interruption, estimation du coût et choix du parallélisme en fonction du budget mémoire.

#### État en [0.7.1](export-071.md)

- **J07 et J29.** Le journal gx2 restitue la géométrie Rust des secteurs terminés après validation. La lecture Anvil choisit 1, 2, 4 ou 8 travailleurs selon la RAM Windows et le processeur. Tester la saturation du disque, les mutations de packs et la pression mémoire sur une autre machine. Le temps de relecture de grille et la reconstruction des objets Blender restent à réduire.
- **J35.** Sur 1 536 × 1 024, l’exploration rapprochée atteint 18,51 images/s avec masquage temporaire hors champ, contre 9,07 dans le même cadre entier et 12,11 en panorama. Le regroupement des petits rectangles conserve leurs UV. Le 1 024² atteint 19,26 images/s à 5,44 Gio de pic RAM. Continuer à cibler 21,15 en gardant la réduction de RAM. Profiler les pauses de grand déplacement et la mémoire GPU partagée.
- **J20, J28 et J35.** Partitionnement spatial optionnel inspiré de MiEx, jusqu’à quatre lots par secteur. Les deux cadrages Cycles CPU sur 256² donnent des résultats contrastés. Étendre le test à de grands rendus sans charge concurrente avant de recommander l’option. Rivage adds an optional texture timeline. The default still uses the first frame.
- **J13 et J14.** Lots de régions indépendantes, JSON local et ajout d’une région MiEx à la fois. Fichiers distincts, chevauchements conservés. Une scène unique à régions ordonnées avec exclusions croisées et cellules désactivées reste à faire.
- **J18 et J23.** Les 159 faces de substitution des pots décorés ont disparu sur les six régions. Vérifier visuellement les motifs et le col contre le client. Étendre le décodage ciblé à d’autres entités de blocs. Comparer les filtres de grottes sans les activer dans un banc à qualité constante.

#### État en [0.7.0](export-070.md)

- J05 et J07. Lecture ordonnée sur un à quatre fils, palettes locales, progression par secteur et annulation avant publication. La reprise du flux compact, l’estimation avant lancement et l’adaptation à la RAM disponible restent à faire.
- J35. Les faces répétées complètent les prototypes par bloc. Deux densités et le maillage direct sont sélectionnables. Contrôle de surface sur 512², carte entière exportée sur 1 024². Le coût de l’évaluation Blender reste élevé quand tous les secteurs sont visibles. Les groupes de 8 × 8 secteurs sont activables indépendamment. Il reste à mesurer la mémoire GPU.
- Modèles spéciaux. Pose assise de la statue de golem en cuivre, avec choix de la texture selon l’oxydation. Contrôler le rendu et compléter les autres poses.

#### Portée des cases cochées en 0.6.9

[Mesures et procédures Windows](export-069.md) pour le client 26.3 et le pack d’herbes. J02 couvre les voisins opaques complets et les fluides unitaires du moteur actuel. Les formes partielles, les coupes d’un réseau de cavités et les cas de packs restants relèvent de J17, J22 et J23. J03 et J04 portent sur la conservation des surfaces Geonexis et les modèles statiques. La fusion seule et la fusion avec instances sont sélectionnables. J05 borne les données de travail Rust sans garantir un plafond global de mémoire de Blender. J06 mesure la grande sélection et relève les différences de rendu connues. La comparaison visuelle à qualité égale est encore ouverte.

- [ ] J34. Construire une scène de référence commune pour les rendus MiEx et Geonexis. Comparer les coupes de secteurs, les surfaces derrière les vitres, les feuillages de packs, l’eau et les modèles complexes, puis les temps en cache froid et chaud, avec un seul banc actif.
- [ ] J35. Tester les instances par famille et densité en fonction du coût mémoire et du temps de dessin, avec la même géométrie finale. Conserver un choix manuel et documenter les écarts par machine.

## Monde, carte et sélection

- [ ] J08. Bibliothèque multi-lanceurs, dossiers supplémentaires, versions Anvil anciennes, conversions d’identifiants et diagnostics des versions de données.
- [ ] J09. Dimensions personnalisées, hauteurs non standard, coordonnées négatives, navigation vers joueurs et points d’intérêt.
- [ ] J10. Carte avec couleurs des vrais modèles, teintes lissées par biome, eau et fond des rivières, ombrage sans coutures, aperçu sous plafond à hauteur choisie.
- [ ] J11. Priorité aux tuiles visibles, interruption des requêtes obsolètes, pause et reprise, invalidation après changement de packs ou de monde.
- [ ] J12. Poignées de sélection au bloc, alignement facultatif aux chunks, origine automatique centrée et altitude du sol.
- [ ] J13. Régions multiples nommées, activation et ordre, exclusions croisées, régions à paramètres distincts, grille des cellules désactivées et premier plan.
- [ ] J14. Préréglages complets, pile de packs par identifiant, lecture des paramètres d’un export et réouverture contrôlée de la sélection.

## Packs, apparence et fidélité

- [ ] J15. Installation et maintenance des ressources client, extraction de mods, tags, filtres et overlays de packs, conflits et invalidation des caches.
- [ ] J16. Modèles Java composites, parents et variantes, rotations UV verrouillées, géométrie OBJ de packs et connexions OptiFine CTM.
- [ ] J17. Liquides à hauteur variable, surfaces inclinées, écoulement, blocs immergés et transitions entre chunks.
- [ ] J18. Coffres doubles, variantes et têtes, lits, panneaux avec texte, bannières composites, pots, cartes, livres, cloches et autres modèles spéciaux pilotés par NBT.
- [ ] J19. Couleurs par sommet et teintes des biomes en 3D, tables de couleurs personnalisées, rayon de mélange, décalages déterministes des plantes.
- [ ] J20. Atlas avec marges, répétitions et exclusions, animation des textures, temps des images, interpolation et déphasage.
- [ ] J21. Matériaux PBR, génération de cartes auxiliaires, alpha, émission, gamut, gamma, transparence, double face et prévention des scintillements.

## Paramètres avancés et export

- [ ] J22. Groupes de blocs configurables par tags, exceptions par matériau, occlusion détaillée des formes partielles, feuilles et verre, traitement explicite des bords.
- [ ] J23. Recherche de grottes paramétrable en rayon, énergie et coûts, remplissage et masquage combinables, continuité entre secteurs.
- [ ] J24. Optimisation des groupes pour le lancer de rayons, seuils premier et arrière-plan, sous-ensembles et regroupement par matériau.
- [ ] J25. LOD explicite, centre et emprises, priorité par bloc, échelle UV et verticale, affichage léger indépendant du rendu final.
- [ ] J26. Éclairage du monde et des blocs, lumière additive, occlusion ambiante, subdivision des angles et UV de coin.
- [ ] J27. Échelle des blocs, conventions d’axe, précision des grands repères, indexation des normales, couleurs et UV, métadonnées et noms.
- [ ] J28. Export USD hiérarchique, références, payloads, variantes et instanciers, MaterialX, paramètres de reprise, validation dans les logiciels cibles.
- [ ] J29. Interface de commande structurée, rapports par phase, inspection bloc/biome/modèle, profils de mémoire et répertoire de travail configurable.

## Entités et animation

- [ ] J30. Entités sauvegardées et filtres de types, cadres, tableaux, porte-armures, displays, objets équipés, composants et NBT.
- [ ] J31. Squelettes, poses, mouvements, génération et simulation déterministes, séparation des listes d’export et de simulation.
- [ ] J32. Animation de blocs, cadence et plage d’images, instanciation déphasée et autorisations de packs.
- [ ] J33. Modificateurs de modèles et de couleurs, expressions, bruit, repères, localisation, glyphes et textures générées.

## Codex, scene memory and Welt

**1.1 development status.** [The installed build and reproduction commands](HANDOFF.md#studio-11) cover J36–J39 locally. Two stdio sessions and a native project window can share a draft. The compact immediate-mode UI uses squared controls, blue selection highlights and adjustable side panels. The [Welt bridge](../integrations/welt/README.md) implements the manual J40 route. Keep its external editor trial open until adjoining tiles and seam appearance are compared. No global connector configuration is required for Java exports.

**Workflow.** Open a series project in Geonexis, connect Codex over a local Model Context Protocol (MCP) server and ask it to find a filming location. In a later conversation, ask for the next stretch of the same river east of the previous shot. Both the desktop map and Codex should show the previous footprint, candidate extensions, their overlap and estimated cost. Export the chosen area to a new Blender file with the same coordinate system and resources.

### First milestone · scout and export from existing Java worlds

- [x] **J36. Local map access for Codex.** Expose approved worlds, dimensions, coverage, bounded map images and terrain queries through a Rust MCP server over stdio. Start read-only. Use [Tools::world_info](../native/src/backend.rs) and the [selected dimension's region directory](../native/src/studio/jobs.rs) with [Atlas::tile and Atlas::preview](../src/terrain/atlas.rs). The Tools methods map_tile and preview are test-only. Share the [map raster](../native/src/map.rs), coordinate conversions and colour rules with the desktop. Return coordinates and scale with each image. Show proposed selections and, once J37 exists, previous footprints on the map. Treat names, signs and pack text as data. Limit access to registered IDs and configured roots.
- [x] **J37. Persistent filming locations.** Save a versioned local project record shared by the UI and connector. Link series, episode, scene, shot and named location to a stable world ID, source revision, dimension, inclusive X/Z chunk bounds, Y crop, origin, scale, ordered pack IDs, export settings, thumbnail and output revision. Keep a history of successful exports and a separate draft selection. Restore the location in a fresh Codex session without relying on chat memory. Flag changed worlds or packs before reuse. Keep private paths and world data local.
- [x] **J38. Adjacent selections and continuity.** Search by terrain, biome, altitude, water and distance from a saved location. Offer cardinal extensions with an explicit overlap in chunks, or reuse the same area. Rank candidates using map evidence and show missing chunks. Preserve the parent origin and the [Minecraft to Blender transform](../studio/blender_compact.py). Distinguish intentional overlap for camera coverage from geometry to include once in a combined scene. Test negative coordinates, a river crossing a seam and a missing neighbour. Never switch worlds to fill a gap silently.
- [x] **J39. Controlled Blender export.** Share the [region planner](../native/src/studio/regions.rs), [cost estimate](../native/src/estimate.rs) and compact job runner between Rust UI and MCP. Extract the UI-bound operations into a common service. Return a preview and a plan ID tied to the exact world revision, selection, resources and settings. On an export request, revalidate that plan, report progress, support cancellation and safe resume, and return a versioned `.blend` and manifest. Retry the same job without creating a duplicate. Advance the last exported shot only after the file is validated. Reject stale plans, arbitrary commands and writes outside the project output root. Never overwrite an earlier take.

**Acceptance example.** Start with a synthetic shot spanning chunks X −8…−1 and Z 0…7. Restart both clients. An east extension of equal size must select X 0…7, or X −1…6 with one chunk of overlap. Both clients must agree on the source, bounds and footprint. A shared landmark must retain its Blender position. Cancel the second export, verify the first remains the reference, then resume and reopen both files. A different series using the same shot name must have independent history.

### Second milestone · one workspace for terrain creation and export

- [ ] **J40. Optional Welt / WorldPainter integration.** Keep Geonexis as the Rust project browser and export UI. Associate a trusted Welt project with a location. Let users open its terrain editor, publish a selected area into a fresh staging directory, inspect it on the Geonexis map and export it through J39. Keep the editable `.world`, generated Java snapshot and Blender takes separate. Surface changes as new terrain revisions. Existing saves must remain usable without Welt.

**Feasibility review at [Welt a99140d2](https://github.com/Ruralpainter857/Welt/tree/a99140d2e8fd49fdbcebb7801407c98768e71d88).** Welt retains a [Java 17 Swing editor and optional Rust libraries](https://github.com/Ruralpainter857/Welt/blob/a99140d2e8fd49fdbcebb7801407c98768e71d88/BUILDING.md). Its [command-line export](https://github.com/Ruralpainter857/Welt/blob/a99140d2e8fd49fdbcebb7801407c98768e71d88/WorldPainter/WPCore/src/main/java/org/pepsoft/worldpainter/tools/Export.java#L64-L65) requests the whole world. Use that path only on a small trusted fixture. A selective adapter must pass [WorldExportSettings](https://github.com/Ruralpainter857/Welt/blob/a99140d2e8fd49fdbcebb7801407c98768e71d88/WorldPainter/WPCore/src/main/java/org/pepsoft/worldpainter/exporting/WorldExportSettings.java) with exactly one dimension and an explicit tile set. Keep the adapter separate from the MCP server. Review [Welt licensing](https://github.com/Ruralpainter857/Welt/blob/a99140d2e8fd49fdbcebb7801407c98768e71d88/LICENSE) before reusing or bundling code.

**First integration test.** A [Welt tile](https://github.com/Ruralpainter857/Welt/blob/a99140d2e8fd49fdbcebb7801407c98768e71d88/WorldPainter/WPCore/src/main/java/org/pepsoft/worldpainter/Constants.java#L33) covers 128 × 128 blocks, equal to one aligned 8 × 8 chunk sector. Export two neighbouring tiles straddling zero, including any required generation margin. Wait for successful completion, verify the Java data version and [Anvil layout](../src/world.rs), then crop to the requested bounds. Compare heights, water, biomes, trees and the shared edge with a joint export. Test cancellation, an occupied destination and a missing tile. Never publish an incomplete snapshot. Only consider embedding the editor after measuring this workflow and identifying editing operations that still require switching windows.

## Local production studio

**Confirmed long-term experience.** Codex hosts the conversation on one display. The native Rust studio on the other shows the work and lets the director edit it at any time. The director owns the script, staging, framing and storyboard. The local MCP connection is scoped to studio operations. It needs no screen capture, pointer control, keyboard input or desktop automation. Blender and ArtCraft should run behind the studio for routine work, with direct access to the editable source for learning or manual adjustments. The eventual product name, architecture and release schedule remain open. The storyboard design is approved. [Rivage recovery](#start-with-a-reliable-export) remains a regression check. Follow the [current studio order](#current-studio-order).

### Direct a scene on two screens

1. **Scout a place.** Register a closed, pre-generated Java world once. Codex can load that approved source into the active project by ID. Start overhead, then inspect the same area from a distant isometric angle. Preserve the selected footprint and a shared landmark while rotating. Label a surface-only preview and show missing chunks. Inspect actual 3D geometry before trusting occlusion, overhangs or camera clearance.
2. **Prepare the set before dividing the scene into shots.** Mark where the action happens, where actors enter and what must stay visible. Try changing a mountain silhouette or adding trees within a mask. Show the difference in both views. The director can adjust, accept or discard the draft. Keep the original save untouched and retain the accepted set revision across scenes.
3. **Find the cameras on that set.** Place rough cameras and actor markers for the whole scene. Capture framing, aim, projection, field of view or orthographic scale, aspect ratio and world transform. A scouting view can become a shot only when explicitly chosen. Moving around the set leaves saved cameras alone.
4. **Build the storyboard from those cameras.** Use real preview frames as editable cards. Attach action, notes, duration, motion, sound and references. Reorder and play the scene. When a camera changes, refresh the affected card while preserving the director's notes. Estimate the union of shot coverage, movement and lighting margins per set before exporting. Flag uncertain coverage.
5. **Produce and review in the studio.** Prepare the Blender set with its named shot cameras, frame ranges, actors, mobs and animation references. Return previews, renders, audio and cuts to the same scene. Allow the director to open Blender at the current shot, optionally automatically after export. Check for manual edits before the next refresh. Test other export formats independently for camera, rig and material fidelity.

**Proposed interaction.** Share the selected project, scene and revision. Give each viewer a separate inspection camera. “Show me” brings a proposal into the studio. An optional follow mode tracks the agent's viewpoint until the director starts navigating. “Here” refers to the director's current selection or marker, including its revision. An incoming result based on an older selection stays available for comparison and cannot replace a manual change. Distinguish a quick preview from a finished render and show pending work, cancellation and failures in context.

**First interaction test after Rivage.** On an approved save, show a proposed footprint in the open studio from Codex. Manually shift the selection before an older preview finishes. Ask Codex to read the new bounds. The user selection must win, the older result must be labelled, and no desktop input or source writes may occur. Next, reproduce this exchange in isometric view and pin two candidate cameras before trying a full production. This needs neither a terrain editor nor a finished animation engine.

### Studio 1.2 · Plateau

The [native project library, interactive terrain and camera workflow](utilisation.md#project-library-and-3d-stage) now run in the Windows development build. Keep the compact ImGui-style controls across the library, map, stage and camera tools. The desktop uses egui and wgpu. The stage opens the selected Java blocks in 3D, displays a separate movable monitor and stores named, lockable camera revisions. A new Blender copy carries cameras from the scene. See the [local checks](HANDOFF.md#studio-12--plateau).

### Studio 1.3 · Storyboard

The Windows development build now shares one 24 fps sequence between **Planche**, **Animatique** and the 3D camera monitor. See the [editing guide](utilisation.md#storyboard-and-animatic) and [verification notes](HANDOFF.md#studio-13--storyboard). Shot cameras are revision snapshots. Refresh a shot explicitly after reframing. A cue can follow its shot or stay pinned to an absolute frame. Preview renders can replace camera images while preserving the edit.

### Studio 1.4 · Scene

The [set and actor inspector](utilisation.md#sets-and-actors) adds a scene layer to the same 24 fps edit. The two live views share animated geometry. Each storyboard thumbnail and cut preview samples its own frame. Imported rendered previews continue to take precedence in the player. Directors can key translation, yaw, bone offsets and clips, inspect pivots, attach props, publish a location set revision and load it into another scene.

[Studio 1.4.1 · Atelier](HANDOFF.md#studio-141--atelier) adds client and pack textures, Java skins, a versioned Blockbench shelf, numeric animation curves, a surface brush and a Blender continuity copy with a hidden candidate. The map and stage share an adjustable bar and palette. Open areas include full block-state geometry in the preview, arbitrary material graphs and controllers, independent output framing, per-control pins, camera and timeline operations over MCP and automatic source relocation.

### Cut and review

The first review package pairs a video EDL with a shot manifest at 24 fps. The [FilmCraft check](../benchmarks/check_review.py) reopens a separate still project, verifies each cut and detects later edits against saved file hashes. Moving media and edit ownership belong to optional track I.

### Visual direction

**Advanced tool windows.** The director also cited KSA's developer windows. The working reference is Kitten Space Agency and the [Dear ImGui and ImPlot bindings in BRUTAL](https://github.com/ahwootech/BRUTAL#readme). Apply this reference to on-demand tools. Try a compact, movable camera inspector with aligned numeric fields, drag adjustment, direct entry and collapsible groups. Keep the shot visible during edits. Hide diagnostic plots until requested. Evaluate the interaction in the existing Rust UI before considering dependencies.

**Director's clarification.** The previous mockups establish the workflow only. Their styling is not approved. Use the [Typewriter documentation](https://docs.typewritermc.com/docs/home) as a reference for hierarchy and the [editor layout](https://docs.typewritermc.com/docs/getting-started/layout) for navigation, selection and contextual editing. Keep the native Rust direction and Cascadia Code. Palette, iconography and spacing remain open.

**Exploration.** In the [second animatic study](architecture/storyboard/Animatique-study.png), a collapsible scene tree and a contextual inspector flank the footage. The default review view shows a shot strip. Selecting a cut should reveal the precise timing controls and optional audio tracks. Avoid repeated framed panels, permanent shortcut legends and decorative status badges. Review the interface with a long sequence and collapsed panels before adopting a style.

### Project home and progressive controls

**Confirmed direction.** Open on a visual project library inspired by the FilmCraft and Photoshop start screens. Recognisable rectangular thumbnails lead straight to each project. Keep the studio quiet and immersive by default. Detailed controls belong behind a contextual “Avancé” disclosure, with room to customise the workspace.

**Proposed home.** Show recent, pinned and all known projects, search, open and create. Read cached thumbnails and lightweight metadata without loading the worlds. “Reprendre” restores the last workspace and selection. On the stage, restore the scene, free viewpoint, monitored camera, playhead and loop, paused. Offer a way to locate missing sources. Keep episodes and shots inside their project.

**Proposed customisation.** Let the director pin individual controls such as camera aperture into the compact inspector. Collapsing advanced settings keeps their values and indicates non-default overrides. Store panel layout and pins as local preferences, separate from project data. Resetting the workspace or sharing a project must leave creative settings intact. Test this by reopening a shot on a second profile with a different layout and checking the same framing and aperture.

### Live stage and camera monitor

**Confirmed rendering target.** The native 3D view serves an animatic. Use the registered Java textures and state-specific geometry. Assess visibility, orientation, occlusion, pivots and contact against the same camera. Label any approximation that can change staging. Prioritise camera framing, actor placement, silhouettes, sight lines, contact and exact cut timing. Blender produces the finished images. Geonexis can display those renders alongside the preview. Advanced real-time shading is outside the target.

**Director's preference.** Walk or fly through the set while characters keep performing. Place a camera from the current viewpoint and see the frame immediately. Use a restrained near-black desktop interface with Cascadia Code. Keep conversation in Codex. Local Windows use comes first, with possible distribution to friends.

**Layout proposed for discussion.** Give the free view most of the window. Pin a movable shot monitor to it. Keep the scene tree and selected camera settings together on the right, with a compact timeline below. A focus mode hides tools and tracks while retaining playback and the monitor. Keep selection and playhead indicators legible. The accent colour is open. Test the type at multiple Windows display scales. The two static concept views use an illustrative set and invented actors.

**Proposed controls.** Space plays or pauses both views at the same instant. Loop a range while scouting. C creates a new camera from the free view without altering the cut. Double-click the monitor to inspect the shot full size, then return to the exact scouting position. Tab toggles focus mode. Editing a saved camera and adding a shot to the storyboard are separate actions. Keep a locked shot unchanged during navigation, including when a new candidate arrives via MCP.

**Later feasibility test.** Evaluate one short performance once per scene time and draw it from two viewpoints. Check poses on pause, seek and loop, compare framing with a Blender reference and measure frame times and memory with one and two views. Start from the current native eframe UI. Compare rendering backends before committing to a change. Keep preview quality explicit. Evaluate a portable Windows package separately from project sharing, with MCP off by default and the [Cascadia Code license and copyright](https://github.com/microsoft/cascadia-code/blob/main/LICENSE) included if bundled. These are proposals beyond the read-only scouting test.

### Start with a reliable export

**0.7.2 development · recovery.** The [compact worker](../tests/cli/compact_recovery.rs) handles forced stops and broken pipes. The [native recovery test](../native/src/compact.rs) now checks an in-place pack edit, a missing chunk on a private copy, a shifted origin and disabled fusion. Each produced zero reused sectors. Restoring the original inputs allowed reuse and the reopened scene matched a clean export. The [footer test](../native/src/studio/ui/recovery_test.rs) exercises cancellation with pointer events. Injected storage failures cover the journal marker, mesh payload, footer and [final publication](../studio/tests/test_compact_recovery.py). Director validation, real volume pressure and full-detail navigation remain open. See the [current handoff](HANDOFF.md#rivage-recovery).

Keep the Java milestones above. Prioritise recovery, selection, fidelity and repeatable costs before widening the product. Demonstrate a closed save → selection → estimate → interrupted export → verified resumed scene on Windows and Blender 5.3.1. Change a pack, origin or source between attempts and reject stale reuse. Compare the reopened result with a clean export, including a shoreline, foliage and a sector seam. Keep the MiEx gaps visible in the [parity matrix](parite-miex.md). Qualify a newer Java save and matching client separately from the 26.3 benchmark.

| Experiment | Why try it | Evidence required |
|---|---|---|
| Predict the next camera positions and prefetch within a byte budget | [Navigation](../studio/blender_navigation.py) currently anticipates rotation and narrows the arc after jumps. A known camera path can prioritise actual upcoming sectors. | Replay the four stops and a continuous travel in both directions. Count missing visible objects during motion, stalls and peak dedicated and shared GPU memory. Preserve visible geometry before speculative work. |
| Choose meshes, bundles or instances by family and sector | [Bundles](../src/blocks/compact/bundles.rs) favour saved points. [Geometry Nodes](../studio/blender_compact.py) still realise visible instances. The panorama exposes this cost even with perfect prediction. | Time evaluation and drawing separately. Vary one family at a time. Check repeated UVs, corner colours, normals, alpha and light on the same cameras. Keep authored visibility and full render detail. |
| Reuse unchanged sectors between adjacent takes | The [recovery journal](../src/blocks/compact/checkpoint.rs) identifies a whole request and grid. A second selection is a different request. | Compare against a clean export. Include all contributing neighbours, palette, resource order, transforms and settings in reuse decisions. Fall back to recomputation for uncertain dependencies. Test a changed tree on the edge. |
| Calibrate the [estimator](../native/src/estimate.rs) with bounded terrain samples | Equal chunk counts can hide very different geometry and material costs. | Show ranges and record prediction errors on unseen coasts, forests and builds. Separate file size, export time, first view, full view and render memory. Warn when the sample is unrepresentative. |

Use the [Rivage protocol and raw data](export-071.md) for paired, alternating runs at 512², 1,024² and 1,536 × 1,024. Record cold and warm runs, failed loads, median FPS, p95 frame time, peak RAM and GPU memory. Compare at equal coverage, camera, appearance and resolution. Report stalls separately. Count an explicit lightweight preview separately from full detail. The two 512² measurements per file are repeats in initial mode.

### One project across tools

Use stable IDs for universe, production, season, episode, scene and shot. A standalone photo or short can start from a location without an episode. Let a scene refer to multiple locations and a location appear in multiple productions. Separate a location's identity from its terrain revision, the state of the set at a story event, and each camera take. A pinned reference, last successful export and draft are distinct. Resolve “last time” against the referenced shot, show its pinned take and flag ambiguity if there is no clear match.

**Proposed ownership.** A shared Rust library handles selection, estimates, project records and jobs outside the UI. Prioritise the open desktop workflow. Scouting with the window closed can follow later. Use a single local writer per project with revision checks for changes, including from the desktop. Keep an agent proposal separate from an unsaved user selection. Reject stale writes after manual edits. Keep the original save read-only. Bind writes to an approved operation and destination. Expose status and cancellation by job ID. Never accept arbitrary shell commands, Python or unrestricted paths over MCP. Keep direct Java export usable without a production project or an AI service.

**Scouting.** Rank potential beaches, mountains, forests and waterways using height, slope, biome, water and distance. Show evidence, resolution and missing data. Trace connected water and confirm at higher detail before describing a river bend. Require structure evidence or a human marker for a village. Save camera direction, horizon and landmarks alongside the footprint. A new search can ask whether a ridge hides an entrance from the selected camera.

### Terrain options for J40

| Option | Useful scope | Main trade-off |
|---|---|---|
| Separate Welt editor, Java snapshots | First test for world creation, sculpting, water, biomes, vegetation and structures | Additional export time and storage. Confirm seam behaviour and the actual Java data version. |
| Native controls with an external Welt worker | Repeat selected operations from the Rust map, sharing masks and previews | Requires a versioned adapter, error handling, cancellation and ownership of undo. |
| Link selected Welt Rust libraries | Evaluate a specific height, brush or raster kernel against a fixture | Packed buffers, Java ordering and GPL obligations. The libraries do not provide the whole editor. |
| Implement selected operations in stable Rust | Non-destructive layers for paths, banks, clearings, protected areas and structure placement | Need deterministic replay, undo, boundaries and before/after inspection. Start with set dressing on a copy. |
| Embed Swing or replace the full editor | Consider only if measured editing friction justifies the scope | Two UI lifecycles or a long reimplementation of tools, themes, import and export. |

At [the reviewed Welt revision](https://github.com/Ruralpainter857/Welt/tree/a99140d2e8fd49fdbcebb7801407c98768e71d88), Java owns editable tiles, layers, undo and world export. The seven Rust packages include generation, render and export kernels plus JNI bindings. The 26.1 platform specifies export data version 4786. Test the actual files with target clients. Only accept trusted editable projects because WorldIO reads serialized Java objects. Treat imports from a save as terrain reconstructions until structures, caves and block entities have been compared. Review [GPLv3](https://choosealicense.com/licenses/gpl-3.0/) before linking or distributing components.

### Storyboard and animatic workspace

**Studio 1.3 development · design references.** [Planche mockup](architecture/storyboard/Storyboard.png) · [Animatique mockup](architecture/storyboard/Animatique.png). Use two views of one sequence inside Storyboard. Switching between “Planche” and “Animatique” keeps the selected shot and playhead. Share shot IDs, camera links, durations and notes. Keep the detailed finishing tools in Montage.

- **Planche.** Reorder thumbnails with a short action line, framing and duration. Select a shot to edit its camera link, staging notes, movement arrows and temporary sound cues. Annotations stay out of playback. Jump to the camera on the stage and refresh the thumbnail without losing notes.
- **Animatique.** Show the current frame above a strip sized by shot duration, with optional voice, effects and ambience tracks. Selecting a cut opens “Raccord” with the outgoing and incoming frames. Loop across the cut and roll it by one or five frames while preserving the pair's total duration. Respect available source handles and keep locked sound cues at their timeline positions.

**Acceptance scenario.** The static bridge mockups show six shots over 18 seconds at 24 fps. Cut from the travelling shot to the foot insert at 00:00:07:00. The outgoing frame is 00:00:06:23. Move the cut one frame earlier with the creak locked. The sound should now follow the cut by one frame, and the remaining sequence should stay in place. These example shots are independent of any production script.

**Implementation sequence and local checks.** The visual and listening trial on the director's workstation remains open.

1. [x] Save and reopen a sequence with stable shot IDs, linked camera revisions, durations in frames, notes and cached stills. Reordering two shots preserves their attachments.
2. [x] Implement Planche and a stage round trip. A camera refresh only changes the selected shot's snapshot and derived preview. Verify the feel of reframing by hand.
3. [x] Play the same sequence in Animatique. Keep the playhead across workspace changes. Support held shots, movement between two compatible camera views and local Blender PNG previews.
4. [x] Implement the two-frame cut inspector, loop, locked audio and review markers. The six-shot Vallée fixture exercises the bridge timing, one-frame roll, undo and reopening. The Windows scratch player uses one voice. Check audible latency separately.
5. [x] Expose project-scoped reads and draft revisions through MCP. This existing endpoint covers the project draft only. Storyboard revisions are checked independently on local save.

### From storyboard to delivery

These are milestone goals. See the [Studio 1.4.1 verification notes](HANDOFF.md#studio-141--atelier) for the delivered scope. The first short production test can run on an existing save independently of J40.

1. **Storyboard and animatic.** Follow the [scene-first workflow](#direct-a-scene-on-two-screens). Start with a held frame and duration per shot. Add key poses or a motion preview where timing depends on movement. Play the entire cut with temporary audio, including shots still represented by one image. Keep the same shot IDs, notes and timing when refreshing previews or substituting Blender frames. Read an existing studio timeline where compatible. Preview landscape and portrait independently.
2. **Editable set and cast · Studio 1.4.1 development.** Link versioned terrain collections into one working Blender set per location. Keep manual cameras, lighting, actors and props separate. A new export updates a candidate terrain collection only. Reuse Blockbench models, rigs and clips by version. Verify pivots, scale, contact frames and attachments after reopening. [VoxelVision](https://www.voxel-vision.com/) could supply schematic assets from Blender models after compatibility and usage checks.
3. **Optional delivery.** Approve the animatic in Geonexis with shot durations, trims, markers and audio cues. Hand off a versioned cut to FilmCraft and keep one active owner of the detailed edit. Detect manual changes before relinking. Keep SoundCraft stems and EffectCraft passes aligned by frame. Use a verified local CLI or MCP per tool. Preserve native projects and external dependencies. Review the full animatic, then each scene with its neighbours.
4. **Outputs.** Produce a film, a separately framed short, a standalone still or a layered PhotoCraft thumbnail. Track the source take, camera, language, image range and mix. Identify affected outputs before regenerating anything. Never publish automatically.

**First end-to-end proposal.** Use two shots on one river bend, one actor and a single contact sound. Play both shots as timed stills, then preview movement around the contact. Compare the last frame before the cut and the first frame after it with Blender. Check framing, occlusion, actor pose and the sound cue against the same frame numbers. Flag missing geometry or unsupported poses before approving the shot. Reopen the project in a fresh conversation, extend the bank east, preview the cut and prepare a still. Move only the portrait camera. The landscape, sound, original terrain and manual edit must survive. Then change the contact timing and identify which audio cues and cuts need review. Measure time to first playable preview and time from feedback to corrected playback alongside Blender FPS.

## Règles de validation

Une case cochée précise le périmètre prouvé. Les limites s’inscrivent à côté du résultat. Pour chaque lot, vérifier une petite scène lisible, une zone à coordonnées négatives, les variantes de packs pertinentes et le chemin réellement disponible dans l’application. Tout mode qui réduit la qualité doit rester explicite et désactivé au départ. Preserve worlds, project files and exports. Keep the three builds described in the current retention policy. Record historical measurements independently.
