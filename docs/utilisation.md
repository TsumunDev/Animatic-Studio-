# Installation et utilisation

[Retour à la documentation](README.md)

## 1. Lancer sous Windows

Depuis les sources, suis [la construction Windows](../README.md). Une fois la 0.7.1 installée, double-clique sur **Lancer-Geonexis.cmd** ou sur `releases/0.7.1-rivage/bin/geonexis-native.exe`. Garde ensemble les dossiers bin et studio de chaque version. Les installations locales antérieures restent indépendantes.

La carte et l'OBJ n'ont besoin ni de Blender, ni de Python. Pour `.blend`, ouvre **Outils** si Blender ou Python ne sont pas trouvés et indique les exécutables installés. Python sert au pont Blender, pas à l'interface Rust. Les moyennes des PNG de packs utilisent aussi le lecteur Python existant. Le moteur, la fenêtre et le pont sont livrés ensemble : remplacer un binaire seul peut faire disparaître des fonctionnalités.

## 2. Ouvrir et parcourir une sauvegarde

1. Dans **Monde…**, choisis le répertoire de la sauvegarde, celui qui contient `level.dat` et les dossiers de régions. Tu peux aussi ouvrir un dossier `region` directement ; la version automatique n'est alors pas nécessairement disponible. N'ouvre pas le dossier du mod, un JAR ou un fichier Blender ici.
2. Choisis la dimension quand plusieurs sont détectées. **Vue monde** cadre l'étendue déjà générée. Le relief apparaît par tuiles puis s'affine. Rien n'est inventé dans une zone jamais générée.
3. Déplace la vue au clic droit ; zoome à la molette autour du pointeur. **TP** rejoint des **coordonnées de blocs X/Z**. Cela ne déplace aucun joueur et n'écrit pas dans le monde.
4. Glisse au clic gauche pour sélectionner. Le cadre se déplace ou se redimensionne par ses bords et coins. **Bornes…** accepte des **coordonnées de chunks** inclusives en X/Z. Un chunk fait 16 × 16 blocs ; la découpe Y se règle séparément, en blocs, dans les réglages d'export. **Tout sélectionner** encadre l'ensemble des chunks stockés, trous compris.

### Export 0.7.1

**Pour naviguer sur la sélection entière**, choisis **Textures Minecraft** et la scène compacte, puis **Navigation 8 × 8**. Chaque secteur couvre au plus 128 × 128 blocs. Ce choix active les deux partages. **Édition 2 × 2** garde les cases de partage et redonne une sélection plus fine. Si la conversion modifierait le premier plan, dépasserait 128 secteurs marqués ou changerait le calcul des grottes, le raccourci de changement de grille est désactivé.

1. Clique sur **Préparer l’ouverture progressive**. Le centre sert de premier plan si rien n’est marqué. Tu peux aussi choisir tes secteurs avec **Éditer FG**. Vérifie le coût de la carte entière avant d’exporter.
2. Laisse **Ouvrir Blender après l’export** et **Charger ensuite toute la carte dans Blender** cochés. Geonexis lance Blender et ajoute les zones après plusieurs dessins effectifs de la vue. **Échap** interrompt les ajouts sans retirer les zones déjà visibles. Le rendu conserve toute la sélection. Les zones ne sont pas déchargées quand tu quittes leur voisinage.
3. Pour rouvrir progressivement le fichier, clique sur **Ouvrir toute la carte par zones…** dans Geonexis. L’ouverture directe dans Blender utilise la visibilité enregistrée. Aucun script de navigation n’est intégré au fichier. Si tu as déjà activé certaines zones et enregistré cette visibilité, elle est conservée. Utilise une copie pour tester tes modifications.

**Pour explorer de près**, ouvre un export récent avec premier plan via **Explorer de près…**. La vue démarre au centre, distance 160, hauteur Y 80 ramenée dans la coupe. Le lanceur prépare les secteurs autour du pivot pour tourner sans reconstruire à chaque angle. Le compteur indique combien de secteurs sont actifs. Les autres sont temporairement masqués dans la vue 3D seulement. Le rendu garde le terrain complet. Les secteurs visibles conservent leurs matériaux, leurs UV et leur géométrie.

