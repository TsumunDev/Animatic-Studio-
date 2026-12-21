# Animatic Studio : du chunk au plan Blender

## Décision de découpage

Un workspace, un package, une bibliothèque et un binaire. Les trois modules ont déjà un consommateur et une preuve : le lecteur décode une sauvegarde, le mesher transforme un voisinage en quads, l’exporteur produit un OBJ. Les séparer en neuf crates aujourd’hui ajouterait des versions, des APIs et des builds sans produire une face de plus. Extraire une crate quand arrive un **deuxième consommateur indépendant** (importeur Blender, serveur MCP, export GLB), et non par anticipation.

| Frontière | Entrée | Sortie / responsabilité |
|---|---|---|
| `src/world.rs` | Répertoire de monde ou de régions, X/Z en chunks | `Option<Chunk>` : absence de slot distincte d’une erreur de lecture. Palettes locales ; pas de tableau de la carte entière. |
| `src/main.rs` | Emprise inclusive, mode, budget | Parcourt Z puis X ; conserve la croix d’un chunk et de ses quatre voisins ; prépare une section avec halo. |
| `src/mesh.rs` | Accès local aux voxels opaques, transparents et air, mode | Émet des quads vers un callback, sans collection de toutes les faces du monde. |
| `src/export.rs` | Quad, origine de section et flux Rust `Write` | Écrit sommets/faces OBJ. Cache de sommets par section, indices OBJ globaux. |
| Binaire `geonexis` | Chemins d’OS, pas de shell embarqué | Vérifie les bornes, publie la sortie, affiche les compteurs JSON sur stdout. Diagnostic sur stderr, code non nul à l’échec. |

## Qu’est-ce qui tient en mémoire ?

- Maximum cinq chunks décodés dans la fenêtre ; les absences sont mémorisées. Au changement de centre, les entrées hors croix sont libérées avant le prochain chargement. Le décodeur ne maintient pas la région en RAM. Ce choix accepte des relectures de chunks d’une ligne à l’autre pour ne pas dépendre de la largeur de la sélection.
- Une section de travail dense de 18 × 18 × 18 inclut le halo. Le mesher ne demande que les faces de ce halo ; l’intérieur reste de 16³. Les buffers sont bornés par section, et la sortie est écrite progressivement.
- Le seuil `--memory-mib=N` (128 Mio par défaut) porte sur **l’estimation des chunks décodés conservés**, vérifiée après chaque décodage. Il ne garantit pas que le processus restera sous N Mio : au moment du décodage s’ajoutent le NBT décompressé, les buffers du codec, les masques de meshing, la table de matériaux et les allocations de l’OS. Le lecteur impose par ailleurs ses propres plafonds. Le RSS réel se mesure séparément dans les benchmarks.
- Noms de matériaux : 32 768 identifiants maximum et 4 Mio de texte distinct maximum (deux représentations stockées, plus les conteneurs). Même identifiant de bloc = même étiquette numérique entre deux sélections ; une collision entre noms du jeu de données arrête l’export. Le tri d’écriture n’est pas celui d’une table de hachage.
- Un seul écrivain, un seul fichier temporaire au voisinage de la destination. Après flush et synchronisation, un lien physique publie le résultat **sans remplacer** un fichier concurrent. Un volume sans support des liens physiques fait échouer la publication ; utiliser par exemple un volume NTFS ou ext4. Une interruption brutale du processus ou de la machine peut laisser un fichier caché `.part` non publié.

## Coordonnées et surfaces

Les quatre bornes CLI désignent les **indices de chunks**, pas des blocs. Aux coordonnées négatives, le lecteur sépare le numéro de région et le slot par division euclidienne. Le maillage reçoit la vraie hauteur, y compris les sections négatives. Par défaut, l’OBJ utilise les positions entières du monde, Y vers le haut, à raison d’une unité par bloc. Pour un plan très éloigné ou pour déplacer les prises autour de l’origine Blender, `--local-origin` soustrait `(16 × min_cx, 0, 16 × min_cz)` et conserve cette valeur dans le commentaire `# geonexis:world-origin`. Deux prises ainsi exportées doivent retrouver leur translation respective avant raccord.

Le bord de la **sélection** est exposé à l’air : une découpe est fermée, même si le monde continue dehors. Dans la sélection, deux chunks adjacents se consultent ; en Y, la section du dessus/dessous se consulte dans le même chunk. Un chunk absent est vide ; un chunk illisible n’est jamais traité comme du vide. Un monde actif peut changer pendant la lecture : travailler sur une copie cohérente hors ligne pour les prises et mesures répétables.

Le prototype préserve les frontières entre identifiants par les commentaires de matériau, pas par des textures MTL. L’opacité de quelques familles est connue ; les noms hors namespace Minecraft sont traités comme des proxies non occultants. Air, eau, feuilles, escaliers, verre et blocs moddés ne peuvent pas tous être dessinés fidèlement avec le même cube : ce modèle est un outil de géométrie, pas un rendu Minecraft. Le mode cull est l’oracle du greedy *à hypothèses de voxels identiques*. Cela ne démontre ni l’équivalence d’un rendu Blender/MiEx ni la visibilité depuis une caméra.

## Dépendances et axes d’extension

Seule dépendance directe du chemin normal : **flate2** pour gzip/zlib. Les autres entrées de Cargo.lock sont transitives. L’application interdit `unsafe` dans son propre code ; cela ne constitue pas un audit de toutes ses dépendances. Les mesures de ce socle sont séquentielles.

- [Rayon](https://docs.rs/rayon/latest/rayon/) offre des pools configurables. Premier essai : décoder ou mailler quelques sections en parallèle avec des numéros de séquence, une file bornée et un seul écrivain. Mesurer RSS/temps/octets et accepter uniquement un ordre d’OBJ stable. Pas de `par_iter` non borné sur le monde.
- [wgpu](https://wgpu.rs/) propose des kernels de calcul GPU portables. Ne le retenir que si un profil CPU isole un coût assez grand pour amortir transferts et synchronisation, avec témoin CPU correct sur les coutures. Aucune accélération GPU revendiquée.
- [egui](https://github.com/emilk/egui) peut porter un sélecteur natif immédiat ; [Tauri](https://v2.tauri.app/concept/architecture/) peut héberger un frontend web distinct. Ni l’un ni l’autre n’est requis pour un export batch Blender. Choisir d’après la future vue de cadrage, pas avant.
- Un futur cache incrémental doit inclure source, contenu des voisins, profil de matériaux, versions algorithmiques et paramètres de la découpe : une modification en bord de chunk invalide aussi ses voisins. Aucune mise en cache persistante aujourd’hui.
- LOD, suppression des grottes et élagage caméra seront des **profils avec perte**, désactivés dans les exports de référence. Les modèles JSON, propriétés de blockstates, atlas/UV et la transparence réelle sont prioritaires avant toute comparaison de qualité avec MiEx.
