# Geonexis

Geonexis ouvre une sauvegarde **Minecraft Java** en lecture seule, affiche sa carte et exporte une sélection vers Blender ou OBJ. L’interface et le moteur sont écrits en Rust. Le pont Blender utilise Python pour résoudre les ressources et construire la scène.

[Prise en main](docs/utilisation.md) · [Handoff 0.7.0](docs/HANDOFF.md) · [Roadmap](docs/feuille-de-route-java.md) · [Parité MiEx](docs/parite-miex.md) · [Documentation](docs/README.md)

## Construire la 0.7.0 sous Windows

Ce dépôt contient les sources. Les exécutables, mondes, JAR, packs et scènes de démonstration restent locaux. Pour une installation déjà compilée, lance directement **Lancer-Geonexis.cmd**.

Sur une copie neuve, utilise Rust stable avec Cargo, une chaîne de compilation Windows compatible et PowerShell. Le frontal demande au moins Rust 1.95. Depuis la racine du dépôt, lance une fois la construction.

```powershell
.\build-windows.ps1
```

Le [script](build-windows.ps1) compile les deux projets avec leurs fichiers de verrouillage, réunit le moteur, la fenêtre et le pont dans `releases/0.7.0/` et refuse de remplacer une installation. Double-clique ensuite sur [Lancer-Geonexis.cmd](Lancer-Geonexis.cmd) ou sur `releases/0.7.0/bin/geonexis-native.exe`. Pour compiler sans le script, voir [le guide technique](docs/architecture-pratique.md).

## Exporter une carte texturée

1. Dans **Monde…**, choisis une copie fermée de la sauvegarde, puis la dimension Java. Sélectionne une zone sur la carte ou utilise **Bornes…** en coordonnées de chunks.
2. Choisis ton JAR client de même version et les packs nécessaires. Le premier pack de la liste est prioritaire. Indique Blender dans **Outils** si nécessaire. Le mode compact utilise le Python intégré à Blender. Les autres parcours peuvent demander un interpréteur Python séparé.
3. Choisis **Blender (.blend)** puis **Textures Minecraft** et laisse la scène compacte active. Pour les grandes zones, utilise **Éditer FG**, marque les secteurs à montrer et coche **N’afficher que le premier plan à l’ouverture**.
4. Coche **Ouvrir Blender après l’export** et clique sur **Exporter…**. Donne un nom neuf hors de la sauvegarde. Dans Blender, déplie **Geonexis Background** et active l’écran d’une zone pour la montrer. Les zones masquées restent actives au rendu.

## Résultats et limites

Sur la copie Java 26.3 de référence, Blender 5.3.1 sous Windows a rouvert un fichier de **151,4 Mo** couvrant **1 024 × 1 024 blocs**, sur toute la hauteur. Les 1 024 secteurs ont été vérifiés par lots. La vue initiale montre les 64 secteurs centraux. L’affichage simultané de toute la carte a dépassé la limite mémoire du banc lors d’un essai préalable.

Les fluides, les teintes de biomes, les modèles spéciaux et les animations restent incomplets. Les mesures de la 0.7.0 portent sur des cas précis. Les réglages de rendu diffèrent encore de MiEx.

- [Protocole, mesures et limites de la 0.7.0](docs/export-070.md)
- [Comparaison sur 512 × 512 blocs](docs/export-069.md)
- [Filtres, exclusions et objets individuels](docs/export-068.md)
- [Historique des versions](docs/CHANGELOG.md)
