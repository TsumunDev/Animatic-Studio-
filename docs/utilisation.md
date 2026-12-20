# Installation et utilisation

[Retour à la documentation](README.md)

## 1. Lancer sous Windows

Depuis les sources, suis [la construction Windows](../README.md). Une fois la 0.7.1 installée, double-clique sur **Lancer-Geonexis.cmd** ou sur `releases/0.7.1-adaptive/bin/geonexis-native.exe`. Garde ensemble les dossiers bin et studio de chaque version. Les installations locales antérieures restent indépendantes.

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

**Mémoire à l’ouverture.** Sous Windows, Geonexis tient compte de la RAM libre avant d’ajouter chaque lot de zones. Si la marge estimée passe sous 3 Gio, il réduit le lot ou arrête la progression avec un avertissement. Les zones restantes restent disponibles dans **Geonexis Background** et au rendu. N’active pas tout d’un coup si la mémoire manque. Ce contrôle porte uniquement sur l’ouverture progressive.

**Fusion par texture** permet de conserver des faces unitaires pour les textures de ton choix. Entre des identifiants complets, par exemple `minecraft:block/stone` et `minecraft:block/grass_block_side_overlay`, séparés par des virgules ou des retours à la ligne. Maximum 64 textures et 4 096 octets. Ces exceptions et la case **Fusionner les surfaces compatibles** se sauvegardent dans les préréglages. Le partage par instances reste indépendant. Plus de surfaces peuvent dépasser les limites du moteur.

Les clés MiEx `runOptimiser` et `runFaceOptimiser` sont adaptées à cette case. Une désactivation globale est prioritaire. `noFaceOptimisation` accepte une liste d’identifiants explicites. Une liste invalide est ignorée en bloc avec avertissement. Ces paramètres agissent sur la scène compacte texturée. Les animations, les règles de partitionnement pour les rayons et les chemins de ressources de MiEx ne sont pas importés par ces options.

**Pour reprendre un calcul interrompu**, déplie **Reprise et dossier de travail** et choisis un dossier local neuf, privé, hors sauvegarde et ressources, sur un disque acceptant les liens physiques. Après annulation, sélectionne le même dossier et relance avec les mêmes paramètres et une destination libre. Le moteur peut relire les masques de visibilité validés des secteurs terminés. Les maillages et textures sont toujours reconstruits. Les données de la tâche sont nettoyées après publication réussie. Des fichiers d’une autre sélection ou d’un arrêt brutal peuvent subsister. **Désactiver la reprise** ne supprime pas le contenu du dossier.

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
