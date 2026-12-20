# Geonexis · feuille de route Minecraft Java

[Reprise 0.7.1](HANDOFF.md) · [Mesures Windows](export-071.md) · [Matrice de parité MiEx](parite-miex.md)

## Calendrier proposé

La 0.7.1 a passé les contrôles locaux documentés. Les essais utilisateur restent ouverts. La 0.7.0 reste le témoin. Les numéros suivants indiquent l’ordre proposé des mises à jour. Ils ne constituent pas des dates de livraison. Les identifiants J01 à J35 renvoient à la liste détaillée ci-dessous. Le périmètre reste Minecraft Java. La reprise de visibilité et la lecture d’une région nommée anticipent une partie des versions suivantes. Les cases restent ouvertes jusqu’à validation de leur périmètre complet.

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

- **J07 et J29, partiels.** Coût estimé, dossier de travail, reprise des masques terminés après annulation. Sur 16 secteurs, cinq repris et aucun réutilisé après changement d’origine. Le chargement progressif ajuste ses lots à la RAM Windows et au nombre de quads par zone. Tester coupure brutale, disque saturé, changements de ressources et reprise du maillage. Dimensionner le parallélisme du moteur en fonction de la mémoire et vérifier l’estimation lors de la bascule en mémoire GPU partagée.
- **J35, partiel.** Les deux balayages, les surcouches et la répétition sur un axe font passer la vue de 1 536 × 1 024 de 6,87 à 11,51 images/s dans la nouvelle série. Les prototypes composites abaissent le nombre de points sans gain supplémentaire de cadence établi. Les 47 439 741 surfaces reconstituées concordent sur les 96 secteurs à 10⁻⁴. Les 3,75 Gio dédiés et 0,76 Gio partagés justifient un profilage de la mémoire des buffers GPU et des appels de dessin. Comparer les temps d’évaluation par famille sur un autre terrain et un pack. La vue rapprochée reste à environ 9 images/s sur les deux versions à cadrage contrôlé. Profiler la superposition des surfaces à cette distance, puis mesurer le rendu complet. Sur 1 024², retrouver les 21,15 images/s de Navigation tout en conservant le gain de RAM. Conserver toutes les hauteurs, textures et surfaces.
- **J20, J28 et J35.** La fusion par texture se règle dans le frontal et les préréglages. Contrôle du cas `minecraft:block/stone` dans trois modes. Les bandes d’animation conservent les UV de la première image. Reste à gérer le calendrier d’animation, les exceptions des packs complexes et le partitionnement pour les rayons.

- **J13 et J14, partiels.** Un JSON MiEx peut proposer plusieurs régions nommées, une seule applicable à la fois. Tester l’ordre et les exclusions croisées avant tout assemblage. Distinguer récupération de paramètres, réouverture d’une sélection et réexport. Aucune commande issue du JSON ne doit être exécutée.
- **J18 et J23.** Reproduire les 159 faces de substitution des pots décorés avec NBT et vérifier les motifs et UV. Confronter les filtres de grottes aux coûts de propagation de MiEx sur une cavité traversant deux secteurs. Ces filtres ne doivent jamais être activés pour accélérer une mesure de navigation.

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

## Règles de validation

Une case cochée précise le périmètre prouvé. Les limites s’inscrivent à côté du résultat. Pour chaque lot, vérifier une petite scène lisible, une zone à coordonnées négatives, les variantes de packs pertinentes et le chemin réellement disponible dans l’application. Tout mode qui réduit la qualité doit rester explicite et désactivé au départ. Garder les anciennes versions, les mondes et les exports intacts.