Utilise ce mode sur le fichier d’origine, dans une seule vue 3D. Les limites spatiales correspondent au terrain exporté. Un saut, une rotation verticale ou un grand dézoom peut nécessiter un délai de rechargement. **Échap** rend la main et restaure le premier plan. Quitte l’exploration avant modification. L’enregistrement déclenche aussi la restauration. Les anciens fichiers sans limites spatiales restent compatibles avec l’ouverture habituelle. Pour avoir les 96 secteurs actifs simultanément, utilise l’ouverture progressive.

**Partitionner pour le lancer de rayons** est une option séparée, désactivée par défaut. Elle découpe un secteur en quatre lots au maximum lorsque les boîtes englobantes estimées deviennent plus compactes. Elle peut augmenter les objets et raccourcir certaines fusions. Compare le temps de rendu sur ton plan avant de la généraliser.

**Régions indépendantes** se trouve sous la scène compacte texturée. Ajoute chaque sélection avec ses propres réglages. Pour une région MiEx, lis les avertissements dans **Préréglages…** puis utilise **Ajouter cette région au lot compact**. Vérifie la liste, les coupes, les origines, le monde, le JAR et les packs. Enregistre le lot JSON hors sauvegarde ou recharge-le avec **Ajouter un lot JSON…**. Le bouton d’export du lot crée dans l’ordre `Geonexis-001.blend`, `Geonexis-002.blend` et ainsi de suite, jusqu’à 128 fichiers. Un cadre commun aux deux régions est présent dans chacun des deux fichiers. Les chemins du monde et des ressources restent ceux de la session. Un nom déjà pris bloque le départ. L’annulation conserve les fichiers publiés.

**Mémoire à l’ouverture.** Sous Windows, Geonexis tient compte de la RAM libre avant d’ajouter chaque lot de zones. Si la marge estimée passe sous 3 Gio, il réduit le lot ou arrête la progression avec un avertissement. Les zones restantes restent disponibles dans **Geonexis Background** et au rendu. N’active pas tout d’un coup si la mémoire manque. Ce contrôle porte uniquement sur l’ouverture progressive.

### Rivage settings in the compact textured exporter

Choose **Scène compacte · gestion des surfaces** with a Java client or pack. The defaults keep the static Orbit appearance. Each region can store its own settings. Changing these options invalidates the standard cost estimate. Start with a small area when combining them.

- **Eau, biomes et grottes** controls water and lava levels, flowing surfaces, waterlogged blocks and biome colours. The blend radius runs from 0 to 16 blocks. **Lisser aux sommets** samples at mesh corners. Without smoothing, a block uses its own position. **Décalage des plantes** accepts comma-separated identifiers such as `short_grass,fern`. Both halves of a stem share an offset. Leave the lists empty to preserve position.
- In the filters, choose **Masquer les cavités fermées**, **Remplir les cavités fermées de pierre**, or both. **Recherche de grottes par énergie** is optional and needs one of those filters. It can remove deep passages connected to the outside. With both filters active, only sealed cavities selected by the depth test can receive stone. The filters never write to the save. Leave both off for a full-detail comparison.
- **Matériaux et animation Java** controls sidedness, overlapping faces, name length, tint gamma, alpha threshold and emission. Zero keeps original alpha and disables added emission. Check colours, transparency and animated textures in Material Preview or a render. Solid texture mode shows the base image.
- **Animer les textures .mcmeta** uses Blender keyframes. Set the scene frame range, frame rate, duration multiplier and phase in Java ticks. A duration of 200% plays at half speed. Interpolation also requires the resource to request it. Reopen with automatic script execution disabled. Scrub several frames and return to the start.
- **Explorer de près…** now tests individual mesh bounds in new scenes. Older Orbit scenes fall back to sector bounds. Only use this on unedited exports. End exploration before moving terrain or editing visibility. Large zooms and jumps can still require a new set of Geometry Nodes evaluations.

See the [Rivage measurements and reproduction commands](export-071.md) and [MiEx mapping](parite-miex.md).

