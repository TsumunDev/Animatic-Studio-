# Animatic Studio 0.6.9 · grandes scènes Java dans Blender

[Accueil](../README.md) · [Liste de travail Java](feuille-de-route-java.md) · [Parité MiEx](parite-miex.md) · [Relevés du banc](../benchmarks/qa-0.6.9/)

## Utilisation

1. Lance Animatic Studio 0.6.9 Windows. Garde bin et studio ensemble. Ouvre **Monde…**, choisis une copie fermée de la sauvegarde et vérifie la dimension Java, le client et l’ordre des packs.
2. Choisis les **Bornes…** en chunks inclusifs. Pour reproduire la grande sélection, X de 128 à 159 et Z de −48 à −17. Pour reproduire son repère, règle l’origine personnalisée sur X 2303, Y 185 et Z −512. La plage −64…319 est la hauteur intégrale de cet Overworld. Laisse la découpe désactivée pour conserver toute la hauteur d’une autre dimension.
3. Choisis **Blender (.blend)** puis **Textures Minecraft**. Laisse **Scène compacte · fusion des faces** et **Instancier les modèles répétés** cochés pour privilégier la taille du fichier. Décoche seulement la deuxième case pour obtenir des maillages directs par secteur. Le préréglage JSON conserve ces choix.
4. Si nécessaire, utilise [les filtres et les objets individuels](export-068.md). Marque le premier plan pour pouvoir masquer l’arrière-plan dans Blender. Aucun changement de résolution entre les deux groupes. Avec **Ouvrir Blender après l’export**, clique sur **Exporter…** et donne un nom neuf à la scène, hors du monde et des ressources.
5. Le fichier contient les images utilisées, ses collections et ses modèles locaux. L’affichage initial est **Solide / Texture**. Vérifie les transparences et les teintes en **Aperçu matériau**. Les secteurs se trouvent dans les collections Tile. Les blocs isolés ont leur propre pivot. Les répétitions sont pilotées par un modificateur Geometry Nodes sur les points de chaque secteur.

Le parcours compact lance une seule session de création Blender en arrière-plan. L’ouverture du fichier final est une action distincte. Il n’y a ni dossier de secteurs à conserver ni interpréteur Python externe à configurer pour ce mode. Décoche **Scène compacte** pour rétablir le parcours classique. **Blender par secteurs** reste adapté aux reprises partielles et aux sélections dépassant les budgets. Les versions 0.6.8 et 0.6.5 restent indépendantes.

## Ce qui est optimisé

- [La grille Rust](../src/blocks/compact/grid.rs) charge les sections non vides et applique les limites, exclusions, filtres et options de cavités. Les six voisins peuvent appartenir à des secteurs différents. Une coupe sans voisin reste ouverte. Le masque de cavités optionnel garde ses limites locales de la 0.6.8.
- Le lecteur Java existant [résout les modèles](../studio/compact_palette.py) une fois par état et combinaison. Il inspecte l’alpha réel des images. [Le moteur Rust](../src/blocks/compact.rs) choisit les variantes pondérées en coordonnées monde. Seuls les voisins dont les six côtés pleins opaques sont établis pour toutes les variantes peuvent occulter un autre bloc par ce mécanisme. Les faces inclinées et débordantes sont conservées. Les parois entre volumes identiques de fluide sont internes. **Conserver aussi les faces internes** inhibe ces retraits, ce qui peut dépasser les budgets.
- [La fusion](../src/blocks/compact/geometry.rs) groupe par état, variante, face et plan. Les rectangles couvrent uniquement des cases présentes. Seuls les carrés opaques unitaires à UV complètes répétables sont fusionnés. L’orientation et la répétition de la texture suivent les axes des arêtes. Les sous-images, transparences et superpositions décalées restent distinctes.
- Les répétitions partagent un prototype de même état, variante et masque de visibilité. Il faut au moins huit occurrences dans un lot pour créer un nouveau prototype. Les modèles présentant des faces fusionnables privilégient la fusion. Les blocs demandés séparément échappent au regroupement. Le transfert binaire par lots réutilise les sommets et conserve les UV par coin.
- [Le pont Blender](../studio/blender_compact.py) enregistre les prototypes et les positions. Geometry Nodes réalise les instances lors de l’évaluation du secteur pour limiter le coût des appels de dessin. La mémoire de la vue peut donc dépasser celle de création. Le fichier est d’abord vérifié dans un répertoire temporaire puis publié sans remplacer de fichier existant.
- Le moteur utilise serde 1.0.230 et serde_json 1.0.157 pour décoder la palette typée et bornée. crc32fast 1.5.6 reproduit le tirage déterministe de l’ancien lecteur de packs. Ces trois dépendances déjà présentes dans le projet ou en transit sont sous licence MIT ou Apache-2.0. NumPy est fourni avec Blender. Aucun code de MiEx distribué dans Animatic Studio.

