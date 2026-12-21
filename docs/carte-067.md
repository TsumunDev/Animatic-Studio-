# Carte native 0.6.7 — mesures Windows

Le menu Vue permet de cadrer la sélection ou de passer à un pixel par bloc. Au survol, X/Z correspondent au bloc sous le pointeur. Le signe ≈ prévient que la hauteur provient d’un échantillon à distance. Le relief utilise quatre voisins, les courbes d’altitude sont espacées de 16 blocs, la profondeur des eaux est plafonnée visuellement à 16. Teintes de biome et couleur dominante restent des approximations 2D. Le zoom ne change jamais le maillage exporté.

Le moteur Rust lit les colonnes sur des travailleurs sans lancer un processus par tuile. Cache de colonnes par chunk (48 Mio, 8 192 chunks au maximum), puis cache des images des fenêtres (24 Mio, 64 entrées). Ces budgets ne couvrent ni les données temporaires ni les textures GPU. En mode équilibré et détail, les fenêtres proches jusqu’à 19 chunks de côté visent un échantillon par bloc, dans la limite de 102 400 échantillons par requête.

## Comparaison des versions livrées

Windows 11 Famille 10.0.26300, Ryzen 5 7535HS, 31,32 Gio, RTX 2050 et Radeon (adaptateur actif non identifié). Copie Java 26.3 de 4 096 chunks. Trois paires alternées dans la même session, cache système non purgé. Même cadrage X 113…206 et Z −66…1 en chunks, 33 tuiles dont 16 HD et 262 144 texels HD peuplés au pas de deux blocs. Temps du processus jusqu’à fermeture automatique après dessin du terrain visible. Mémoire résidente maximale du processus principal relevée toutes les 50 ms, hors enfants.

| Version | Temps des essais en ms | Médiane | Pic résident médian |
|---|---|---|---|
| 0.6.5 | 8081,1 / 8079 / 7839,1 | 8,079 s | 119,55 Mio |
| 0.6.7 | 2783,7 / 2836,4 / 2663,7 | 2,784 s | 132,71 Mio |

Temps médian réduit de 65,5 %, avec 13,16 Mio de plus sur le processus principal. La mesure ne permet pas de comparer les pics cumulés de tous les processus. Dans le scénario de mouvement 0.6.7, panoramique et zoom autour de (2560, −512) de 4 à 16 chunks, 540 intervalles CPU egui sur 3 essais, médiane 6,913 ms, p95 8,361 ms et maximum 14,917 ms. Le centre atteint le pas d’un bloc sur 534 intervalles. Durées totales 11,48 / 2,18 / 2,13 s, premier lancement atypique inclus. Ces intervalles ne mesurent pas les images effectivement présentées par le GPU.

## Sonde MiEx

Même copie, 24 vues successives de 8 × 8 chunks décalées de 1 chunk sur X depuis (145, −42), 128 × 128 pixels, 248 chunks distincts. Un passage par configuration. MiEx génère puis dessine les images de chunks, Animatic Studio calcule puis copie les rasters CPU. La palette PNG résout 15 des 16 couleurs du trajet. Vérification séparée de la lecture Rust contre le parcours CLI sur 414 208 échantillons. Le relief, les couleurs et les caches diffèrent.

| Ressources par priorité | Initialisation MiEx avec monde | Préparation palette Animatic Studio | MiEx premier / second passage | Animatic Studio premier / colonnes en cache / fenêtres identiques |
|---|---|---|---|---|
| base_resource_pack | 4,477 s | 574 ms | 2509 / 6,07 ms | 438 / 94 / 0,298 ms |
| GXOverride puis base_resource_pack | 7,383 s | 735 ms | 2161 / 3,06 ms | 432 / 94 / 0,256 ms |

La préparation de palette seule n’est pas un temps d’ouverture. MiEx réutilise ses images en deuxième passe alors que le test intermédiaire Rust recalcule la couleur. Aucun classement global de fluidité, qualité ou vitesse d’export 3D ne peut en être déduit.

## Reproduction

Depuis la racine, utiliser une copie fermée du monde et un nouveau préfixe de sortie pour chaque essai.

~~~powershell
foreach ($i in 1..3) {
  foreach ($v in '0.6.5','0.6.7') {
    & ./benchmarks/map-window.ps1 -Version $v -World $world -Out "$out/altern-$v-$i" -Mode complete -Trials 1
  }
}
& ./benchmarks/map-window.ps1 -Version '0.6.7' -World $world -Out "$out/motion" -Mode motion -Trials 3
~~~

Voir [les relevés](../benchmarks/qa-0.6.7/), [la sonde Java](../benchmarks/MapReference.java) et [le périmètre MiEx](parite-miex.md). Garder séparés les temps de lancement, de calcul, de réutilisation et de présentation.
