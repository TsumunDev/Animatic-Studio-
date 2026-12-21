# Animatic Studio 0.6.8 · décider du contenu et ouvrir une seule scène

[Accueil](../README.md) · [Parité MiEx](parite-miex.md) · [Navigation et mesures de la carte](carte-067.md)

## Parcours Windows

1. Lance Animatic Studio 0.6.8 puis **Monde…** sur une copie Java fermée. Choisis la dimension et confirme le client Java et les packs. La première ligne des packs a priorité.
2. Sélectionne à la souris ou via **Bornes…**. Les X/Z du cadre sont en chunks. **Ctrl+clic** retire un secteur de toute hauteur. Un second Ctrl+clic sur la même case le rétablit. La taille du secteur se règle dans **Réglages avancés**. Les volumes restent en coordonnées absolues si le cadre change. Une exclusion rognée au bord reste limitée à son rectangle initial.
3. Choisis **Blender (.blend)** et les textures. Dans **Réglages avancés → Contenu de l’export**, précise les filtres. La mention « filtres actifs » remplace le libellé de ce bouton quand un réglage est actif. Les réglages de carte ne réduisent pas le détail 3D.
4. Laisse **Ouvrir Blender après l’export** coché. Clique sur **Exporter…**, choisis un nom de fichier neuf en dehors de la sauvegarde et des ressources. Par exemple, pour `Village.blend`, réserve aussi le nom `Village.secteurs`. Si l’export passe par des secteurs, ce dossier reste disponible pour la reprise. Le fichier final contient ses images et ses objets locaux. Il peut être ouvert sans ce dossier.
5. Pour reprendre des secteurs, utilise **Ouvrir des secteurs…** sur le dossier avec `manifest.json`. Choisis toutes les cases, le centre, le premier plan ou une sélection manuelle. Donne un nouveau nom au résultat. Les filtres de production ne s’appliquent pas rétroactivement. Les matériaux d’un ancien lot restent distincts afin de conserver les éventuelles retouches.

## Réglages effectifs

| Contrôle | Effet et limites |
|---|---|
| Familles à retirer | Eau et bulles, lave, feuilles, bois bruts, herbes, fleurs, plantes aquatiques, lianes, neige, glace, verre, minerais, bedrock, feux, rails, torches et lanternes. La liste est définie par les identifiants vanilla dans [rules.rs](../src/rules.rs). Retirer l’eau ne retire pas un escalier waterlogged. |
| Garder uniquement / Retirer | Noms exacts, par exemple `oak_log, minecraft:chest, mod:lampe`. Le préfixe par défaut est minecraft. Maximum 256 entrées par liste. La liste vide laisse passer tous les types. Les familles cochées peuvent ensuite en retirer. Les conflits explicites de listes sont refusés. |
| Volumes XYZ | Jusqu’à 16 boîtes inclusives, en blocs, dessinées en rouge sur la carte. **Ajouter la sélection** reprend le cadre et la plage Y active. Modifie ensuite les six coordonnées. Le mode intérieur, en turquoise, conserve l’union des boîtes dans le cadre. Pour un détourage exact, laisse le cadre de chunks autour de la boîte. |
| Comme de l’air | Décoche pour laisser les cubes opaques retirés occulter les faces adjacentes quand le moteur sait établir cette occlusion. Coche pour montrer la coupe. Le mode intérieur expose toujours la coupe. En présence de formes inconnues, le mode conservateur peut déjà laisser les faces visibles. |
| Cavités | Masquer les parois donnant sur des poches fermées ou remplacer leur air par de la pierre. Modes exclusifs, inactifs au départ. Six voisins, halo, bords inconnus ouverts, au plus 256 chunks avec halo et 16 777 216 cellules par analyse. Les ouvertures sur l’extérieur sont conservées. Résultats potentiellement différents entre secteurs, notamment dans les réseaux longs. |
| Blocs individuels | En texturé, indique quelques types à isoler ou demande un objet par bloc. Pivot au centre, coordonnées absolues dans `geonexis_xyz`, identifiant dans `geonexis_block_id`. Les faces des objets séparés sont conservées. Au-delà de 8 192 objets individuels par fichier source, l’export refuse de continuer. Ce ne sont pas des instances USD. |
| Faces internes | Le moteur retire les faces occultées sur une liste de cubes opaques connus avec un client 26.3 ou 26.4 reconnu par empreinte. Avec surcharges de blockstates seules, il se limite aux paires de cubes inchangés. Remplacement de modèles ou textures du namespace Minecraft, base non identifiée ou analyse incertaine désactive cette optimisation. La case de conservation force ce dernier comportement. |
| Origine XYZ | Repère fixe optionnel du mode .blend. Un bloc (x,y,z) devient (x−X, Z−z, y−Y) dans Blender. Le mode par secteurs permet de choisir ce repère à l’assemblage. Sans décalage, le coin minimal X/Z sert d’ancre, à Y zéro. |
| Premier plan | **Éditer FG** et clic sur les cases. Sans marquage, tous les secteurs sont au premier plan. Deux collections permettent de cacher l’arrière-plan dans Blender. Le niveau de détail reste identique. |
| Préréglages | Les fichiers JSON natifs enregistrent les filtres. Les données MiEx compatibles comprennent une région, les bornes X/Z non alignées par volume intérieur, les Y, les exclusions simples sur cadre aligné, le premier plan, les trois décalages complets, les objets individuels et une adaptation des grottes. Les cas ambigus émettent un avertissement. Les chemins de monde et UUID de packs ne sont pas ouverts automatiquement. |