**Fusion par texture** permet de conserver des faces unitaires pour les textures de ton choix. Entre des identifiants complets, par exemple `minecraft:block/stone` et `minecraft:block/grass_block_side_overlay`, séparés par des virgules ou des retours à la ligne. Maximum 64 textures et 4 096 octets. Ces exceptions et la case **Fusionner les surfaces compatibles** se sauvegardent dans les préréglages. Le partage par instances reste indépendant. Plus de surfaces peuvent dépasser les limites du moteur.

Les clés MiEx `runOptimiser` et `runFaceOptimiser` sont adaptées à cette case. Une désactivation globale est prioritaire. `noFaceOptimisation` accepte une liste d’identifiants explicites. Une liste invalide est ignorée en bloc avec avertissement. Ces paramètres agissent sur la scène compacte texturée. La clé `runRaytracingOptimiser` commande le partitionnement spatial. Les seuils MiEx, les sous-ensembles USD, les transformations animées de blocs et les chemins de ressources restent hors de cet import.

**Pour reprendre un calcul interrompu**, déplie **Reprise et dossier de travail** et choisis un dossier local neuf, privé, hors sauvegarde et ressources, sur un disque acceptant les liens physiques. Après annulation, sélectionne le même dossier et relance avec les mêmes paramètres et une destination libre. Rust valide la grille et la palette avant de rejouer la géométrie des secteurs terminés, prototypes et points compris. Blender recrée ses objets et ses textures avant publication. Prévois de la place pour les flux bruts, potentiellement plus volumineux que le fichier final. Un journal endommagé bloque la reprise. Choisis alors un dossier neuf. N’utilise jamais un dossier fourni par un tiers. Les données de la tâche sont nettoyées après publication réussie. Des fichiers d’une autre sélection ou d’un arrêt brutal peuvent subsister. **Désactiver la reprise** ne supprime pas le contenu du dossier.

**Pour importer des régions MiEx**, ouvre **Préréglages…** et choisis un JSON de réglages. Si plusieurs régions sont proposées, sélectionne une seule entrée et vérifie ses bornes avant application. Le monde ouvert et les packs ne sont pas chargés depuis le JSON. Les exclusions entre régions et leur ordre ne sont pas reproduits.

**Estimation avant export** suit les bornes, le mode de partage et les secteurs du premier plan. La fenêtre indique une fourchette de taille et de durée sur le poste de référence, puis la mémoire estimée pour naviguer dans Blender. La RAM de la vue entière inclut les objets masqués à l’ouverture. Il ne s’agit pas du pic d’un rendu EEVEE ou Cycles. Le calcul se base sur une densité observée en Java 26.3 à pleine hauteur. Une coupe Y, un pack, les trous du monde ou une construction dense peuvent déplacer le résultat hors de la fourchette.

Pour un fichier léger, laisse les deux options de partage actives. Pour éditer les surfaces directement, décoche **Instancier les modèles répétés**. Le mode intermédiaire ne partage que les modèles. Compare les [coûts mesurés](export-071.md) avant de choisir. Au-delà de 6 144 chunks ou en cas de dépassement des plafonds géométriques, utilise la sortie par secteurs.

Choisis **Blender (.blend)** puis **Textures Minecraft** et laisse **Scène compacte · gestion des surfaces** coché. **Instancier les modèles répétés** est activé au départ. **Partager les faces isolées** complète les instances par défaut. Pour ouvrir une partie de la carte, active **Éditer FG**, clique sur les secteurs à montrer puis coche **N’afficher que le premier plan à l’ouverture**. Le reste est conservé dans **Geonexis Background**, rendu inclus. Déplie cette collection et clique sur l’écran d’une zone pour afficher une zone supplémentaire (jusqu’à 2 × 2 secteurs en Navigation ou 8 × 8 en Édition). Le bouton **Annuler** se trouve en bas pendant l’export compact.

Le [mode compact](export-071.md) utilise le Python intégré à Blender. Il ne requiert aucun dossier de secteurs. Le mode classique et la reprise de secteurs restent accessibles.

