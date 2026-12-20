# Journal des versions

[Retour à la documentation](README.md)

Les sections ci-dessous consolident les notes de livraison. Les options dans le code ou en chantier ne sont pas des gains de performance mesurés.

## 0.7.1 — mémoire des grandes cartes

- Sur 1 536 × 1 024 blocs, 11,51 images/s et 8,35 Gio au pic médian sur trois ouvertures. [Comparaison détaillée](export-071.md). Fusion des plans décalés et des bandes UV sur les axes compatibles. Réutilisation des sous-ensembles de prototypes et ajustement des lots selon la RAM Windows.
- Exceptions de fusion par texture et import partiel des clés MiEx `runOptimiser`, `runFaceOptimiser` et `noFaceOptimisation`.
- Profil Navigation 8 × 8, regroupement des faces unitaires fréquentes par bloc et ouverture progressive des zones. Sur le 1 024² entier de la première série Navigation, 21,15 images/s en médiane sur trois ouvertures dans Blender 5.3.1.
- Reprise facultative de la visibilité des secteurs terminés dans un dossier choisi. Sélection d’une région nommée dans les réglages JSON MiEx.
- Estimation dans le panneau d’export, avec coût de la vue active et de la scène complète. Sélection compacte jusqu’à 6 144 chunks, sous réserve des limites de contenu.
- Fusion des tuiles équivalentes et des feuilles découpées compatibles. Partage de rectangles avec UV répétées et suppression de l’indice de modèle après sélection dans Geometry Nodes.
- Normales planes pour les faces Minecraft. Les faces de feuilles opposées pouvaient produire des taches noires avec le lissage par défaut. [Contrôles et comparaisons](export-071.md).

## 0.7.0 — cartes de 4 096 chunks

- Lectures Anvil concurrentes dans un ordre reproductible et compression sans perte des sections en mémoire. Les faces répétées qui restent après fusion peuvent partager leur modèle.
- [Export et mesures Windows](export-070.md). Vue initiale facultative centrée sur les secteurs marqués, arrière-plan conservé au rendu. Progression par secteur et annulation avant publication. Les presets natifs enregistrent les deux nouvelles options.
- Modèle statique de la statue de golem en cuivre assise avec les ressources du client Java, quand les packs ne fournissent pas déjà une géométrie.

## 0.6.9 — grandes scènes Java texturées

- Grille commune Rust, fusion avec répétition UV, bibliothèque de prototypes partagés et une seule session Blender par sélection. Conservation des faces inclinées et débordantes des packs.
- Le mode compact produit un fichier autonome. L’ancien parcours par secteurs reste disponible. [Essais sous Windows et limites](export-069.md) · [Travail restant](feuille-de-route-java.md).

## 0.6.8 — sélection, filtrage et fichier Blender unique

- Contrôle par famille et identifiant, volumes au bloc, exclusion de secteurs sur la carte, cavités, blocs individuels, origine personnalisée et préréglages.
- Modèles statiques Rust pour coffres et crânes de squelette, en conservant la priorité des modèles explicites des packs.
- Assemblage automatique du mode .blend, mutualisation des images et des matériaux générés compatibles, compression sans perte et lecture de contrôle avant publication.
- Occlusion conservatrice pour certaines surcharges de blocs, suppression des lancements de Blender pour les secteurs vidés par un filtre. [Essais Windows et limites](export-068.md).

## 0.6.7 — carte native et navigation

- Le lecteur Anvil est lié à la fenêtre Rust. Les tuiles et le zoom rapproché partagent un cache de surfaces limité par dimension.
- Au zoom rapproché, les profils Équilibré et Détail lisent chaque colonne. Ajout du relief à quatre voisins, de la profondeur de l’eau, de teintes par biome et de couleurs de secours pour les matériaux teintés.
- Nouvelle vue Altitude, survol en blocs, TP précis, échelle et commandes de cadrage. [Tests Windows et limites](carte-067.md).
- La version de secours 0.6.5 reste installée à part. La candidate intermédiaire 0.6.6 a introduit la réouverture des lots de secteurs. La qualification de la 0.6.7 porte sur la carte.

## 0.6.5 — profils de carte et secteurs parallèles

- Profils d'aperçu 2D **Éco / Équilibré / Détail**. **Équilibré** est le défaut ; les profils ajustent le chargement, l'affinage et le cache de la carte, jamais les scènes Blender.
- Export par secteurs : **1** traitement à la fois par défaut, **2** possibles selon les moyens de la machine ; pas de réduction de qualité. Aucun gain de durée chiffré sans mesure comparable.
- La fenêtre Rust sépare maintenant son écran, ses tâches d'aperçu et le déclenchement de l'export. Le lanceur et le parcours utilisateur restent les mêmes.

## 0.6.4 — couleurs des packs et grands exports texturés

- L'aperçu garde le relief et emploie, si résolue, la couleur moyenne de la face supérieure du bloc dans le JAR et ses packs. Le survol indique le bloc. Ça ne dessine pas les pixels du motif sur toute la carte.
- Sélection automatique d'un JAR client local seulement si `level.dat` fournit une version correspondante et si l'utilisateur n'a pas choisi manuellement sa base. Ordre des packs commun à la carte et à Blender.
- Export Blender texturé des grandes zones par secteurs ; subdivision des secteurs trop denses, sans dégrader la résolution. Affichage Blender adapté à la taille, budgets et assemblage bornés.
- Limites conservées : modèles spéciaux, raccords géométriques, LOD d'export et comparaison MiEx.

## 0.6.3 — biomes, carte haute définition et premier filtre de grottes

- Tuiles de vraie surface plus détaillées à l'échelle d'un monde, avec affinage progressif ; visu **Biomes** et identifiants lus dans la sauvegarde.
- **Textures Minecraft** devient le choix Blender par défaut. **Sans textures** reste disponible pour la géométrie simple.
- **Masquer les cavités fermées** en OBJ et Blender simple seulement, en préservant les entrées ouvertes. Aucun remplissage ni changement dans Minecraft.

## 0.6.2 — préréglages de scène Blender

- **Terrain brut**, **Aperçu de jour** et **Plan isométrique**. Caméra et éclairage modifiables ; un seul jeu par scène assemblée. Pas de rendu automatique.

## 0.6.1 — détail de carte, sélection et options d'export

- Aperçu de près à un pas de 4, puis 2, puis 1 bloc selon le zoom. Affinage sans faire disparaître l'image précédente ; grille adaptative.
- TP X/Z, manipulation du cadre, marquage FG et rangements de premier/arrière-plan dans Blender ; import JSON MiEx partiel.
- Fusion coplanaire configurable pour la géométrie simple uniquement.

## 0.6 et versions précédentes

- **0.6** : relief échantillonné à partir des chunks stockés, aussi au dézoom, chargé par tuiles.
- **0.5** : inventaire entier d'une sauvegarde Java, dimensions, vue monde, export Blender par secteurs et manifeste d'assemblage.
- **0.4** : fenêtre native Rust, navigation et choix des packs ; découpe verticale pour l'export.
- **0.3** : première sortie Blender texturée avec modèles et images de packs Java.
- **0.2** : ouverture du monde, sélection et création d'un fichier Blender depuis le prototype.
- **0.1** : moteur Rust Anvil → OBJ, culling et fusion greedy du terrain simple.

Pour les conditions d'usage, voir le [guide utilisateur](utilisation.md) et le [guide Blender](export-blender.md). Pour les fonctions de MiEx non couvertes, voir [l'audit de parité](parite-miex.md).
