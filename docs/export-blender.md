# Export Blender et dépannage

[Retour à la documentation](README.md)

## Choisir le bon format

| Résultat voulu | Réglage |
| --- | --- |
| Une scène unique avec ses images | **Blender (.blend)** + **Textures Minecraft**, JAR client correspondant et packs éventuels |
| Grande zone, dont tu veux charger seulement les morceaux utiles | **Blender par secteurs** |
| Terrain léger pour cadrer avant les textures | **Sans textures** (proxy) |
| Modèle de géométrie simple à réutiliser dans un autre outil | **OBJ** |

1. Sélectionne la zone et, si nécessaire, active la **découpe verticale Y**. Les deux valeurs sont inclusives. Les réglages de carte, dont son zoom, ne changent pas la sélection exportée.
2. Choisis une sortie **nouvelle**, en dehors de la sauvegarde. Sélectionne le profil de **Scène Blender** : **Terrain brut** n'ajoute rien ; **Aperçu de jour** et **Plan isométrique** ajoutent une caméra et des lumières éditables. Aucun rendu n'est lancé automatiquement.
3. Ouvre le `.blend` fini. Pour vérifier les images sur un petit export, utilise **Z → Aperçu matériau**, ou le rendu. Sur les grandes scènes assemblées, l'affichage **Solide / Texture** est plus léger. Le mode **Sans textures** ne contient aucune image et ne reproduit pas les formes détaillées.

**Première vérification conseillée :** une petite zone avec sol, eau, végétation et au moins un bloc partiel (dalle, escalier ou clôture). Contrôle les alertes de ressources et les images dans Blender avant de lancer une grande zone.

Les images résolues sont intégrées aux `.blend` texturés. Vérifie les droits des packs avant de partager un fichier qui contient leurs textures. Les formes/rendus spéciaux et certaines teintes ou transparences peuvent rester approximatifs. Une scène qui s'ouvre n'est pas une preuve de parité visuelle avec le jeu ou MiEx.

## Exporter une grande sélection

Pour parcourir la carte entière, utilise **Navigation 8 × 8** puis **Préparer l’ouverture progressive**. Une ouverture directe dans Blender montre le premier plan enregistré. [Réouverture par zones, édition et reprise du calcul](utilisation.md#export-071).

En 0.7.1, **Blender (.blend) → Textures Minecraft → Scène compacte · gestion des surfaces** produit directement un fichier autonome, même au-delà de 128 secteurs. Les secteurs sont des collections dans la scène. Le partage des faces isolées est actif par défaut. L’ouverture sur le seul premier plan se choisit explicitement. Voir [le banc Windows et les limites](export-071.md).

Si tu décoches la scène compacte, tu retrouves le mode classique. Au-delà de 8 chunks texturés, avec un premier plan marqué ou une origine imposée, il conserve les sources dans un nouveau dossier voisin `nom.secteurs` et assemble le résultat automatiquement. Le mode **Blender par secteurs** propose directement un dossier. [Détails et réglages 0.6.8](export-068.md).

Dans **Réglages avancés → Export Blender**, **Secteurs traités en parallèle** propose **1** (par défaut) ou **2** en 0.6.5. Le second traitement peut être limité par la machine. Garde **1** si Blender manque de mémoire ou si tu travailles en même temps. Passer à **2** ne change ni les blocs, ni les textures ; aucun gain de durée n'est garanti. Le réglage ne parallélise pas un export unique ou l'assemblage.

- `tiles/*.blend` : fichiers indépendants, chacun à son origine locale.
- `manifest.json` : coordonnées, décalages et liste des fichiers effectivement écrits. Les régions sans chunks ne produisent pas de fichier.
- `assemble_tiles.py` et `LISEZ-MOI.txt` : sélectionnent et assemblent les secteurs vers leur repère commun.
- **Éditer FG** marque les secteurs de **premier plan** dans le cadre. Sans marquage, tous sont au premier plan. À l'assemblage, les groupes deviennent des collections Blender ; cela ne change pas la géométrie ni son niveau de détail.

Pour reprendre un lot, clique sur **Ouvrir des secteurs…** et sélectionne le dossier contenant le manifeste. Choisis les cases, vérifie le repère et crée un nouveau fichier. Limites de l’assemblage en 0.6.8, **128 fichiers**, **12 millions de faces** et **1 536 Mio de fichiers source**. Ces plafonds ne garantissent pas la mémoire réellement consommée.

Pour garder une caméra NewWorld stable, sélectionne les secteurs utiles du **même lot** : ils partagent un repère. Deux exports séparés peuvent avoir des origines différentes. Les frontières sont découpées indépendamment et peuvent encore créer des faces doubles ; pas de fusion globale ni de LOD d'export pour le moment.

## Réglages sans textures

- **Fusionner les faces coplanaires** réduit les faces visibles de géométrie simple ; désactivé, ce n'est pas « un objet par bloc ». Les faces internes restent supprimées.
- **Masquer les cavités fermées** retire des parois de volumes qui ne communiquent pas avec l'extérieur connu. Les entrées ouvertes et les bords incertains ne sont pas bouchés. Le filtre est borné et ne modifie pas la sauvegarde. Ce réglage et le remplissage de pierre sont aussi disponibles en texturé et par secteurs dans la 0.6.8.
- Aucun de ces réglages n'est l'équivalent de **Remove Caves / Fill In Caves** ou de l'optimiseur FG/BG de MiEx.

## Dépannage rapide

| Je vois… | À vérifier |
| --- | --- |
| Le bouton d'export texturé ne part pas | **Packs de ressources** : base présente et correspondant à la version de la sauvegarde. **Outils** : Blender et Python trouvés. |
| Le fichier s'ouvre, tout paraît gris | En mode texturé, passe en aperçu matériau : **Solide** seul peut afficher du gris. Un proxy reste volontairement simple. |
| Une boîte de dialogue propose un dossier | C'est le trajet en secteurs, pas une extension oubliée ; choisis un nom de dossier qui n'existe pas. |
| Aucun export pour une zone noire/absente | Centre sur un endroit généré et vérifie dimension, coordonnées (blocs vs chunks) et découpe Y. |
| Un pack ne colore pas certains blocs | Vérifie la priorité, la version et les alertes de ressources. Certains rendus spéciaux ne viennent pas d'un modèle de bloc générique. |
| L'assemblage est refusé pour sa taille | Choisis moins de secteurs ; n'efface pas un fichier existant pour contourner la protection. |

Pour importer un **préréglage JSON**, utilise **Préréglages…**. Animatic Studio relit ses propres réglages et une partie des JSON MiEx ; vérifie les champs ignorés avant d'appliquer. Il ne relance pas une commande ni n'ouvre un monde référencé par le préréglage. Pour les formats et écarts concrets, voir [l'audit MiEx](parite-miex.md).
