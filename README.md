# Geonexis

Geonexis ouvre une sauvegarde **Minecraft Java** en lecture seule, affiche sa carte et exporte une sélection vers Blender ou OBJ. L’interface et le moteur sont écrits en Rust. Le pont Blender utilise Python pour résoudre les ressources et construire la scène.

[Prise en main](docs/utilisation.md) · [Handoff 0.7.1](docs/HANDOFF.md) · [Roadmap](docs/feuille-de-route-java.md) · [Parité MiEx](docs/parite-miex.md) · [Documentation](docs/README.md)

## Construire la 0.7.1 sous Windows

Ce dépôt contient les sources. Les exécutables, mondes, JAR, packs et scènes de démonstration restent locaux. Pour une installation déjà compilée, lance directement **Lancer-Geonexis.cmd**.

Sur une copie neuve, utilise Rust stable avec Cargo, une chaîne de compilation Windows compatible et PowerShell. Le frontal demande au moins Rust 1.95. Depuis la racine du dépôt, lance une fois la construction.

```powershell
.\build-windows.ps1
```

Le [script](build-windows.ps1) compile les deux projets avec leurs fichiers de verrouillage, réunit le moteur, la fenêtre et le pont dans `releases/0.7.1-adaptive/` et refuse de remplacer une installation. Double-clique ensuite sur [Lancer-Geonexis.cmd](Lancer-Geonexis.cmd) ou sur `releases/0.7.1-adaptive/bin/geonexis-native.exe`. Pour compiler sans le script, voir [le guide technique](docs/architecture-pratique.md).

## Exporter une carte texturée

1. Dans **Monde…**, choisis une copie fermée de la sauvegarde, puis la dimension Java. Sélectionne une zone sur la carte ou utilise **Bornes…** en coordonnées de chunks.
2. Choisis ton JAR client de même version et les packs nécessaires. Le premier pack de la liste est prioritaire. Indique Blender dans **Outils** si nécessaire. Le mode compact utilise le Python intégré à Blender. Les autres parcours peuvent demander un interpréteur Python séparé.
3. Choisis **Blender (.blend)** puis **Textures Minecraft** et laisse la scène compacte active. Pour les grandes cartes, clique sur **Navigation 8 × 8** puis **Préparer l’ouverture progressive**. Le premier plan marqué est conservé ou le centre est choisi si rien n’est marqué.
4. Consulte **Estimation avant export**, en particulier la RAM de la vue entière. Clique sur **Exporter…** et donne un nom neuf hors de la sauvegarde. Dans Blender, **Échap** arrête l’ajout de zones. Pour reprendre la navigation sur le fichier d’origine, utilise **Ouvrir toute la carte par zones…** dans Geonexis. Un double-clic direct sur le fichier garde la visibilité enregistrée.

## Résultats et limites

La 0.7.1 adaptative atteint **11,51 images/s** sur 1 536 × 1 024 blocs avec les 24 zones visibles ensemble, contre 6,87 dans la série témoin. Le pic RAM de Blender passe de 10,00 à 8,35 Gio. Le fichier passe de 160,8 à 176,4 Mo. Le contrôle des 47 439 741 surfaces retrouve les 96 secteurs sans écart à la précision du banc. Le panorama reste saccadé sur la RTX 2050 du banc. Ces mesures concernent Windows, Blender 5.3.1 et la vue solide texturée sous Vulkan. Aucun LOD automatique.

Le volet **Fusion par texture** permet de conserver des surfaces unitaires sur des textures précises. [Réglages et import MiEx](docs/utilisation.md#export-071).

La limite compacte est de **6 144 chunks**. Les budgets de faces, de sections et de positions peuvent arrêter un export plus petit. Les fluides, les biomes, certains blocs spéciaux et les animations restent incomplets. La zone élargie contient notamment des pots décorés de substitution.

## Pour aller plus loin

- [Mesures, modes de partage et limites de la 0.7.1](docs/export-071.md)
- [Protocole, mesures et limites de la 0.7.0](docs/export-070.md)
- [Comparaison sur 512 × 512 blocs](docs/export-069.md)
- [Filtres, exclusions et objets individuels](docs/export-068.md)
- [Historique des versions](docs/CHANGELOG.md)
