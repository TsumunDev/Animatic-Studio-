# Contrôle de fidélité texturée — données synthétiques

Depuis la racine de Geonexis, avec le binaire 0.3 et Blender installés :

```text
python3 fixtures/check_fidelity.py --geonexis target/release/geonexis --blender /usr/bin/blender
```

Sous Windows, remplacer les deux chemins par ceux de `geonexis.exe` et de
`blender.exe`. Le script crée puis supprime ses propres fichiers temporaires.
Pour garder les sources de la scène en vue d'un test manuel :

```text
python3 fixtures/generate_fidelity.py nouveau-dossier-fixture
```

Sélection de test : chunk 0,0 uniquement. Les deux mondes générés diffèrent
uniquement dans les noms des champs NBT de la palette (`Name/Properties`
et `id/properties`). Leurs JSON décrivent des formes inventées et les PNG
2 × 2 sont produits à partir de couleurs écrites dans le générateur. Aucun
asset de Minecraft, pack tiers ni monde réel n'est inclus.

Le contrôle compare les flux Rust des deux dialectes, vérifie que les entrées
n'ont pas changé, puis ouvre de nouveau dans Blender chacune des deux scènes
produites par le pipeline. Il vérifie la silhouette des deux dalles, le sens
des deux escaliers, le bras conditionnel de la clôture, le rectangle et la
rotation UV, la liaison alpha, la teinte fixe du dessus du cube et le PNG
effectivement embarqué. Dans la seconde scène, le dernier pack ZIP prioritaire
remplace uniquement le PNG, sans changer les modèles ni la géométrie.

Ces tests ne prouvent pas le rendu exact de l'eau, de l'éclairage, des biomes,
des textures animées ou des modèles reçus au lancement depuis des mods.
Ils ne mesurent ni la parité complète Minecraft/MiEx ni les performances de
Geonexis sur une sauvegarde de production.
