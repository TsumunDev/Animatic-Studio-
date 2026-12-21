# Architecture 0.1

## Décisions

Un workspace Cargo à un seul paquet. Séparer les responsabilités dans des
modules avant de les distribuer en crates : l'ABI, les assets et le streaming
multi-tuiles ne sont pas encore des interfaces stables. Aucun `unsafe` dans le
code du prototype. `flate2` est la dépendance directe pour la décompression.

1. **world** : résolution du dossier de régions, lecture de la table Anvil,
   décompression bornée, lecture sélective NBT, sections et noms de blocs.
   Un chunk absent est différent d'un chunk corrompu. Les données corrompues
   arrêtent l'export.
2. **CLI** : parcourt le rectangle dans un ordre stable, avec une fenêtre
   plafonnée à cinq chunks décodés. Les limites de mémoire distinguent le
   budget de fenêtre du pic RSS. Pas de lecture globale du monde, de copie
   intégrale de la sauvegarde, ni de parallélisme encore.
3. **mesh** : le halo d'un bloc sert uniquement à détecter les faces. Un
   chunk ne possède que sa géométrie ; aucune duplication interne volontaire.
   Le greedy ne fusionne que les quads compatibles à l'intérieur d'une
   section. Les règles de transparence sont des approximations de proxy,
   pas les règles de rendu de Minecraft.
4. **export** : écrit l'OBJ au fur et à mesure. Les sommets sont réutilisés
   à l'intérieur d'une section, sans carte globale de sommets. Les indices
   sont positifs et progressifs. Le fichier final n'est publié que si le
   pipeline finit.

## Roadmap priorisée

- **Alpha — fidélité utile au studio** : enregistrer les cas 26.3/26.4 et
  Chronogenesis reproductibles ; conserver les propriétés d'état ; résoudre
  les packs et modèles JSON ; mailler escaliers, eau, végétation et surfaces
  découpées ; implémenter matériaux et UV, puis comparer des captures avec MiEx
  à cadrage égal. Mettre GLB tuilé derrière la même sortie de mesh.
- **Beta — grandes zones et Blender** : partition par plan/tile, tâches Rust
  parallèles sous budget, écriture ordonnée, validation des coutures, export
  vide/erreurs explicites et annulation. Introduire caches et export
  incrémental uniquement avec des mesures. Essayer les coordonnées relatives
  et USD lorsque le besoin de shot layers est démontré.
- **Release — pipeline studio** : vérifier les versions de Blender utilisées,
  tests de non-régression des plans, profils LOD documentés, licences/attributions
  des bibliothèques et assets. Concevoir une commande MCP bornée et validée
  seulement sur un cœur CLI stable. Rattle reste indépendant ; aucun blocage
  du build si le compilateur expérimental n'est pas disponible.

**Critère de comparaison avec MiEx :** même monde, sélection, fidélité,
politique de grottes, ressources et caméra. Mesurer export et import
séparément, avec pic RSS et ensemble des fichiers. Les gains mesurés entre
les deux modes de Animatic Studio ne sont pas des gains face à MiEx.
