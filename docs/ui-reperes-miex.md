# Repères MiEx pour Animatic Studio

Dépôt public : https://github.com/BramStoutProductions/MiEx
Révision locale consultée : 631e9fc2fde8c749bf59d4c3495492e62a83ef6c.
Le clone est un dossier de référence distinct. Aucun code, icône ni asset
de MiEx n'a été repris dans Animatic Studio.

| Observation dans MiEx | Transposition Animatic Studio |
| --- | --- |
| MainWindow.java, lignes 138–162 et 198–215 : barre haute, carte centrale dominante, packs à droite, progression au pied. | Reprendre cette disposition en Rust avec une identité Animatic Studio. |
| ToolBar.java, lignes 144–516 : groupes monde/dimension, bornes et origine, zoom, qualité, export. | Grouper les commandes existantes ; ne pas présenter la hauteur, le LOD, les tuiles ou USD comme fonctionnels avant leur raccordement. |
| WorldViewer2D.java, lignes 640–866 et 984–1007 : glisser gauche pour la sélection, droite pour le déplacement, molette pour zoomer. | Reproduire les gestes et l’ordre de travail sur le vrai aperçu Rust. |
| ResourcePackSelector.java, lignes 92–169 et ResourcePacks.java, lignes 414–434 : liste active ordonnée, priorité en haut. | Afficher priorité en haut et inverser l'ordre à la frontière avec le pont actuel, dont le dernier pack gagne. |
| Exporter.java, lignes 224–255 et 378–421 : production par tuile, fichiers intermédiaires, conversion et nettoyage. | Prochaine étape de taille : mesurer le découpage par tuile, les coutures et les pics mémoire sur un vrai plan avant de promettre un gain. |

Prochaine parité à chercher : cadrage Y et origine mémorisable, qualité par
zone (premier/arrière-plan), export par tuiles, eau/lumière/biomes et
comparaison réelle de deux sorties à cadrage et qualité égaux. Le moteur et
la nouvelle fenêtre sont des composants Rust distincts du pont Blender.