Les volumes et l’origine sont réinitialisés au changement de dimension. Vérifie les autres filtres avant un nouvel export. **Réinitialiser les filtres** remet le contenu et l’origine par défaut. La découpe Y a sa propre case. Si les filtres ne laissent aucune géométrie, le pont ne publie aucune scène vide.

## Comment MiEx rassemble une sélection

Dans le [clone de référence](parite-miex.md), [USDConverter](https://github.com/BramStoutProductions/MiEx/blob/631e9fc2fde8c749bf59d4c3495492e62a83ef6c/src/nl/bramstout/mcworldexporter/export/usd/USDConverter.java) rédige une scène USD principale avec les données des secteurs, des variantes proxy et render, et des références ou PointInstancer selon les options. [MiExImport.py](https://github.com/BramStoutProductions/MiEx/blob/631e9fc2fde8c749bf59d4c3495492e62a83ef6c/extras/Blender/BlenderAddon/MiExImport.py) choisit la variante, importe à l’échelle 1/16, demande à Blender de réutiliser les matériaux existants et traite la visibilité des proxies et de l’arrière-plan. Le .blend du banc est enregistré après cet import. Le Java du clone ne l’écrit pas directement.

Animatic Studio utilise son propre moteur Rust pour le monde, le filtrage, les états protégés, les masques de faces, les volumes, les modèles statiques de coffres et crânes et la décision d’assemblage. Le lecteur de ressources Java, le traitement des secteurs et la création des scènes utilisent encore les scripts Python existants. Au-delà de huit chunks texturés, avec origine imposée ou premier plan marqué, la fenêtre prépare les secteurs en arrière-plan puis assemble les objets localement. Les images partagent la même empreinte, le même identifiant et les mêmes paramètres de couleur et d’alpha. Pour les lots fraîchement générés, les shaders identiques de même image et teinte partagent un matériau. Le pont compresse la scène assemblée sans perte et relit sa table de données avant publication.

Le regroupement automatique est limité à 128 fichiers sources, 12 millions de faces et 1 536 Mio de fichiers sources. Ces bornes ne prédisent pas le pic réel en RAM. Au-delà, le sélecteur s’ouvre. L’assemblage ne supprime ni secteur ni hauteur. Les limites de densité d’un fichier texturé direct peuvent encore exiger le mode par secteurs sur une petite zone. Les joints de deux secteurs indépendants peuvent garder des faces internes en double.

## Mesures Windows · Blender 5.3.1

Copie Java 26.3, même machine que le [banc carte](carte-067.md). Tests individuels exploratoires. Les temps d’ouverture vont du démarrage du processus au premier dessin. Rotation automatisée en mode solide texturé, vue 1 048 × 683, 35 dessins dont 30 intervalles mesurés. Les pics du processus de visualisation sont séparés des processus de production.

### Même zone de 32 × 32 blocs avec GXOverride

X 2160…2191, Z −528…−497, colonnes entières, sans suppression de grottes, sans LOD, entités ni animation de blocs. MiEx a recalculé son origine à (2175,160,−512) et utilise BlenderEEVEE au-dessus de la base. Animatic Studio utilise le client et le même pack d’herbes, avec une origine à (2160,0,−528). Les cadrages, matériaux, liquides et méthodes de regroupement diffèrent. Comparaison de parcours, sans conclusion de vitesse à qualité égale.

| Parcours | Production puis conversion ou assemblage | Faces | Octets du .blend | Ouverture | Pic résident de la vue | Médiane / p95 du dessin |
|---|---:|---:|---:|---:|---:|---:|
| MiEx, import render puis sauvegarde | 14,05 + 7,40 s | 35 069 | 13 145 610 | 8,20 s | 768 Mio | 12,95 / 19,75 ms |
| Animatic Studio avant, lot subdivisé | 237,63 + 6,67 s | 1 233 370 | 110 166 051 | 10,46 s | 1 049 Mio | 11,94 / 14,98 ms |
| Animatic Studio 0.6.8, fichier direct | 17,15 s | 167 372 | 18 648 435 | 8,01 s | 742 Mio | 10,89 / 14,93 ms |

L’export direct du candidat est passé sous le plafond de densité. La différence avec le lot antérieur comprend le changement de parcours. [Contrôle dédié](../benchmarks/verify_overlay.py) sur les deux scènes Animatic Studio, mêmes 79 images intégrées par empreinte, même ancre et mêmes 20 736 faces Grassrise avec coordonnées et UV arrondies à quatre décimales. Ce contrôle ne valide pas toute la géométrie de la scène. Les trois alertes du candidat concernent les fluides, leur superposition et le recours possible au cube de secours. Les mesures précèdent l’ajout des coffres et crânes statiques.

### Grande carte de 512 × 512 blocs

X 2048…2559, Z −768…−257, hauteur −64…319 côté MiEx, origine recalculée (2303,185,−512). MiEx a terminé en 169,06 s puis 79,55 s de conversion Blender, pour 5 122 735 faces et 1 352 944 259 octets. Ouverture 31,07 s, pic résident de la vue 5 791 Mio, dessin médian 179,64 ms et p95 235,24 ms. La tentative Animatic Studio antérieure s’est interrompue au secteur 62 sur 256 après 700,85 s. Aucune durée complète ni taille finale Animatic Studio mesurée ici. Un lot de 256 fichiers dépasse également le plafond de regroupement automatique actuel. Il reste à comparer des traitements à qualité égale et à réduire le coût du lancement de Blender par secteur.

### Contrôles de livraison

- [Essai d’objets indépendants](../benchmarks/verify_individual.py) avec neuf chunks sélectionnés et deux secteurs peuplés après filtrage, sept vides. Les huit blocs traversent une frontière. Blender a rouvert le fichier et validé 48 faces, huit pivots, deux images et deux matériaux partagés, les UV, les deux collections et l’absence de bibliothèques liées. Le second enregistrement à la même adresse est refusé.
- [Contrôle d’intégrité](../benchmarks/verify_sectors.py) sur neuf chunks complets, X 145…147 et Z −42…−40 en chunks, JAR 26.3, secteur de 2 chunks de côté, caméra isométrique et origine (2344,64,−648). La première passe avait 377 381 faces dont 31 de secours pour cinq coffres et un crâne. Voir les [relevés du candidat](../benchmarks/qa-0.6.8/).


- Même sélection complète après ajout de [modèles statiques Rust](../src/special.rs). Blender a relu 377 446 faces, 241 236 sommets, 1 509 784 coins, 28 maillages, 97 images et 97 matériaux. Aucun manque de texture comptabilisé. L’empreinte des données de chaque objet, de ses transformations et de ses UV a été vérifiée contre son secteur. Le fichier fait 8 577 344 octets. Premier dessin en 7,03 s, pic du processus de visualisation 847 Mio, intervalles médian 6,65 ms et p95 27,19 ms. La génération puis l’assemblage ont pris 81,46 s avec d’autres vérifications en parallèle. Ce temps ne mesure pas isolément le coût des modèles.
- Les coffres simples, piégés ou de l’End et les crânes de squelette sont des représentations statiques à partir des états et des textures du client. L’orientation de chaque variante et le raccord des doubles coffres restent à examiner visuellement. Les modèles explicites des packs ont priorité. Les fluides utilisent encore un volume simplifié, les blocs immergés et les hauteurs d’écoulement ne sont pas fidèles. Les textures animées restent sur une image.
- Sur Windows, les deux espaces Cargo ont passé le formatage, les contrôles de compilation, Clippy avec avertissements bloquants, les tests et la compilation de production. Les [résultats du banc](../benchmarks/qa-0.6.8/tests.txt) incluent 107 tests Rust réussis, dont quatre contrôles sur données locales lancés séparément. Les suites Python avec le client 26.3 et Blender 5.3.1 ont exécuté 49 tests réussis, avec un test supplémentaire de lien symbolique ignoré sur cet hôte. Le lanceur et la fenêtre 0.6.8 ont été ouverts sur la copie de 4 096 chunks. La recette interactive de tous les contrôles reste à faire.

## Rejouer les contrôles

[Commandes Cargo et Python](architecture-pratique.md). Fournir aux tests Python les chemins de GEONEXIS_BIN, GEONEXIS_BLENDER et GEONEXIS_TEST_CLIENT_JAR. Depuis la racine, sous PowerShell, renseigner les chemins locaux du moteur, du client, du monde figé, de Blender et un répertoire de résultats neuf. Les commandes ci-dessous sont réservées au banc et l’interface les remplace pour l’usage normal.

~~~powershell
$engine = (Resolve-Path releases/0.6.8/bin/geonexis-studio.exe).Path
python -B studio/tiled_export.py $world "$out/detail.secteurs" 145 -42 147 -40 --tile-chunks 2 --assets $jar --geonexis $engine --blender $blender --scene-preset isometric
& $blender -b --factory-startup --disable-autoexec --offline-mode --python-exit-code 1 --python studio/assemble_tiles.py -- "$out/detail.blend" --package "$out/detail.secteurs" --all --origin 2344 64 -648 --shared-materials
& $blender -b --factory-startup --disable-autoexec --offline-mode "$out/detail.blend" --python-exit-code 1 --python benchmarks/verify_sectors.py -- "$out/detail.secteurs" --origin 2344 64 -648
python -B studio/pipeline.py $world "$out/grass.blend" 135 -33 136 -32 --assets $jar --pack $pack --geonexis $engine --blender $blender --scene-preset isometric
& $blender -b --factory-startup --disable-autoexec --offline-mode --python-exit-code 1 --python benchmarks/verify_overlay.py -- $previousGrass "$out/grass.blend"
~~~

Réserver `--shared-materials` aux secteurs générés ensemble et non modifiés. Le [script de contrôle de la vue](../benchmarks/viewport.py) ferme sa propre instance de Blender. Ne jamais le lancer dans une session de travail.
