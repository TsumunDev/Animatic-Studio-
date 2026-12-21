# Animatic Studio 0.7.1 · scènes compactes Java

[Reprise](HANDOFF/README.md) · [Référence 0.7.0](export-070.md) · [Feuille de route](feuille-de-route-java.md)

## 0.7.1 Rivage · navigation and compact scene appearance

[Raw draws](../benchmarks/qa-0.7.1/rivage/viewport.json) · [Incomplete runs](../benchmarks/qa-0.7.1/rivage/incomplete.json) · [Exports](../benchmarks/qa-0.7.1/rivage/exports.json) · [Reopened files](../benchmarks/qa-0.7.1/rivage/reopen.json) · [Tests](../benchmarks/qa-0.7.1/rivage/tests.txt)

### 1,536 × 1,024 blocks

On Windows 11, Blender 5.3.1, RTX 2050 4 GiB, Vulkan, solid texture view at 1,048 × 683, the close orbit reached **15.95 FPS** in the median of five runs. This historical measurement carries no frame rate requirement. Use the six-region Java 26.3 Overworld and the matching client with no additional packs. The comparison uses the unchanged static appearance, Y −64 to 319, no exclusions, cave removal, LOD or reductions in texture resolution. The optional water, biome and animation settings have a separate test below.

| Mode and report | FPS | p95 frame time | Peak Blender working set | Active quads |
|---|---:|---:|---:|---:|
| Orbit close, `prior`, one run in this session | 12.35 | 89.59 ms | 5.61 GiB | 17,760,036 |
| Rivage close, median of five runs | 15.95 | 77.77 ms | 5.36 GiB | 16,154,345 |
| Rivage 1,536 × 1,024 full panorama, `farRepeat` | 9.02 | 137.60 ms | 7.96 GiB | 28,222,698 |
| Orbit 1,024² full, `priorPair` | 13.22 | 93.60 ms | 5.46 GiB | 18,429,679 |
| Rivage 1,024² full, same file, `mid` | 12.11 | 112.56 ms | 5.41 GiB | 18,429,679 |

The first series (`flyFinal`, `flySecond`, `flyThird`) measured 16.56, 16.11 and 15.95 FPS. After the change to long translations, a repeat during compilation (`followRepeat`) reached 10.45 FPS. The final back-to-back comparison measured 13.92 FPS for Orbit (`priorRepeat`) and 14.03 FPS for Rivage (`followIdle`). Peak RAM went from 5.68 to 5.34 GiB and sampled dedicated GPU memory from 2.80 to 2.55 GiB. The p95 frame time worsened from 88.32 to 102.71 ms. The two versions use the same camera and different prefetch policies. Each includes 35 completed draws at distance 160 with 30 timed intervals. No off-screen selection omitted a box intersecting the camera in any of the 175 samples. The active count is the last sample. Median peak dedicated GPU memory sampled for Blender was 2.55 GiB. System load varied, including concurrent builds. The earlier Orbit series reached 18.51 FPS. The same-session difference is insufficient to establish a repeatable speedup across sessions. The 1,024² panorama slowed down in this pair.

Rivage stores a box for each mesh, including the extent of every prototype used by Geometry Nodes. The launcher tests these boxes against the side planes, prepares an 80° arc on each side and deactivates whole collections when empty. On a long translation or large zoom it narrows speculative rotation to 20° on each side and updates the dependency graph between releasing the old sectors and enabling the next ones. All boxes in the current view keep the same 18% margin. Progressive opening waits for three draws between batches after warm-up. Initial framing is held constant in the close test to avoid uncontrolled zoom during warm-up. A pilot with eight spatial subsets per sector increased stored quads to 3,838,769 and hit the free-memory guard. It was discarded.

The [four-stop travel check](../benchmarks/qa-0.7.1/rivage/move5.json) jumps from the centre to 12%, 88% and back to 50% on both map axes. The full rotation cache and a trial refilling it in stages both hit the system memory guard. Narrowing speculation after translations completed all four stops with a 5.64 GiB process peak. At distance 160 the jumps settled in 1.32, 3.77 and 1.65 seconds. The centre required the same 62 objects before and after the trip, all visible. The cache occupied 52 sectors initially and 35 on return. The check compares projected object identities on return, since the extra off-screen sectors now depend on motion. Saving a temporary copy restored authored visibility. This test checks settled views and does not guarantee uninterrupted drawing during jumps.

The first full panorama did not finish loading within the benchmark deadline. The repeat reached the complete view in 36.78 s, with 3.80 GiB of sampled dedicated GPU memory and 0.69 GiB shared. All 24 zones were active. The earlier Orbit median of 12.11 FPS was measured under different load. There is no demonstrated gain in full panorama FPS. Large zooms can require almost the entire scene to become resident.

The full export took 96.54 s in one run, with peak working sets of 1.92 GiB for Blender and 291.47 MiB for Rust, and produced 181,686,026 bytes. All 96 sectors reopened with 28,222,698 quads, 18,008,672 instance points, 3,048,861 stored polygons and 476 images. The 512² and six-region scenes matched Orbit in `compact_buffers.py`. It checks mesh coordinates, transforms, vertex indices, UVs, face materials, point indices, collection membership, image assignments and packed bytes before realization. This comparison does not prove pixel identity with Minecraft or MiEx.

### 512 × 512 reference

Use the original 0.7.0 dense file and the compressed MiEx USD import from the Orbit series on the same Java selection. Both were reopened for this test. Scene representations differ. These are viewport measurements, not timings of a new MiEx export. No MiEx FPS is inferred for the six-region selection.

| Scene | First run FPS | Second run FPS | Second p95 | Second peak RAM |
|---|---:|---:|---:|---:|
| Rivage, `rivage512` and `gx` | 26.93 | 32.48 | 47.56 ms | 2.03 GiB |
| Animatic Studio 0.7.0, `legacy512` and `old` | 6.14 | 9.86 | 132.27 ms | 3.53 GiB |
| MiEx, `base512` and `mx` | 6.75 | 4.83 | 342.10 ms | 5.80 GiB |

### P2 verification

The packaged 64² exports using two and four chunks per sector matched on 77,606 faces carrying corner data. The test found 24 colours, 560 water faces including 26 sloped faces and nine changing texture resources. It checked the frame range, frame changes and return to frame 1 after reopening without auto-execution. It also checked a non-zero first texture frame, unequal durations and malformed sequences. Missing biome definitions used the reported `biome_default_color` fallback. No texture was missing. The combined cave filter on that area produced 50,057 quads and reopened successfully. This deliberately changes the scene and is excluded from all full-detail benchmarks.

The resume check used chunks X 128…143 and Z −48…−33 with origin 2303, 185, −512, sector side 4, `@flags` from below and the same `--appearance` JSON without the two offset lists. Set `--work` to a fresh local directory and `--watch` to an empty stop directory. Removing the stop directory after five completed batches produced no final scene. Running with origin X 2305 reused zero sectors. Repeating at X 2303 reused five of sixteen. A clean run without `--work` matched the resumed mesh, UV, material and packed image fingerprints. On this 256² file, `-Mode initial` measured 43.58 FPS, 26.04 ms p95 and 1.32 GiB peak RAM in one run (`effects`). This was a solid texture orbit and did not measure animated material preview or timeline playback.

### Automated checks

Both locked Rust workspaces passed formatting, check, Clippy with warnings denied, release tests and release builds. The core suite ran 71 library and five integration tests. The native suite ran 62 tests. All six opt-in routes ran separately with local fixtures. The two Python suites ran 25 and 27 tests, with one Windows symlink check skipped. The asset-only rerun is a subset. See [the recorded summaries](../benchmarks/qa-0.7.1/rivage/tests.txt) and the [window smoke test](../benchmarks/qa-0.7.1/rivage/window.json).

### Reproduce Rivage

