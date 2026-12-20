# Geonexis • Documentation

Geonexis Studio ouvre une sauvegarde Minecraft Java, la parcourt en carte 2D et exporte une sélection vers Blender. L'interface et le lecteur sont en Rust ; la création des scènes Blender utilise son API Python.

| Je veux… | Point de départ |
| --- | --- |
| Reprendre le développement ou planifier une mise à jour | [Handoff 0.7.1](HANDOFF.md) · [Roadmap par version](feuille-de-route-java.md) |
| Lancer Geonexis, ouvrir une carte ou régler l'aperçu | [Installation et utilisation](utilisation.md) |
| Exporter des textures, des secteurs ou un plan NewWorld | [Export Blender et dépannage](export-blender.md) |
| Compiler, trouver le code ou reproduire un test | [Architecture pratique et contrôle qualité](architecture-pratique.md) |
| Exporter une grande sélection Java dans un fichier autonome | [Navigation et reprise](utilisation.md#export-071) · [Mode compact et mesures 0.7.1](export-071.md) · [Comparaison MiEx](export-069.md) · [Feuille de route Java](feuille-de-route-java.md) |
| Retirer des blocs ou des secteurs, choisir une origine et créer un seul fichier | [Export 0.6.8 et mesures](export-068.md) |
| Vérifier le détail et la vitesse de la carte | [Carte 0.6.7 et banc Windows](carte-067.md) |
| Voir ce qui a changé | [Journal des versions](CHANGELOG.md) |
| Comparer aux commandes et réglages MiEx | [Audit de parité avec sources épinglées](parite-miex.md) |

Depuis une copie des sources, suis [la construction Windows](../README.md). Une fois l’application installée, commence par **Lancer-Geonexis.cmd**, puis ouvre une copie fermée de ton monde. Pour un premier essai, exporte une petite sélection texturée, puis passe aux secteurs pour un plan étendu.

L'application lit les sauvegardes ; elle ne les modifie pas. Les anciens guides et preuves servent d'archives : pour savoir ce qui fonctionne maintenant, utilise les guides de ce dossier.