Utilise **Ctrl+clic** dans le cadre pour retirer ou rétablir un secteur. Dans **Réglages avancés → Contenu de l’export**, précise les familles, les blocs et les volumes. Le mode **Blender (.blend)** produit automatiquement une seule scène dans la limite du budget. Voir [le guide complet et les mesures](export-068.md).

### Navigation 0.6.7

- **Vue → Cadrer la sélection** conserve la sélection et la centre avec une marge. **Vue → 1 pixel par bloc** règle l’échelle physique de la caméra. Le pas de lecture dépend du profil. **Vue monde** permet de retrouver la carte après un déplacement dans le vide.
- **Altitude** colore la surface du bleu au vert, puis à l’ocre et au crème. Les traits suivent les franchissements de tranches de 16 blocs. Réappuie pour revenir au terrain. **Biomes** et **Altitude** s’excluent.
- Le survol indique les X/Z du bloc et la hauteur de surface. Quand le pas est supérieur à un bloc, **≈Y** indique la hauteur d’un échantillon représentatif. Le mode terrain affiche aussi l’identifiant du biome quand il est disponible.
- Pour lire les changements après modification du monde, ferme le jeu puis rouvre le monde dans Geonexis. La carte conserve les données de la dimension en mémoire entre deux déplacements.

### Terrain, biomes et ressources

- En **Terrain**, la couleur provient, lorsque disponible, de la moyenne de la texture de la face supérieure du bloc échantillonné. Ce n'est pas une image du motif de chaque bloc. Relief, altitude et ombrage restent visibles. Le survol indique le bloc échantillonné ; une couleur de secours est possible pour les ressources inconnues.
- **Biomes** colore les biomes réellement enregistrés à la surface et permet d'en lire l'identifiant au survol. Si le format du monde ne fournit pas de valeur lue, Geonexis ne la devine pas. Un point lointain est un échantillon, pas une frontière de biome relevée au bloc près.
- Dans **Packs de ressources**, Geonexis peut choisir un client Java déjà installé si le nom de version lu dans `level.dat` correspond exactement et qu'aucune base manuelle n'est imposée. Sinon, indique son **JAR client…** ou un **Dossier d’assets…**. Le JAR n'est pas exécuté.
- Ajoute tes packs de ressources ZIP ou dossiers. **En haut = priorité maximale** au-dessus de la base. Le même ordre sert pour la carte et l'export. Certains modèles spéciaux ou textures de mods restent incomplets.

### Qualité et profils

Dans **Réglages avancés → Carte**, choisis ton profil suivant la zone à examiner.

- **Équilibré** (par défaut) conserve l'affinage progressif et convient pour parcourir la carte normalement.
- **Éco** réduit la densité de tuiles et le budget de cache ; c'est le premier réglage à essayer si la navigation est saccadée ou que la mémoire manque.
- **Détail** affine plus tôt et conserve davantage de données ; laisse la vue se stabiliser pour inspecter les frontières et le relief.

La grille et **Carte haute définition au dézoom** se règlent séparément. En 0.6.4, ces deux commandes existent déjà, mais sans les trois profils. La qualité de carte n'a **aucun effet** sur le niveau de détail des blocs ou des textures exportés. Pour traiter deux secteurs d'export en parallèle, voir [le guide Blender](export-blender.md).

Pour préparer la scène Blender, choisis **Terrain brut**, **Aperçu de jour** ou **Plan isométrique** dans **Scène Blender**. Ce sont des profils de caméra et lumière, pas des packs de ressources. En export par secteurs, ce profil s'applique à l'assemblage, pas à chaque fichier. Voir les [préréglages et limites côté export](export-blender.md).

## Si le monde ne s'affiche pas correctement

- Attends l'affinage des tuiles, puis zoom sur une zone réellement générée ; choisis la dimension voulue.
- Un monde Java de sections modernes Anvil est la cible. Un ancien format peut être **inventorié** sans être **décodable**. Bedrock et Hytale ne sont pas pris en charge.
- En cas d'erreur, conserve le message, le nom de version affiché et la dimension. Pour reproduire le problème, utilise une copie figée, jamais une sauvegarde en cours d'écriture.