**Plafonds.** 4 096 chunks, 49 152 sections de 8 Kio, 8 192 états, 512 combinaisons par état, 96 Mio de palette transférée, 15 packs en plus du client, 128 secteurs marqués, 8 192 objets individuels, 48 millions de faces avant fusion, 10 millions stockées et 4 millions de positions instanciées. Les 2 048 prototypes au maximum sont complétés par des maillages directs si nécessaire. Au-delà des budgets bloquants, l’export échoue explicitement. Les limites portent sur les données du moteur. Elles ne garantissent pas un plafond de RAM du processus Blender.

## Mesures Windows · Java 26.3

Copie fermée du monde de 4 096 chunks, dimension minecraft/overworld, version de données 5023. Le banc 3D couvre les mêmes **1 024 chunks** dans les deux outils, X 2048…2559, Z −768…−257, Y −64…319 inclus. Origine réelle (2303,185,−512), secteurs de 2 × 2 chunks. Ni LOD ni retrait ou remplissage des grottes, ni animation de blocs, ni entités. Client 26.3 pour Animatic Studio et base de cette version avec BlenderEEVEE pour MiEx. L’optimiseur MiEx est actif. Les réglages de la [commande](../benchmarks/qa-0.6.9/miex-commands.json) et ceux du [journal](../benchmarks/qa-0.6.9/miex-settings.txt) diffèrent pour l’origine recalculée par MiEx. Animatic Studio a repris la valeur du journal.

Windows 11, Ryzen 5 7535HS, 31,32 Gio de RAM, Blender 5.3.1. GPU disponible RTX 2050 et Radeon intégrée, adaptateur réellement utilisé non identifié. Un export par configuration. Des traitements Blender se sont chevauchés sur cette machine, notamment un export classique déjà en cours. Les intervalles sont indicatifs. L’ouverture va du lancement au premier dessin observé par le script. Le parcours compte 35 dessins, dont 30 intervalles mesurés après amorçage, vue orthographique Solide / Texture de 1 048 × 683 pixels en rotation. Les temps ne prédisent ni le rendu final ni une navigation dans une autre vue.

| Mesure | Fusion + instances | Fusion seule | Témoin Animatic Studio sans les deux | MiEx render |
|---|---:|---:|---:|---:|
| Export jusqu’au .blend | 32,86 s | 39,94 s | 41,31 s | 169,06 + 79,55 s |
| Pic résident de création observé | 1,52 Gio | 1,54 Gio | 1,77 Gio | 1,25 puis 3,38 Gio |
| Taille compressée | 119 883 920 o | 196 469 130 o | 216 557 476 o | 165 788 773 o |
| Faces stockées | 3 538 984 | 6 821 094 | 8 138 893 | 5 122 735 |
| Images / matériaux | 228 / 247 | 228 / 247 | 228 / 247 | 241 / 236 |
| Maillages enregistrés | 717 | 256 | 256 | 14 880 |
| Ouverture, première passe | 15,13 s | 13,30 s | 16,57 s | 28,82 s |
| Images/s, première passe | 11,50 | 17,38 | 15,61 | 7,08 |
| Médiane / p95 en ms | 88,05 / 92,96 | 56,75 / 64,00 | 63,13 / 71,29 | 144,63 / 153,57 |
| Pic résident de la vue | 3,27 Gio | 3,04 Gio | 3,38 Gio | 5,63 Gio |

