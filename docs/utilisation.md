# Installation et utilisation

[Retour à la documentation](README.md)

## 1. Lancer sous Windows

Depuis les sources, suis [la construction Windows](../README.md). Une fois la 0.7.0 installée, double-clique sur **Lancer-Geonexis.cmd** ou sur `releases/0.7.0/bin/geonexis-native.exe`. Garde ensemble les dossiers bin et studio de chaque version. Les installations locales antérieures restent indépendantes.

La carte et l'OBJ n'ont besoin ni de Blender, ni de Python. Pour `.blend`, ouvre **Outils** si Blender ou Python ne sont pas trouvés et indique les exécutables installés. Python sert au pont Blender, pas à l'interface Rust. Les moyennes des PNG de packs utilisent aussi le lecteur Python existant. Le moteur, la fenêtre et le pont sont livrés ensemble : remplacer un binaire seul peut faire disparaître des fonctionnalités.

## 2. Ouvrir et parcourir une sauvegarde

1. Dans **Monde…**, choisis le répertoire de la sauvegarde, celui qui contient `level.dat` et les dossiers de régions. Tu peux aussi ouvrir un dossier `region` directement ; la version automatique n'est alors pas nécessairement disponible. N'ouvre pas le dossier du mod, un JAR ou un fichier Blender ici.
2. Choisis la dimension quand plusieurs sont détectées. **Vue monde** cadre l'étendue déjà générée. Le relief apparaît par tuiles puis s'affine. Rien n'est inventé dans une zone jamais générée.
3. Déplace la vue au clic droit ; zoome à la molette autour du pointeur. **TP** rejoint des **coordonnées de blocs X/Z**. Cela ne déplace aucun joueur et n'écrit pas dans le monde.
4. Glisse au clic gauche pour sélectionner. Le cadre se déplace ou se redimensionne par ses bords et coins. **Bornes…** accepte des **coordonnées de chunks** inclusives en X/Z. Un chunk fait 16 × 16 blocs ; la découpe Y se règle séparément, en blocs, dans les réglages d'export. **Tout sélectionner** encadre l'ensemble des chunks stockés, trous compris.

### Export 0.7.0

Choisis **Blender (.blend)** puis **Textures Minecraft** et laisse **Scène compacte · fusion des faces** coché. **Instancier les modèles répétés** est activé au départ. **Partager les faces isolées** complète les instances par défaut. Pour ouvrir une partie de la carte, active **Éditer FG**, clique sur les secteurs à montrer puis coche **N’afficher que le premier plan à l’ouverture**. Le reste est conservé dans **Geonexis Background**, rendu inclus. Déplie cette collection et clique sur l’écran d’une zone pour afficher jusqu’à 8 × 8 secteurs supplémentaires. Le bouton **Annuler** se trouve en bas pendant l’export compact.

Le [mode compact](export-070.md) utilise le Python intégré à Blender. Il ne requiert aucun dossier de secteurs. Le mode classique et la reprise de secteurs restent accessibles.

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