Use the PowerShell variables and selection commands in the Orbit section below with `$r = 'releases/0.7.1-rivage'`, a new output directory and closed local saves. Use `-Mode follow` for close orbit, `travel` for jumps, `progressive` for panorama and `initial` for all 512² scenes. Keep the 11,776 MiB process guard and 3 GiB system reserve. Run `compact_validate.py` on each export. For the two matching static files, `$orbit` points to the directory containing the previous Orbit exports.

```powershell
foreach ($file in 'entire','small') {
    & $b @base --python benchmarks/compact_buffers.py -- "$orbit/$file.blend" "$out/$file.blend"
}
$style = '{"offset_xz":"short_grass,tall_grass,fern","offset_y":"short_grass,fern","biomes":true,"fluids":true,"animate":true,"fps":30,"first":1,"last":180,"gamma":110,"emission":150,"max_name":32,"alpha_cutoff":20,"phase":3}'
$probe = @(135,-34,138,-31,'--origin',2191,100,-512)
$flags = @('--geonexis',"$r/bin/geonexis-studio.exe",'--assets',$jar,'--scene-preset','raw','--y-range=-64,319','--dense')
foreach ($side in 2,4) {
    & $b @base --python "$r/studio/blender_compact.py" -- $world "$out/shore$side.blend" @probe @flags --side $side --appearance $style
}
& $b @base --python benchmarks/check_appearance.py -- "$out/shore2.blend" "$out/shore4.blend"
& $b @base --python "$r/studio/blender_compact.py" -- $world "$out/both.blend" @probe @flags --side 2 --appearance '{"cave_search":true}' --rules 'hide;fill'
```

## 0.7.1 Orbit · exploration et secteurs réutilisables