**Deuxième passage de la vue.** Dans l’ordre du second passage, fusion seule 16,61 s à l’ouverture puis 12,06 images/s avec 2,94 Gio de pic, fusion et instances 16,54 s puis 10,44 images/s avec 3,19 Gio, MiEx comprimé 27,40 s puis 8,42 images/s avec 5,54 Gio. Les deux passages placent la fusion seule en tête de ces parcours. La dispersion est importante. Il n’y a pas de mesure en conditions isolées ou de moyenne statistique sur plusieurs cartes.

**Taille et fluidité.** Les deux réglages produisent 6 821 094 quads après évaluation. La fusion économise 1 317 799 quads. Les 809 849 instances utilisent 461 prototypes. Le fichier par défaut économise 44,6 % par rapport au témoin Animatic Studio et 27,7 % par rapport à la copie compressée MiEx. Le mode fusion seule privilégie la navigation sur ce terrain. Il est plus lourd que la référence MiEx. Les chiffres de stockage ne représentent pas la quantité de détail visible.

Le chronométrage MiEx reprend la production USD du banc précédent et la conversion par l’extension vers le .blend non compressé de 1 352 944 259 octets. La recompression de la copie sous Blender est hors chronométrage. La taille, l’ouverture et la navigation de la colonne MiEx portent sur cette copie compressée. Le moteur Rust seul a atteint environ 170 Mio échantillonnés sur le mode par défaut. La création complète comprend Blender et son interpréteur. La phase de préparation et de palette dure 7,06 s, le transfert et la construction 16,18 s puis la sauvegarde et la publication 2,88 s. Le temps global inclut aussi le démarrage et la fermeture.

## Contrôles de détail et limites

- Les 8 138 893 faces unitaires du témoin ont été retrouvées dans le fichier compact après expansion dans Blender. Aucun des 256 secteurs ne diffère. La [comparaison](../benchmarks/compact_surface.py) évalue Geometry Nodes, redivise les UV répétées en unités et conserve les doublons. Elle vérifie les quatre coins ordonnés avec XYZ et UV arrondis au dix-millième, la clé de matériau avec teinte et l’empreinte des images intégrées. La comparaison par secteur porte sur le même moteur de visibilité, elle ne valide pas à elle seule le choix des faces occultées.
- [Réouverture](../benchmarks/compact_validate.py) des deux scènes complètes, repère XYZ et bornes, indices des modèles, UV présentes, compte des quads évalués, images intégrées et aucune bibliothèque externe liée. Aucun fichier de texture manquant signalé. Les 256 secteurs sont dans la scène.
- Neuf chunks à origine (2344,64,−648) avec et sans regroupement, 114 343 faces unitaires comparées sans écart. Le test d’intégration de l’application a aussi isolé six coffres ou crânes avec leurs pivots et coordonnées, vérifié le refus d’écrasement et comparé les deux réglages d’instances.
- Quatre chunks avec le pack GXOverride, 74 313 faces unitaires comparées sans écart. Le premier essai perdait 216 faces d’herbes inclinées marquées cullface up. Après restriction du masquage au plan du bloc, les 20 736 faces grassrise du fichier 0.6.8 correspondent aux positions, UV et images de la 0.6.9. Le reste des surfaces internes diffère du mode classique.
- Les matériaux, l’alpha, les teintes fixes, les fluides, les blocs particuliers et les choix d’occlusion diffèrent de MiEx. Les alertes debug_cube_fallback, unsupported_fluid_height_flow et unsupported_waterlogged_fluid_overlay restent présentes. Les liquides occupent encore des volumes unitaires et les textures animées utilisent une image. L’équivalence visuelle avec MiEx reste à vérifier par rendus de référence. Aucun classement général à qualité égale.
- Les deux projets Cargo passent fmt, check, test, clippy tous targets avec avertissements bloquants et build release verrouillé. 109 tests Rust courants et cinq contrôles sur données locales lancés séparément. Python a validé 49 tests, un test de lien symbolique ignoré. Le lanceur et la fenêtre 0.6.9 ont affiché le monde de 4 096 chunks. Les clics manuels sur toutes les commandes et l’ouverture automatique depuis la boîte d’enregistrement restent à valider. [Détail des contrôles](../benchmarks/qa-0.6.9/tests.txt).