[Utilisation](utilisation.md#export-071) · [Relevés de vue](../benchmarks/qa-0.7.1/orbit/viewport.json) · [Exports](../benchmarks/qa-0.7.1/orbit/exports.json) · [Réouvertures](../benchmarks/qa-0.7.1/orbit/reopen.json) · [Tests](../benchmarks/qa-0.7.1/orbit/tests.txt)

### Vue rapprochée et panorama

Windows 11, Blender 5.3.1, RTX 2050 de 4 Gio, Vulkan, vue solide texturée 1 048 × 683. Même Overworld Java 26.3, client de même version, sans pack supplémentaire. Hauteur −64 à 319, aucun filtre ni LOD. Le 1 536 × 1 024 couvre six régions et 6 144 chunks. Le banc compte 30 intervalles après amorçage sur 35 dessins. Chaque colonne donne la médiane de trois ouvertures séparées. La RAM est le maximum résident Windows du processus Blender. Le GPU est échantillonné par processus, les deux maxima ne sont pas forcément simultanés.

| Sélection et série | Images/s | p95, ms | Premier dessin mesuré, s | Pic RAM, Gio | GPU dédié / partagé, Gio |
|---|---:|---:|---:|---:|---:|
| 1 536 × 1 024, proche, 96 secteurs actifs (`full`) | 9,07 | 133,31 | 23,21 | 8,23 | 3,74 / 0,74 |
| Même fichier et cadre, **Explorer de près…** (`fly`) | **18,51** | **61,71** | 17,80 | **5,67** | **3,05 / 0,15** |
| 1 536 × 1 024, panorama intégral (`far`) | 12,11 | 97,19 | 25,09 | 8,24 | 3,72 / 0,70 |
| 1 024², panorama adaptatif remesuré (`base`) | 20,01 | 57,11 | 14,94 | 5,46 | 3,28 / 0,15 |
| 1 024², panorama Orbit (`pairFinal`) | 19,26 | 59,83 | 15,24 | 5,44 | 3,31 / 0,15 |

La rotation proche vise Y 80 à distance 160. **Explorer de près…** conserve dans la vue 17 760 036 des 28 222 698 quads pendant cette rotation. Ce gain vient principalement de la désactivation temporaire des secteurs hors champ. Les données restent dans le fichier, le rendu reste complet. Sur 105 dessins, le contrôle des huit coins de chaque boîte masquée n’a trouvé aucun secteur susceptible de couper le cadre. Le contrôle séparé des 96 secteurs rouverts vérifie les boîtes sur la géométrie évaluée. La valeur de 18,51 images/s ne s’applique ni à la vue entière ni aux translations rapides.

[Trajet avec sauts et sauvegarde sur copie](../benchmarks/qa-0.7.1/orbit/travel.json). Au centre, au nord-ouest, au sud-est et au retour, le nombre de secteurs actifs est de 57, 31, 30 et 57. Le contrôle après déplacement aboutit en 0,30, 1,11, 2,33 et 2,99 s, vérification à partir de 0,25 s. Il porte sur la visibilité stabilisée. Des pauses ou des trous temporaires sont possibles pendant un saut. Après enregistrement sur copie, les zones retrouvent la visibilité initiale et le chemin de la scène ouverte reste inchangé.

La première variante qui changeait les secteurs à chaque rotation (`followB`) chutait à 7,48 images/s et 601 ms de p95. Le lanceur prépare désormais 24 angles autour du pivot, avec une marge de 25 % et un contrôle du champ courant. Une activation simultanée de cette orbite (`near1` à `near3`) donnait 19,10 images/s mais 3,81 / 1,55 Gio côté GPU. L’activation progressive retenue réduit ce pic. Les autres variantes intermédiaires du journal restent exploratoires. Le premier panorama `far1` a subi une charge concurrente et reste compté à 9,39 images/s, suivies de 12,11 et 12,16. La cible historique de 21,15 images/s sur 1 024² reste ouverte. La baisse de 3,7 % face au témoin remesuré ne permet pas de revendiquer une accélération sur cette taille.

Deux derniers essais sur copies 1 024² en `-Mode progressive` restent hors distribution. En joignant dans Blender les objets de chaque secteur après réalisation (`GeometryNodeJoinGeometry` et `GeometryNodeObjectInfo`, séries `join`), la cadence varie de 21,50 à 12,53 images/s pour environ 6,0 Gio. Le témoin intercalé `same1` donne 19,16 images/s, le second témoin a été écarté avant lancement faute de marge mémoire. Dans une copie Rust compilée en release, le seuil `batch.pending` de `produce` passe de 400 000 à 700 000 en mode dense 8 × 8 (`longer`). Les points tombent à 11 772 514 et les faces stockées montent à 2 201 970. Le fichier pèse 129 672 477 octets. Les trois passages donnent 15,55, 17,52 et 21,80 images/s. La charge du poste a varié et aucune des variantes ne démontre un gain stable.

### Géométrie, ressources et comparaison à MiEx

Le moteur compare un pavage supplémentaire aux balayages existants et réutilise des groupes de faces incluant des rectangles courts. Les Geometry Nodes réalisent toujours les instances par secteur. Sur le grand cadre, les points passent de 18 649 159 à 18 008 672, les quads évalués de 28 253 410 à 28 222 698. Le fichier augmente de 176 382 360 à 181 666 122 octets. L’export `entire` prend 83,65 s sous charge variable, `pair` 46,39 s pour 116 937 314 octets, `small` 20,89 s pour 36 044 536 octets. Ces durées isolées ne démontrent aucun gain de temps d’export.

Contrôle du regroupement sur six régions avec `benchmarks/compact_surface.py`. Entre `export-orbit` (témoin intermédiaire avec pots corrigés, avant regroupement des rectangles courts) et `export-entire` (distribution retenue), les 96 secteurs et les 47 440 392 surfaces unitaires correspondent. Le banc déplie les rectangles, conserve les doublons et compare positions et UV des quatre coins dans l’ordre à 0,0001 près, avec signature de matériau et empreinte des images intégrées. Cette comparaison isole le regroupement. Elle ne démontre pas une identité avec l’ancienne version qui remplaçait les pots.

Les 159 faces de substitution de pots décorés de la version adaptative sont remplacées. La réouverture donne 476 images, 542 matériaux, aucun substitut et 47 440 392 surfaces avant fusion. Le modèle statique lit les quatre motifs NBT reconnus. Une comparaison visuelle des orientations avec le client et les packs reste nécessaire. Les approximations sur l’eau et les blocs immergés subsistent.

Sur 512², X 128…159 et Z −48…−17, ouverture directe des trois fichiers sur la même zone. Un passage chacun, temps au premier dessin et pic RAM Windows. Les témoins 0.7.0 et MiEx sont les fichiers déjà exportés, rouverts dans la même session de mesure.

| Source | Images/s | p95, ms | Premier dessin, s | Pic RAM, Gio |
|---|---:|---:|---:|---:|
| Orbit (`new512`) | 48,50 | 22,48 | 8,67 | 2,14 |
| 0.7.0 (`old512`) | 13,76 | 88,32 | 10,41 | 3,55 |
| MiEx, import USD compressé (`mx512`) | 9,99 | 110,62 | 19,71 | 5,65 |

Les scènes MiEx et Animatic Studio n’ont pas la même représentation des modèles et des matériaux. Aucun débit MiEx n’est attribué aux grandes tailles après les arrêts mémoire documentés plus bas. Sur 512² entre Animatic Studio adaptatif et Orbit, les 8 138 893 surfaces des 16 secteurs correspondent à la précision du banc. Les rendus Workbench paysage et feuillage ont un écart absolu moyen de 0,033 et 0,072 sur 255. Respectivement 0,065 % et 0,205 % des pixels diffèrent de plus de 10 sur au moins un canal. Les images ne sont donc pas strictement identiques.

### Reprise, régions et rayons

- Sur le cadre 256² X 128…143, Z −48…−33 et origine 2303, 185, −512, arrêt après cinq secteurs de 4 × 4 chunks. Aucun fichier final publié. Relance à X 2305, zéro secteur repris. Retour à X 2303, cinq repris sur seize et dossier de travail vide après publication. Le fichier neuf et la reprise ont les mêmes 2 388 857 surfaces. La grille et la palette sont relues, le secteur en cours est recalculé et Blender reconstruit sa scène. Le journal gx2 conserve le travail de maillage Rust terminé.
- Même cadre, lot de deux régions superposées, secteurs de 8 × 8 chunks, partitionnement de rayons désactivé puis activé. Les deux sorties correspondent sur les quatre secteurs et les 2 388 857 surfaces. Le compteur d’objets maillés passe de 16 à 32. Le lot produit des fichiers autonomes, sans découper les chevauchements entre fichiers.
- Cycles CPU, quatre fils, 320 × 180, deux échantillons, deux rebonds, ordre sans / avec / avec / sans. Les deux moyennes du plan large et du plan serré sont respectivement de 1,34 et 1,09 s sans partitionnement, 1,26 et 1,10 s avec. Les temps comprennent la préparation du rendu. Une comparaison géométrique tournait aussi sur la machine. Ces essais courts ne justifient pas l’activation par défaut.
- Sur Windows, la lecture Rust démarre avec un, deux, quatre ou huit lecteurs selon les paliers de RAM disponible de 3 584, 4 608 et 8 192 Mio. Le processeur et le nombre de chunks bornent ce choix. Le banc a utilisé huit lecteurs. Les autres paliers sont vérifiés en test unitaire. Le réglage ne limite pas la mémoire totale de Blender.

### Vérifications de la distribution

Le 20 décembre 2026, les contrôles `cargo fmt --check`, `cargo check --release --locked`, `cargo clippy --release --locked --all-targets -- -D warnings`, `cargo test --release --locked` et `cargo build --release --locked` ont réussi à la racine et dans `native`. Les suites comptent 64 tests moteur, cinq intégrations et 61 tests du frontal. Les six tests dépendant de ressources locales ont ensuite réussi séparément en release avec `-- --ignored`. Le [contrôle de la fenêtre native](../benchmarks/qa-0.7.1/orbit/window.json) confirme le dessin du terrain Java. Les commandes `python -B -m unittest discover -s studio` et `python -B -m unittest discover -s studio/tests` donnent 51 succès et un test ignoré, faute de pouvoir créer un lien symbolique sous cette configuration Windows. Les images du client, mondes, packs et scènes restent locaux.

### Rejouer les contrôles Orbit

Utiliser PowerShell 7 dans le dépôt. Renseigner `$b`, `$jar`, `$world`, `$largeWorld` et `$out` avec Blender, le client, la copie fermée de quatre régions, celle de six régions et un dossier neuf. Les commandes de mesure GPU requièrent un bureau Windows.

```powershell
$r = 'releases/0.7.1-orbit'
$base = @('-b','--factory-startup','--disable-autoexec','--offline-mode','--python-exit-code','1')
$opts = @('--geonexis',"$r/bin/geonexis-studio.exe",'--assets',$jar,'--side',8,'--scene-preset','raw','--y-range=-64,319','--dense')
$large = @(128,-64,223,-1,'--origin',2815,185,-512,'--focus')
foreach ($x in 5..6) { foreach ($z in 3..4) { $large += @('--foreground',$x,$z) } }
$wide = @(128,-64,191,-1,'--origin',2559,185,-512,'--focus')
foreach ($x in 3..4) { foreach ($z in 3..4) { $wide += @('--foreground',$x,$z) } }
& $b @base --python "$r/studio/blender_compact.py" -- $largeWorld "$out/entire.blend" @large @opts
& $b @base --python "$r/studio/blender_compact.py" -- $world "$out/pair.blend" @wide @opts
& $b @base --python "$r/studio/blender_compact.py" -- $world "$out/small.blend" 128 -48 159 -17 --origin 2303 185 -512 @opts
foreach ($file in 'entire','pair','small') {
    & $b @base "$out/$file.blend" --python benchmarks/compact_validate.py
}
foreach ($i in 1..3) {
    foreach ($mode in 'follow','progressive','progressive-close') {
        ./benchmarks/viewport-windows.ps1 -Blender $b -Scene "$out/entire.blend" -Report "$out/$mode$i.json" -Mode $mode -LimitMiB 11776
    }
    ./benchmarks/viewport-windows.ps1 -Blender $b -Scene "$out/pair.blend" -Report "$out/pair$i.json" -Mode progressive -LimitMiB 11776
}
./benchmarks/viewport-windows.ps1 -Blender $b -Scene "$out/entire.blend" -Report "$out/travel.json" -Mode travel -LimitMiB 11776
./benchmarks/viewport-windows.ps1 -Blender $b -Scene "$out/small.blend" -Report "$out/small.json" -Mode initial
```

Reprendre `initial` sur les deux témoins 512² avec des rapports neufs. Pour les deux fichiers à comparer, utiliser `& $b @base --python benchmarks/compact_surface.py -- $reference $candidate`. Pour la reprise, utiliser le cadre 256² ci-dessus, remplacer `--side 8` par `--side 4` et ajouter `--work $work --watch $watch` avec deux dossiers privés neufs. Retirer le dossier témoin vide après cinq fichiers `.mesh`, attendre l’arrêt puis relancer sans `--watch`. Comparer à une destination neuve sans reprise. Les commandes Workbench figurent sous la série adaptative.

Pour le lot, renseigner `GX_WORLD`, `GX_ASSETS`, `GEONEXIS_BIN`, `BLENDER_BIN`, `GX_PIPELINE` et `GX_REGIONS` avec le monde, le client, le moteur, Blender, `$r/studio/pipeline.py` et un chemin de dossier inexistant. Exécuter `cargo test --manifest-path native/Cargo.toml --release --locked real_regions -- --ignored`. Utiliser ensuite `& $b @base $scene --python benchmarks/compact_cycles.py` sur les sorties numérotées 001, 002, 002 et 001.

## Navigation adaptative · carte de 1 536 × 1 024

Le paquet de cette série est `releases/0.7.1-adaptive/`. Les deux séries précédentes sont conservées plus bas. Utiliser **Navigation 8 × 8** et **Préparer l’ouverture progressive** dans le [panneau compact](utilisation.md#export-071). Pour un fichier déjà exporté avec premier plan, choisir **Ouvrir toute la carte par zones…**. Le nouveau découpage des surfaces exige un nouvel export.

### Mesure du 20 décembre 2026

Windows 11, Blender 5.3.1, RTX 2050, Vulkan. Même Overworld 26.3 de six régions, même client, X 128…223, Z −64…−1 en chunks inclusifs, Y −64…319 en blocs, origine 2815, 185, −512. Préréglage brut, aucun pack supplémentaire, filtre ou LOD. Le premier plan couvre X 5…6 et Z 3…4. Rotation de la vue solide texturée 1 048 × 683 après activation des 24 zones. Les 96 secteurs sont simultanément visibles. Le banc compte 30 intervalles après amorçage et vérifie le total de faces des objets visibles évalués. [Relevés des passages](../benchmarks/qa-0.7.1/adaptive/viewport.json).

| Variante | Quads évalués | Points GN | Images/s | p95 en ms | Pic RAM Windows | GPU dédié / partagé |
|---|---:|---:|---:|---:|---:|---:|
| Navigation précédente, nouvelle mesure | 33 523 145 | 20 999 864 | 6,87 | 164,67 | 10,00 Gio | 3,74 / 1,55 Gio |
| Deux sens de balayage, plans décalés et découpes binaires | 30 450 289 | 20 673 509 | 8,92 | 140,84 | 9,23 Gio | 3,77 / 1,07 Gio |
| Ajout des bandes de texture | 28 253 410 | 19 632 788 | 11,51 | 97,76 | 8,40 Gio | 3,72 / 0,58 Gio |
| Version retenue, médiane de trois ouvertures | **28 253 410** | **18 649 159** | **11,51** | **101,20** | **8,35 Gio** | **3,75 / 0,76 Gio** |

Les trois passages donnent 11,95, 11,49 et 11,51 images/s. Le premier dessin complet arrive en 21,20 s en médiane contre 26,02 s sur le témoin. La RAM échantillonnée atteint 8,20 Gio, le maximum Windows est légèrement supérieur. Les essais OpenGL sur le témoin et sur la variante par bandes se sont arrêtés sous 3 Gio libres. Aucune cadence OpenGL n’est déduite. La mémoire dédiée reste presque pleine. La vue générale demeure sous 15 images/s. Les données concernent la navigation dans cette vue, sans extrapolation au rendu EEVEE ou Cycles.

### Vue rapprochée

Sur le même 1 536 × 1 024, `-Mode progressive-close` conserve le chargement des 24 zones puis rapproche la vue orthographique du centre, distance 160 et hauteur visée Y 80. Un premier couple de mesures a été écarté car la distance du témoin avait changé. Sur le nouveau passage par fichier, distance contrôlée à 160 à chaque dessin, on mesure **8,98 images/s contre 8,87** pour Navigation, p95 de 125,10 contre 127,24 ms. La RAM échantillonnée passe de 9,84 à 8,19 Gio. La cadence est donc pratiquement inchangée de près. Les compteurs de géométrie évaluée sont identiques à ceux des panoramas respectifs. Le changement de cadre ne masque aucune collection. Il reste à profiler le coût des surfaces superposées et des fragments en vue rapprochée.

### Autres tailles de sélection

En reprenant la commande de la série Navigation avec le nouveau paquet, le 1 024² en `-Mode progressive` donne 20,37, 20,31 et 20,04 images/s. La médiane de **20,31 images/s** est légèrement inférieure aux 21,15 de la série précédente. Le maximum de RAM échantillonné passe de 6,23 à 5,37 Gio et le GPU dédié de 3,55 à 3,18 Gio en médiane. Le p95 passe de 53,29 à 54,68 ms. Le premier dessin complet arrive en 14,53 s. Le fichier fait 116 516 657 octets.

Sur 512² à l’ouverture directe, un passage donne 50,12 images/s et 1,95 Gio échantillonnés contre 49,83 et 2,34 Gio pour Navigation. Le fichier fait 36 191 984 octets. Les références antérieures du même cadre mesuraient 14,18 images/s en 0.7.0 et 10,04 sur la scène MiEx recompressée. Elles ne constituent pas une comparaison des rendus de ces moteurs.

### Ce que chaque modification apporte

- Le moteur compare deux balayages de chaque plan et garde celui qui produit le moins de rectangles. Une face peut se répéter même si elle est décalée le long de la normale. Le décalage d’une surcouche est conservé. La possibilité de fusionner ne rend jamais un voisin opaque.
- Une bande UV occupant toute la largeur d’une texture peut se répéter horizontalement, même si sa hauteur ne couvre qu’une image de la planche. Rust teste séparément les deux axes projetés et les deux directions UV après rotation. L’autre coordonnée reste inchangée. La planche intégrée reste entière. Le pont affiche toujours la première image prévue, sans lecture animée.
- Les prototypes composites sont classés selon le nombre de points évités. Si une combinaison est rare, le moteur réutilise un sous-ensemble connu et conserve la face supplémentaire. Le seuil dépend du nombre de faces du modèle. La réalisation dans Geometry Nodes reste par lot. La majorité du gain de cadence vient des fusions. La baisse du nombre de points GN n’a pas donné de gain de cadence supplémentaire mesurable entre les deux dernières variantes.
- Le lanceur interroge la RAM physique disponible sous Windows entre les ajouts. Chaque zone contient son nombre de quads. Le calcul prévoit 320 octets par quad et au moins 64 Mio par zone, avec une réserve de 3 Gio. Si une zone ne tient plus dans la prévision, le chargement s’arrête avec un avertissement et conserve ce qui est visible. Le contenu au rendu reste complet. Sur un ancien fichier sans coût par zone, la prévision utilise une moyenne. Sans mesure système, la progression est limitée à une zone par étape. Ce contrôle ne garantit pas un plafond mémoire et ne mesure pas directement la VRAM.

**Compromis.** Le fichier passe de 160 790 066 à 176 382 360 octets. Un premier réglage à 18 273 676 points produisait 194 022 686 octets. Le compromis retenu conserve 2 852 304 faces stockées, 2 048 prototypes et 474 images. Les 159 faces de substitution du pot décoré subsistent. Les [journaux d’export](../benchmarks/qa-0.7.1/adaptive/exports.json) donnent 68,24 s pour le dernier export contre 60,78 s dans la série précédente. Certains exports ont coïncidé avec des contrôles de surface. Les chronos d’export ne sont donc pas isolés.

### Contrôles de rendu et de réouverture

La [réouverture du fichier autonome](../benchmarks/qa-0.7.1/adaptive/reopen.json) retrouve les maillages évalués des 96 secteurs, 24 zones, quatre secteurs de premier plan, 541 matériaux et 474 images intégrées. Les 64 secteurs du 1 024² totalisent 18 451 549 quads et 348 images.

Les [comparaisons de surface](../benchmarks/qa-0.7.1/adaptive/tests.txt) utilisent `compact_surface.py` avec la même grille et les fichiers Navigation comme références. Le banc déplie chaque rectangle en faces unitaires, regroupe par signature du matériau et image intégrée, garde les doublons et l’ordre des coins, puis compare les coordonnées et UV arrondies à 10⁻⁴. Les **47 439 741 surfaces de la carte 1 536 × 1 024** concordent sur les 96 secteurs, sans groupe différent. Un premier essai intermédiaire a atteint le délai de six minutes. Le contrôle final, effectué par lots de huit secteurs et avec le tri par matériau mutualisé, s’est terminé en 388,41 s pour les deux fichiers. Le pic RAM de cette comparaison est de 3,40 Gio. Les 8 138 893 surfaces du 512² concordent aussi. Les 74 313 du test GXOverride concordent également avec la première 0.7.1, X 135…136, Z −33…−32, origine 2160, 0, −528 et préréglage isométrique. L’absence d’écart entre exports Animatic Studio n’établit pas la fidélité de tous les modèles au jeu.

Sur le 512², `benchmarks/compact_frame.py` compare deux cadrages Workbench en 960 × 640, huit échantillons, avec et sans `--canopy`. L’écart absolu moyen entre les composantes RVB est de 0,093 sur 255 pour le paysage et de 0,131 pour la canopée. Respectivement 0,178 % et 0,354 % des pixels diffèrent de plus de 10 sur au moins un canal. Les images ne sont donc pas strictement identiques.

### Vérification des réglages par texture

Sur X 128…131, Z −48…−45, origine 2303, 185, −512, même plage Y et grille de huit chunks, Blender retrouve **152 132 surfaces unitaires** dans les trois modes. La fusion active laisse 63 899 quads. L’exception `minecraft:block/stone` en laisse 78 145. La fusion désactivée en laisse 152 132. Le test vérifie les surfaces, les doublons, les images, les UV et l’ordre des coins. Le réglage conserve le partage de modèles.

### Commandes de reproduction

Renseigner `$b`, `$jar`, `$largeWorld`, `$out` et `$previousLarge` avec Blender, le client, la copie fermée de six régions, un dossier de sortie neuf et le témoin Navigation. Utiliser PowerShell 7 dans le dépôt. La limite du banc de 11 776 Mio s’ajoute à une surveillance de la RAM physique libre.

```powershell
$r = 'releases/0.7.1-adaptive'
$base = @('-b','--factory-startup','--disable-autoexec','--offline-mode','--python-exit-code','1')
$opts = @('--geonexis',"$r/bin/geonexis-studio.exe",'--assets',$jar,'--side',8,'--scene-preset','raw','--y-range=-64,319','--dense')
$large = @(128,-64,223,-1,'--origin',2815,185,-512,'--focus')
foreach ($x in 5..6) { foreach ($z in 3..4) { $large += @('--foreground',$x,$z) } }
& $b @base --python "$r/studio/blender_compact.py" -- $largeWorld "$out/tuned.blend" @large @opts
& $b @base "$out/tuned.blend" --python benchmarks/compact_validate.py
& $b @base --python benchmarks/compact_surface.py -- $previousLarge "$out/tuned.blend"
foreach ($i in 1..3) {
    ./benchmarks/viewport-windows.ps1 -Blender $b -Scene "$out/tuned.blend" -Report "$out/tuned$i.json" -Mode progressive -LimitMiB 11776
}
```

Pour les deux cadrages Workbench, ouvrir les deux fichiers 512² successivement avec `& $b @base $scene --python benchmarks/compact_frame.py -- $image`, puis ajouter `--canopy` en choisissant une nouvelle image. Pour le test par texture, remplacer le monde et le cadre par la petite copie et les coordonnées indiquées plus haut, sans premier plan. Ajouter respectivement zéro option, `--no-fusion-texture minecraft:block/stone` ou `--no-fusion` à `$opts`. Utiliser une nouvelle destination pour chaque essai.

---

**Série Navigation d’origine.** Les mesures qui suivent restent celles des installations antérieures.

## Navigation sur la carte entière · 20 décembre 2026

Le profil **Navigation 8 × 8** et l’ouverture progressive sont deux choix distincts. Le premier modifie le découpage à l’export. Le second active le fond du même fichier en plusieurs étapes, sans écrire dans le fichier. [Mode d’emploi](utilisation.md#export-071) et [relevés par passage](../benchmarks/qa-0.7.1/navigation/viewport.json).

### Effet du découpage et de l’ouverture

Windows 11 et Blender 5.3.1, même machine, mêmes copies Java 26.3, hauteurs, origines et cadrage que dans la première série ci-dessous. Vue 3D 1 048 × 683 en mode solide texturé, 30 intervalles de rotation après amorçage. Mesures de dessin, sans synchronisation explicite du GPU. Toutes les zones sont visibles **ensemble** pendant la rotation mesurée. La RAM et les mémoires GPU sont les maxima échantillonnés de la phase, en Gio. Les lignes de trois essais donnent la médiane de chaque colonne.

| Sélection et chargement | Essais | Images/s | p95 en ms | RAM | GPU dédié | GPU partagé |
|---|---:|---:|---:|---:|---:|---:|
| 1 024², première 0.7.1, secteurs 2 × 2, par étapes | 1 | 3,31 | 347,82 | 8,07 | 3,83 | 0,39 |
| 1 024², Navigation, tout d’un coup | 3 | 12,68 | 92,82 | 8,26 | 3,80 | 2,72 |
| 1 024², Navigation, par étapes avec mesures intermédiaires | 3 | 21,05 | 55,59 | 5,94 | 3,64 | 0,15 |
| 1 024², Navigation, ouverture progressive | 3 | **21,15** | **53,29** | **6,23** | **3,55** | **0,23** |
| 1 536 × 1 024, Navigation, ouverture progressive | 1 | **6,80** | 170,23 | 9,76 | 3,71 | 1,55 |

Le 1 024² passe de 1 024 à 64 secteurs. Les quatre secteurs centraux initiaux couvrent la même surface que les 64 du témoin. En revenant à ce premier plan après la vue entière, la RAM de fin de phase atteint 2,89 Gio contre 6,39 Gio. Le premier dessin complet arrive en 15,51 s en ouverture progressive (20,95, 21,47 et 21,15 images/s) et en 15,93 s en activant tout d’un coup sur le même fichier. Les trois tentatives en une seule fois sur l’ancien découpage se sont arrêtées à la garde mémoire du banc. Le résultat historique de 3,92 images/s concernait une activation par étapes.

Sur le 1 536 × 1 024, un premier essai par quatre zones a franchi 9 200 Mio. Deuxième essai avec des ajouts de deux zones après les quatre premières et un plafond de banc explicitement porté à 11 776 Mio. Le pic Windows atteint **9,86 Gio** et le premier dessin complet 24,33 s. La cadence et le plafond ont changé ensemble. Leur effet individuel reste à mesurer. Cette carte reste lente. Les gardes du banc ne protègent pas une ouverture ordinaire dans Blender. Aucun de ces résultats ne prédit le coût d’un rendu final.

### Géométrie et coût de l’export

| Sélection | Secteurs / zones de fond | Faces avant fusion | Quads évalués | Faces stockées | Points d’instance | Images | Octets | Durée |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 024² | 64 / 16 | 31 476 766 | 22 105 885 | 1 721 931 | 13 819 502 | 348 | 110 190 769 | 43,79 s |
| 1 536 × 1 024 | 96 / 24 | 47 439 741 | 33 523 145 | 2 446 374 | 20 999 864 | 474 | 160 790 066 | 60,78 s |

Chaque durée correspond à un export. Les charges de fond ont varié entre séries. Le découpage réduit le nombre de maillages actifs et autorise davantage de fusions sans franchir une frontière de secteur. En partage dense sur huit chunks de côté, Rust regroupe aussi deux à six faces unitaires restantes d’un bloc quand leur combinaison revient au moins 128 fois dans un lot. Le moteur accepte au plus 384 prototypes composites sous le plafond de 2 048. Les motifs rares suivent la voie ordinaire. Les grands rectangles conservent leurs UV répétées. Geometry Nodes réalise encore les instances de chaque lot visible.

À grille 8 × 8 constante sur 1 024² sans premier plan, le nombre de points passe de 15 050 246 à 13 819 502, le fichier de 131 232 842 à 110 191 777 octets et la cadence de 12,36 à 13,73 images/s sur un passage. La majorité du gain par rapport au 2 × 2 vient du découpage et de la mise en visibilité. Sur 512², l’ancien réglage avancé 8 × 8 atteint déjà 46,23 images/s et 2,19 Gio pour 25 860 954 octets. Le nouveau profil atteint 49,83 images/s et 2,34 Gio pour 33 127 290 octets. Il coûte donc davantage sur ce cas. Sans instances on atteint 55,09 images/s pour 196 566 274 octets. Les références antérieures 0.7.0 et MiEx du même 512² mesuraient 14,18 et 10,04 images/s. Leurs échecs au passage à la vue entière ou à l’import USD du 1 024² sont détaillés plus bas. Aucune équivalence visuelle avec MiEx n’est supposée.

Les [contrôles](../benchmarks/qa-0.7.1/navigation/tests.txt) comparent 8 138 893 surfaces avec leurs doublons, coins ordonnés, matériaux et UV sur 512². Zéro groupe différent, écart maximal de position de 0,000003815 bloc en changeant de grille. Sur les deux grandes scènes, la [réouverture](../benchmarks/qa-0.7.1/navigation/reopen.json) vérifie les maillages évalués par lots et le banc vérifie aussi le total à l’écran. La comparaison face par face demeure limitée à 512². Les [exports](../benchmarks/qa-0.7.1/navigation/exports.json) signalent 159 faces de substitution du pot décoré sur la carte étendue. Aucun LOD, retrait de grottes, réduction de texture ou de hauteur dans ces mesures.

### Estimation et limites du profil

La durée affichée pour le profil dense 8 × 8 prend 6 s de base et 11 s par tranche de 1 024 chunks, avec une fourchette de ±50 %. Sur 1 024² la prévision est de 25 à 75 s contre 43,79 s observées. Sur les six régions elle est de 36 à 108 s contre 60,78 s. Les coefficients RAM sont encore communs au partage dense. Sur ces deux sélections, l’estimation de la vue entière est de 9,83 et 14,27 Gio contre 6,23 et 9,76 Gio échantillonnés en ouverture progressive. Ne pas réduire automatiquement la marge sur la base de cette seule machine. Le coût affiché pour le premier plan ne suffit pas à décider de charger toute la carte.

### Reproduire et vérifier la reprise

Utiliser des destinations neuves, les variables du banc historique et PowerShell 7. Le fichier `zones8.blend` garde son premier plan sur disque. Le banc `progressive` démarre le même opérateur que le lanceur. Comparer à `all-tiles` et `full-steps` avec des noms de rapports distincts.

```powershell
$r = 'releases/0.7.1-navigation'
$base = @('-b','--factory-startup','--disable-autoexec','--offline-mode','--python-exit-code','1')
$opts = @('--geonexis',"$r/bin/geonexis-studio.exe",'--assets',$jar,'--side',8,'--scene-preset','raw','--y-range=-64,319','--dense')
$wide = @(128,-64,191,-1,'--origin',2559,185,-512,'--focus')
foreach ($x in 3..4) { foreach ($z in 3..4) { $wide += @('--foreground',$x,$z) } }
& $b @base --python "$r/studio/blender_compact.py" -- $world "$out/zones8.blend" @wide @opts
& $b @base "$out/zones8.blend" --python benchmarks/compact_validate.py
./benchmarks/viewport-windows.ps1 -Blender $b -Scene "$out/zones8.blend" -Report "$out/view.json" -Mode progressive
& $b @base --python benchmarks/compact_surface.py -- --group-8 "$out/expanded.blend" "$out/bundle.blend"
```

Pour la dernière commande, produire au préalable les deux fichiers 512² du tableau historique avec respectivement le maillage développé et le profil Navigation sans premier plan. Pour les six régions, prendre X 128…223, Z −64…−1, origine 2815, 185, −512 et premier plan X 5…6, Z 3…4. Vérifier la marge mémoire avant toute hausse du plafond du banc.

Pour la reprise, utiliser X 128…143, Z −48…−33, origine 2303, 185, −512, secteurs de quatre chunks en partage dense et `--work` vers un dossier local neuf. Une annulation après 5 secteurs sur 16 n’a publié aucune scène. Changer l’origine a réutilisé zéro secteur. Revenir aux réglages initiaux en a repris cinq. Le dossier est vide après réussite et les 2 388 857 surfaces correspondent au témoin neuf. Le calcul des masques est réutilisé, les maillages et matériaux sont reconstruits. Cette vérification ne simule pas une coupure de courant.

---

**Première série 0.7.1 conservée pour comparaison.** Les commandes et mesures ci-dessous concernent la distribution précédente et sa grille de deux chunks sauf indication contraire.

## Géométrie

Sur la sélection 512² de la 0.7.0, le premier essai fusionne 2 661 995 faces contre 1 317 799. La comparaison dans Blender 5.3.1 avec le maillage développé retrouve 8 138 893 faces unitaires dans les 256 secteurs sans différence. Le premier fichier atteint 53 636 671 octets. Il justifie le second essai de partage des rectangles courts.

Le moteur regroupe les faces par matériau résolu, direction, coins ordonnés et UV exacts, y compris entre états équivalents. Les feuilles statiques à alpha binaire acceptent la répétition de la tuile complète. Les trous ne deviennent jamais occultants. Les textures recadrées, manquantes, forcées translucides ou à alpha intermédiaire sont exclues de ce nouveau cas. Les objets séparés gardent leurs pivots. Le test des faces internes ne saute le cœur d’une section que si toute sa palette est opaque, fermée et sans objet séparé.

Les prototypes de rectangles de deux à quatre cellules exigent au moins 32 occurrences dans un lot. Leurs UV sont étendues en Rust avant instanciation. Les seuils de 8 modèles et 16 faces unitaires restent inchangés. Le graphe conserve la réalisation par secteur et supprime l’indice gx_model après le choix du modèle, avant sa propagation aux sommets. L’indice original reste éditable dans le maillage de points.

## Banc du 20 décembre 2026

Windows 11, Ryzen 5 7535HS, 31,32 Gio, RTX 2050 et Radeon intégrée, Blender 5.3.1. Copie fermée de l’Overworld Java 26.3, client correspondant, Y −64…319, secteurs de deux chunks de côté, préréglage brut. Aucune exclusion, suppression de grottes, réduction de résolution ou de niveau de détail. Pas d’entités ni d’animations dans le banc. Les versions antérieures et les témoins restent séparés de la distribution. Les noms ci-dessous désignent des fichiers locaux.

| Scène | X, Z en chunks inclusifs | Origine XYZ | Ouverture |
|---|---|---|---|
| `final.blend`, `finalModels.blend`, `finalDirect.blend` et `ref.blend` (0.7.0) | 128…159, −48…−17 | 2303, 185, −512 | 256 secteurs sur 256 |
| `finalWide.blend` et `Geonexis-Java-1024-Zones.blend` (0.7.0) | 128…191, −64…−1 | 2559, 185, −512 | X et Z 12…19, 64 secteurs sur 1 024 |
| `finalLarge.blend`, autre copie 26.3 étendue à six régions | 128…223, −64…−1 | 2815, 185, −512 | X 20…27, Z 12…19, 64 secteurs sur 1 536 |

### Intégrité et aspect

Après réouverture, les trois modes du 512² retrouvent les **8 138 893 surfaces unitaires** du témoin Animatic Studio développé, sans secteur différent. Le contrôle découpe les rectangles, trie par matériau et conserve les doublons, les coins ordonnés, les UV à 10⁻⁴ près, les textures et les teintes. Même résultat pour les 74 313 surfaces du pack GXOverride sur les herbes (X 135…136, Z −33…−32, origine 2160, 0, −528, isométrique) et les 114 343 du cas avec six objets séparés (X 145…147, Z −42…−40, origine 2344, 64, −648).

Un premier rendu de canopée présentait des taches noires malgré cette concordance. Les normales lissées entre faces voisines sont désormais remplacées explicitement par un ombrage plat. Le contrôle Workbench compare à la 0.7.0 mise à plat en mémoire, à cadrage égal (960 × 640, 8 échantillons). L’écart absolu moyen RVB atteint 0,442 sur 255 et 1,106 % des pixels diffèrent de plus de 10 sur au moins un canal. Les images ne sont donc pas identiques. Ce contrôle ne qualifie ni Cycles ni tous les packs.

Sur les grandes scènes, la [réouverture par lots](../benchmarks/qa-0.7.1/reopen.json) vérifie compteurs, maillages évalués, UV, images intégrées, zones, normales et attributs. La comparaison exhaustive contre le témoin développé s’arrête à 512².

### Grandes sélections denses

| Cas | Octets du fichier | Quads évalués | Faces stockées | Positions | Images | Export |
|---|---:|---:|---:|---:|---:|---:|
| 1 024² en 0.7.0 | 151 445 767 | 26 863 119 | 3 151 196 | 14 010 272 | 348 | 67,97 s |
| 1 024² en 0.7.1 | 111 675 758 | 22 196 896 | 1 945 620 | 15 024 820 | 348 | 69,74 s |
| 1 536 × 1 024 en 0.7.1 | 162 237 387 | 33 657 261 | 2 731 710 | 22 989 248 | 474 | 89,34 s |

La 0.7.1 économise 26,3 % sur disque et 38,3 % de faces stockées sur 1 024². Elle utilise davantage de positions. Les durées sont des passages uniques, le premier historique, les autres sous charge variable, dont un import MiEx en parallèle du 1 024². Elles ne démontrent aucun gain de temps. Dans le [journal des exports](../benchmarks/qa-0.7.1/exports.json), `resident` et `engine` sont les pics résidents Windows observés pour Blender et le moteur enfant en octets. Ils ne s’additionnent pas. `read_ms` mesure la lecture de la grille, `stream_ms` inclut l’attente de Blender sur le flux.

Le plus grand essai atteint **6 144 chunks**, 24 zones, 2 005 prototypes et 47 439 741 faces avant fusion. En ouverture sur 64 secteurs, le premier dessin arrive en 11,80 s puis la vue tourne à 43,78 images/s. La vue simultanée des 1 536 secteurs n’est pas mesurée. Les 159 faces de substitution concernent `minecraft:decorated_pot`, également repéré en relisant les deux moitiés avec l’ancien diagnostic. Ce modèle reste à corriger. Aucune face de substitution sur le 512² et le 1 024² communs.

Le plafond compact passe de 4 096 à 6 144 chunks, celui des positions denses de 16 à 24 millions. Restent 4 millions en mode modèles, 48 millions de faces avant fusion, 10 millions stockées, 2 048 prototypes, 8 192 objets séparés, 262 144 sections et 384 Mio de grille. Un monde plus dense peut atteindre un plafond plus tôt. Le coût affiché ne modifie aucun réglage.

## Navigation mesurée dans Blender

Les [relevés détaillés](../benchmarks/qa-0.7.1/viewport.json) conservent les temps par image. Fenêtre 1 280 × 800, zone 3D 1 048 × 683 en Solide / Texture, rotation identique, 35 dessins distincts, 30 intervalles après amorçage. Le p95 est le 29ᵉ intervalle du plus court au plus long. Le premier dessin inclut le démarrage du processus. Pour le 512² et le 1 024² en ouverture normale, Animatic Studio donne la médiane de trois processus successifs par mode, ordre alterné et cache système non purgé. Les parcours par zones et MiEx sont des passages uniques. La charge de Windows reste variable.

RAM et GPU indiquent le maximum échantillonné en Gio, sur le processus pour une ouverture normale et sur la seule phase pour un parcours par zones. Windows fournit aussi un pic résident global (`peak`). Relevé RAM toutes les 100 ms environ et compteurs GPU dédiés du processus via CIM toutes les 500 ms environ, cumulés sur les adaptateurs, sans attribution à une carte précise. La mémoire partagée est séparée dans le JSON. Ces relevés peuvent manquer les pointes brèves. Les compteurs ne mesurent ni un rendu EEVEE ou Cycles, ni les appels de dessin du pilote.

### 512 × 512 en vue entière

| Version et mode | Octets du fichier | Premier dessin | Images/s | Médiane / p95 en ms | RAM / GPU en Gio |
|---|---:|---:|---:|---:|---:|
| 0.7.0 dense | 41 301 898 | 10,54 s | 14,18 | 69,12 / 79,54 | 3,58 / 2,30 |
| 0.7.1 dense | 33 992 535 | 9,87 s | 14,03 | 69,64 / 84,75 | 2,90 / 2,05 |
| 0.7.1 modèles seuls | 130 432 838 | 10,57 s | 16,57 | 58,46 / 72,18 | 2,66 / 1,80 |
| 0.7.1 fusion seule | 177 196 911 | 10,96 s | 20,57 | 47,62 / 57,27 | 2,66 / 1,80 |
| MiEx render recompressé | 165 788 773 | 20,01 s | 10,04 | 98,60 / 109,61 | 5,49 / 2,32 |

Le partage dense passe de 6 821 094 à **5 476 898 quads évalués** (−19,7 %), de 885 831 à 654 280 faces stockées, de 889 à 1 017 prototypes et de 3 463 430 à 3 665 728 positions. Les 228 images restent intégrées. Le fichier diminue de 17,7 %, le pic RAM échantillonné de 19 % et le GPU dédié d’environ 11 %. La cadence ne progresse pas et le p95 se dégrade. Avec seulement les modèles répétés, 536 608 positions et 3 782 739 faces sont stockées. Avec la fusion seule, toutes les faces évaluées sont stockées et les 10 millions autorisées ne suffisent plus pour le 1 024². Garder les deux cases actives pour les grandes cartes. Sur une carte de cette taille, décocher **Instancier les modèles répétés** privilégie la navigation et l’édition directe.

Sur un export dense par version, enchaînés sans autre banc Blender, la 0.7.0 prend 18,41 s et la 0.7.1 17,64 s. Le pic résident Blender passe de 1,71 à 1,56 Gio, le moteur enfant de 58,0 à 57,3 Mio. La 0.7.1 consacre 3,63 s à la préparation de la palette (dont 0,747 s de lecture de grille), 8,19 s à la construction et 1,32 s à la sauvegarde. Les 8,15 s de flux Rust chevauchent la construction. Les lignes `export-compareOld` et `export-compareNew` portent sur des fichiers recréés séparément de ceux des essais de navigation. Un passage ne suffit pas pour établir une accélération.

### 1 024 × 1 024 par zones

En ouverture normale avec 64 secteurs visibles sur 1 024, la médiane des trois passages passe de 10,82 à 10,05 s au premier dessin et de 2,51 à 2,23 Gio de RAM. Le GPU reste à 0,80 Gio. La cadence passe de 50,64 à 49,24 images/s et le p95 de 22,46 à 26,84 ms. La baisse de mémoire ne garantit pas une vue plus fluide.

Les essais `steps` recentrent la vue sur la carte entière et activent les mêmes zones dans l’ordre des noms. La dernière ligne remasque le fond, avec le même cadre. Les 64 secteurs du premier plan restent toujours actifs. Les temps d’activation sont mesurés jusqu’au premier dessin après le changement.

| Secteurs affichés | RAM 0.7.0 → 0.7.1 | GPU dédié 0.7.0 → 0.7.1 | Images/s 0.7.0 → 0.7.1 | p95 en ms 0.7.0 → 0.7.1 |
|---|---:|---:|---:|---:|
| 64 | 2,04 → 1,83 | 0,80 → 0,80 | 49,64 → 50,47 | 22,28 → 21,44 |
| 128 | 2,64 → 2,19 | 1,05 → 0,80 | 26,58 → 27,41 | 43,37 → 41,40 |
| 320 | 4,27 → 3,37 | 2,05 → 1,55 | 11,69 → 11,95 | 115,32 → 92,51 |
| 544 | 6,14 → 4,68 | 3,05 → 2,55 | 7,06 → 7,22 | 153,38 → 158,52 |
| Retour à 64 | 6,14 → 4,60 | 2,55 → 1,05 | 47,96 → 48,56 | 24,65 → 22,95 |

À 544 secteurs, l’activation prend 2,24 s contre 2,73 s. Après retour à 64, la dernière mesure de RAM est de 4,42 Gio contre 5,28 Gio. Le processus garde une partie de sa mémoire. Pour retrouver un faible coût après une exploration lourde, rouvrir le fichier dans un processus neuf avec le premier plan sélectionné.

Le passage `full-steps` de la 0.7.1 atteint 768 secteurs à 5,23 images/s puis les **1 024 secteurs simultanés** à 3,92 images/s, p95 286,99 ms. L’affichage des dernières zones prend 3,97 s. Les maxima échantillonnés de la phase entière atteignent 8,09 Gio de RAM, 3,82 Gio de mémoire GPU dédiée et 0,39 Gio partagée. Après masquage, retour à 48,49 images/s, avec encore 6,38 Gio résidents en fin de parcours. Le fond reste activé pour le rendu. Le test ne lance aucun rendu final de cette taille.

Sur le même parcours `full-steps`, la 0.7.0 termine le palier de 768 secteurs à 5,20 images/s avec 8,35 Gio de RAM et 3,75 Gio dédiés, contre 6,45 et 3,18 Gio en 0.7.1. Pendant le passage à 1 024 secteurs, la 0.7.0 dépasse le seuil de 9 200 Mio du banc avec 9 708 249 088 octets observés. Le banc arrête ce processus. Sa cadence sur la carte entière reste inconnue. Le pic résident Windows du processus complet 0.7.1 est de 8 695 021 568 octets.

### Référence MiEx

Le [code de référence](parite-miex.md) est le commit `631e9fc2fde8c749bf59d4c3495492e62a83ef6c`. L’étude de `FaceOptimiser` a guidé le contrôle des matériaux et de la répétition des textures. La fusion et les prototypes Animatic Studio sont calculés dans le moteur Rust. Le banc MiEx reprend les packs `BlenderEEVEE` et `base_resource_pack`, la géométrie render via USD et l’extension Blender, sans LOD, suppression de grottes, animations ou entités. Utiliser uniquement une copie jetable du monde pour MiEx.

- **512²**. Réouverture cette session du témoin MiEx compressé du [banc 0.6.9](export-069.md), 5 122 735 faces stockées et 241 images. Les 169,06 s d’export USD et 79,55 s de conversion hors recompression sont les chronométrages historiques. Les chiffres de navigation du tableau sont ceux du nouveau passage.
- **1 024²**. [Commande adaptée](../benchmarks/qa-0.7.1/miex-1024.json) aux mêmes blocs et à la même plage Y. Reprendre les [commandes Java et Blender](export-069.md) avec Java 25.0.3, `-Xmx6g` et `-XX:ActiveProcessorCount=6`. Le centre recalculé par MiEx est (2559, 261, −512). L’export USD aboutit en 591,48 s sous charge concurrente. Le lanceur ne donne pas un pic fiable de la JVM. L’import `benchmarks/import_miex.py` a franchi le seuil de 9 200 Mio après 150,76 s, à 9 716 629 504 octets résidents observés. Le banc a interrompu le processus. Aucun temps final d’import, fichier achevé, pic final ou débit d’affichage MiEx ne peut être déduit sur cette taille.

Les deux logiciels diffèrent en occlusion, teintes, fluides, modèles et matériaux. Animatic Studio conserve notamment ses limites sur l’eau en pente, les blocs immergés et les textures animées. Une sélection commune permet de comparer ces parcours, sans conclure à une équivalence visuelle entre moteurs.

## Coût affiché dans la fenêtre

Le [calcul Rust](../native/src/estimate.rs) prend le nombre de chunks du cadre et celui du premier plan, en tronquant les secteurs de bord. Aucun accès disque ni appel à Blender. Les coefficients de référence sont empiriques sur ce terrain. Le coût de stockage en RAM dépend du cadre entier et celui des maillages évalués dépend de la partie visible. La VRAM estimée correspond aux allocations dédiées du processus. Les avertissements de risque ne garantissent pas qu’un export passe. La marge de ±50 % peut elle-même être dépassée.

| Dense | Prévision fichier et durée | Mesure | Prévision RAM initiale / GPU dédié | Observation |
|---|---|---|---|---|
| 512² | 15,5…46,5 Mio, 9,5…28,5 s | 32,4 Mio, 17,64 s | 3,17 / 2,05 Gio | 2,90 / 2,05 Gio |
| 1 024², 64 secteurs | 60,5…181,5 Mio, 30,5…91,5 s | 106,5 Mio, 69,74 s | 2,14 / 0,70 Gio | 2,23 / 0,80 Gio |
| 1 536 × 1 024, 64 secteurs | 90,5…271,5 Mio, 44,5…133,5 s | 154,7 Mio, 89,34 s | 2,48 / 0,70 Gio | 2,63 / 0,80 Gio |

À 1 024² entièrement visible, le calcul annonce 9,83 Gio de RAM contre 8,09 Gio échantillonnés en montée progressive. Le masquage après chargement n’est pas modélisé. La densité locale, les filtres, les packs, les coupes, les trous du monde et le matériel restent des sources d’erreur. Le coût du rendu final n’est pas évalué.

## Protocole reproductible

Dans PowerShell 7 à la racine, définir `$b` (exécutable Blender 5.3.1), `$world` (copie Java fermée), `$jar` (client 26.3) et `$out` (dossier local neuf). Utiliser un nom neuf à chaque mesure. La durée d’export inclut tout le processus Blender, démarrage et fermeture compris. Pour changer de version, utiliser ensemble le pont et l’exécutable de la même distribution.

```powershell
$base = @('-b','--factory-startup','--disable-autoexec','--offline-mode','--python-exit-code','1')
$r = 'releases/0.7.1'
$opts = @('--geonexis',"$r/bin/geonexis-studio.exe",'--assets',$jar,'--side',2,'--scene-preset','raw','--y-range=-64,319')
$small = @(128,-48,159,-17,'--origin',2303,185,-512)
& $b @base --python "$r/studio/blender_compact.py" -- $world "$out/final.blend" @small @opts --dense
$wide = @(128,-64,191,-1,'--origin',2559,185,-512,'--focus')
foreach ($x in 12..19) { foreach ($z in 12..19) { $wide += @('--foreground',$x,$z) } }
& $b @base --python "$r/studio/blender_compact.py" -- $world "$out/finalWide.blend" @wide @opts --dense
& $b @base "$out/finalWide.blend" --python benchmarks/compact_validate.py
& $b @base --python benchmarks/compact_surface.py -- "$out/expanded.blend" "$out/final.blend" "$out/finalModels.blend" "$out/finalDirect.blend"
& $b @base "$out/final.blend" --python benchmarks/compact_frame.py -- "$out/canopy.png" --canopy
./benchmarks/viewport-windows.ps1 -Blender $b -Scene "$out/final.blend" -Report "$out/view.json"
./benchmarks/viewport-windows.ps1 -Blender $b -Scene "$out/finalWide.blend" -Report "$out/zones.json" -Mode full-steps
```

Pour la comparaison de surfaces, préparer d’abord les autres fichiers avec la commande 512². Remplacer `--dense` par `--expanded` pour le témoin développé, l’omettre pour les seuls modèles, employer `--no-instances` pour la fusion seule. Le témoin développé utilisé ici est celui du banc 0.6.9. Pour l’ancienne canopée ajouter `--flat-reference` au cadrage. Pour le grand essai reprendre la commande du 1 024² avec la copie étendue, les bornes, l’origine et les indices du tableau. Pour le pack ajouter `--pack` puis le chemin de GXOverride et remplacer `raw` par `isometric`.

Les [contrôles locaux](../benchmarks/qa-0.7.1/tests.txt) reprennent les [commandes Rust et Python](export-070.md) sur les deux manifestes. Le scénario externe `cargo test --locked --release --manifest-path native/Cargo.toml real_compact -- --ignored` utilise les variables décrites dans [compact.rs](../native/src/compact.rs). Quatre autres parcours externes restent ignorés, ainsi qu’un test Python de lien symbolique indisponible sur ce poste. Les suites Python ont précédé le dernier ajustement d’ombrage. Les essais Blender sur les fichiers finaux et le [dessin de la fenêtre Rust](../benchmarks/qa-0.7.1/window.json) complètent ces contrôles.