## Reproduire sur des chemins de test neufs

Sous PowerShell depuis Animatic Studio, fournir les variables $blender, $jar, $world, $out et $pack. Garder les sorties en dehors de la sauvegarde et des ressources. Les chemins du banc sont locaux. Les scripts de vue ferment le processus qu’ils utilisent. Toujours les exécuter dans une nouvelle instance.

~~~powershell
$engine = (Resolve-Path releases/0.6.9/bin/geonexis-studio.exe).Path
$bridge = (Resolve-Path releases/0.6.9/studio/blender_compact.py).Path
$base = @('-b','--factory-startup','--disable-autoexec','--offline-mode','--python-exit-code','1')
$selection = @('128','-48','159','-17','--origin','2303','185','-512','--side','2','--scene-preset','raw','--y-range=-64,319')
& $blender @base --python $bridge -- $world "$out/compact.blend" @selection --geonexis $engine --assets $jar
& $blender @base --python $bridge -- $world "$out/direct.blend" @selection --geonexis $engine --assets $jar --no-instances
& $blender @base --python $bridge -- $world "$out/temoin.blend" @selection --geonexis $engine --assets $jar --expanded
& $blender @base "$out/compact.blend" --python benchmarks/compact_validate.py
& $blender @base --python benchmarks/compact_surface.py -- "$out/temoin.blend" "$out/compact.blend"
$start = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()/1000
& $blender --factory-startup --disable-autoexec --offline-mode -p 25 25 1280 800 "$out/compact.blend" --python-exit-code 1 --python benchmarks/viewport.py -- "$out/compact.viewport.json" $start
~~~

Pour la petite zone, remplacer la sélection par `145 -42 147 -40 --origin 2344 64 -648 --scene-preset isometric`. Pour GXOverride, utiliser `135 -33 136 -32 --origin 2160 0 -528 --scene-preset isometric --pack $pack`. Chaque zone a son répertoire de résultats. L’option de banc `--expanded` neutralise la fusion et les instances après le même calcul de visibilité. Pour isoler la végétation, lancer `benchmarks/verify_overlay.py` dans Blender avec les deux scènes en arguments puis `--grass-only`.

### Référence MiEx

Clone local 631e9fc2fde8c749bf59d4c3495492e62a83ef6c. Les [adaptations sur copie privée et limites du banc](parite-miex.md#comportements-constatés-sur-le-clone) restent applicables. JDK 25.0.3, classes compilées dans $classes, bibliothèques du clone dans $libs, home de test $homeTest, packs préparés dans $rp. Adapter uniquement les chemins d’entrée et de sortie du [fichier de commandes](../benchmarks/qa-0.6.9/miex-commands.json) avant utilisation. Le journal des paramètres réellement exportés fait foi pour le décalage. Le clone n’écrit pas de .blend natif. Son export USD passe par l’extension Blender en variante render, puis un enregistrement avec les textures incorporées.

~~~powershell
$env:MIEX_BUILT_IN_FILES_SHOW_PROMPT='false'
& $java -Xmx6g '-XX:ActiveProcessorCount=6' -cp "$classes;$libs/*" nl.bramstout.mcworldexporter.MCWorldExporter -offlineMode -homeDir $homeTest -rpDir $rp -skipWorldResourcePackCheck -cli -cliAutoQuit -commandFile $commands
& $blender @base --python benchmarks/import_miex.py -- "$out/miex/scene.usd" "$out/miex.blend"
& $blender @base "$out/miex.blend" --python benchmarks/compress_reference.py -- "$out/miex-comprime.blend"
~~~

Réutiliser la commande de vue avec le fichier comprimé et une nouvelle destination JSON. Les temps d’export proviennent du démarrage jusqu’à la fin du processus. Échantillonnage Windows des ensembles de travail toutes les 90 à 100 ms et lecture de PeakWorkingSet64. Le total simultané Blender et Rust est échantillonné. Le pic par processus inclut les crêtes intermédiaires. Le pic de la vue inclut le chargement. Aucune mesure de VRAM.
