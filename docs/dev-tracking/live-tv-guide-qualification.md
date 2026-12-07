# Programme TV — Qualification des fournisseurs et primitives (lot 2)

Ce rapport décrit la qualification préalable au lot 3. Les extensions génériques identifiées sont désormais livrées : nullabilité des entrées, action `get_date` avec fuseau facultatif, sous-queries facultatives et validation du résultat enrichi. La fenêtre implicite utilise la journée UTC commune confirmée par l’utilisateur. Les limites d’accès fournisseurs ci-dessous restent valables.

Date : 7 décembre 2026. Statut : lot 2 terminé comme qualification technique ; aucun guide ni changement d'exécution n'est livré. Les refus d'accès et les couvertures partielles ci-dessous sont des résultats de qualification, pas des succès de lecture.

Le [contrat figé](../specifications/arachnea-stream-fr.md#510-directs--list_lives-et-get_live), l'[inventaire du lot 1](live-tv-guide-inventory.md) et le [plan validé](live-tv-guide-analysis.md#8-plan-dimplémentation) restent les références. Le lot 3 implémentera les primitives retenues ; le lot 4 migrera les sources et fixtures.

## Méthode et preuves

Lectures HTTP publiques avec Python `urllib`, GET, User-Agent navigateur, délai de 20 secondes, concurrence maximale de cinq pour cette investigation. Les pages, réponses JSON et bundles ont été conservés temporairement sous `/tmp/arachnea-live-lot2/`, hors dépôt. Les bundles sont lus comme texte, sans exécution ; les affectations JSON sont décodées par le parseur JSON, pas par `eval`. Aucun compte, jeton privé, licence DRM ou manifeste vidéo n'a été utilisé. L'accès web a également été essayé ; seul M6 était lisible par cet outil. Les résultats détaillés ci-dessous proviennent des GET directs, après levée de la restriction réseau du bac à sable.

Les réponses sont des observations ponctuelles. Une page 200, une offre « Available » ou un descripteur vidéo ne prouve pas une lecture autorisée depuis tous les pays. Aucun test applicatif Rust/Vue ni scénario de source n'est modifié ou exécuté par ce lot.

| Fournisseur | Résultat vérifié | Choix pour le lot 4 et repli explicite |
|---|---|---|
| mewatch | Découverte du guide, 117 chaînes sur cinq pages, grille JSON groupée et paramètres UTC ; résolution vidéo 403 | Extraction de catalogue/grille qualifiée, intégration de lecture non validée. Ne pas annoncer de nouvelles chaînes jouables avant validation du résolveur existant dans un contexte autorisé ; conserver l'absence actuelle de capacité live si ce verrou persiste. |
| France TV | Page de grille et liste mobile 200, rapprochement par slug ; dates et durées sémantiques dans le HTML | Enrichissement de la liste mobile depuis le HTML vérifié, uniquement pour les créneaux présents et rattachables. Sélection distante d'une autre date non qualifiée : `programs: []` lorsque la fenêtre n'est pas couverte. |
| M6+ | Grilles M6/W9/6ter/Gulli 200 ; API `guidetv` multi-chaînes 200 avec dates explicites | Préférer l'API JSON qualifiée, conserver la liste et les codes de lecture existants. Chaînes FAST sans grille vérifiée : `programs: []`. |
| TF1+ | API Android FR/BE 200 avec émission actuelle ; pages FR/BE 200 avec `now`/`next` | Préférer l'émission actuelle de l'API existante, dans son contexte géographique effectif. Pas de journée complète qualifiée ; dates non couvertes : `[]`. Le suivant HTML reste une possibilité différée, sans nouveau décodeur RSC requis pour cette première couverture. |
| RTLplay | Page 403, storefront 403 y compris avec les en-têtes YAML | Pas de nouvelle grille vérifiée. Migrer les métadonnées actuelles seulement si une réponse exploitable est disponible ; sinon guide vide. Conserver les six chaînes statiques selon les garanties précisées plus bas. |

Les neuf autres sources existantes de l'inventaire ne font pas l'objet d'une nouvelle recherche de guide dans ce lot. Elles conservent leurs chaînes et reçoivent `programs: []` sauf lorsqu'un programme actuel avec début fiable est effectivement extrait lors de leur migration. Ne pas fabriquer des horaires pour sauver des métadonnées anciennes.

## mewatch : découverte, pagination, heures et lecture

Sources vérifiées : [page du guide](https://www.mewatch.sg/channel-guide), [première page API](https://cdn.mewatch.sg/api/lists/239614?page=1&page_size=24&sub=Anonymous&segments=all&lang=en), [grille du 7 décembre](https://cdn.mewatch.sg/api/schedules?channels=97098&date=2026-12-07&hour=0&duration=24&sub=Anonymous&segments=all&lang=en). Bundle public inspecté : `https://static.mewatch.sg/axis.2c869b6.c.js`, découvert dans cette page.

- Décoder l'affectation JSON `window.__data`, puis `cache.page["/channel-guide"].entries[]`. L'entrée `template: EPG2` porte une liste d'items de type `channel`, son `list.id`, sa taille et son objet `paging`. L'identifiant `239614` est observé, pas une constante à figer dans le YAML.
- Les cinq GET `/api/lists/{id}?page=N&page_size=24&sub=Anonymous&segments=all&lang=en` répondent 200. Cardinalités : 24, 24, 24, 24, 21 ; 117 identifiants distincts. `paging.total` vaut **cinq pages**, `size` à la racine vaut **117 éléments**. La dernière page n'a pas de `next`. Ne pas confondre ces deux totaux.
- Exemple de correspondance : item `id: 97098`, `title: Channel 5`, `type: channel`, `path: /channels/Channel-5-97098`. `images.logo` est propre à la chaîne. Le futur `link` doit rester compatible avec le parseur d'URL mewatch existant ; conserver le chemin public de chaîne, puis dériver l'id pour `/items/{id}/videos`. `schedule.channelId` est la clé de rattachement, `schedule.id` la clé d'émission.
- `/schedules` retourne un tableau de groupes contenant `schedules[]`. `channels=97098,97072` est accepté : 50 et 22 créneaux observés. Les champs sont `id`, `channelId`, `startDate`, `endDate`, `isGap`, `item.title`, `item.episodeTitle`, `item.description` et `item.images`. Garder les restrictions `blackout`/offres selon leur sens ; un texte `blackoutMessage` seul n'indique pas un blackout actif.
- `date=2026-12-07&hour=0&duration=1` donne des débuts de `00:00Z` à `00:30Z` ; `hour=8&duration=1` donne `08:00Z`. **`date/hour` sont UTC dans les réponses vérifiées**, pas des heures de Singapour. `duration=24` couvre la journée UTC ; `duration=48` est refusé avec « Duration must be between -24 and 24 ». Retenir des segments de 24 heures maximum, sans exploiter les durées négatives non qualifiées.
- `intersect=true` ajoute aussi un créneau débutant exactement à la borne de fin : ce fournisseur n'applique donc pas directement notre fenêtre semi-ouverte. Pour la journée locale du 7 décembre à Singapour, `date=2026-12-06&hour=16&duration=24&intersect=true` retourne 52 créneaux, dont un commencé à `14:30Z` la veille et finissant à `16:20Z`, ainsi qu'un débutant à `16:00Z` le lendemain. Filtrer localement par `program.start < window.end && program.end > window.start` après conversion ; conserver celui qui traverse le début, retirer celui qui commence à la fin.
- Sans fenêtre, résoudre `Asia/Singapore`, convertir les bornes en UTC, puis fabriquer les paramètres UTC de l'API. Avec une fenêtre utilisateur non alignée sur l'heure, élargir aux heures UTC nécessaires, découper et filtrer/dédupliquer ensuite.

Bornes proposées pour l'intégration : taille de page 24 ; plafond explicite de dix pages/240 chaînes, avec diagnostic si la taille annoncée dépasse le budget ou si une page manque ; lots de 24 identifiants pour la grille, concurrence maximale de deux enrichissements et fenêtre bornée à sept jours. La requête groupée a été vérifiée sur deux chaînes, pas 24 : en cas de refus, réduire la taille de lot, sans prétendre avoir confirmé une limite fournisseur. Ne jamais présenter silencieusement les 24 premières chaînes comme une liste complète.

Le GET `/items/97098/videos` sans les paramètres de résolution retourne 400. La variante exacte du YAML (`delivery=stream&resolution=External&formats=hls,mpd,mpd:wv,mp4&sub=Anonymous&segments=all&lang=en`) retourne **403**. Le chemin de résolution existe dans `mewatch-sg.yaml`, mais aucune lecture réelle n'est validée ici. Pas de contournement ni de nouvelle capacité live annoncée sur cette seule preuve. La grille n'établit pas l'accès premium, géographique ou DRM ; la validation effective de lecture reste une condition d'intégration au lot 4.

## France TV : rattachement au catalogue mobile et couverture partielle

Sources : [grille HTML](https://www.france.tv/chaines/) et [directs mobiles](https://api-mobile.yatta.francetv.fr/generic/directs?platform=apps), toutes deux 200.

La réponse mobile donne les identifiants utilisés par `get_live`. Correspondances observées :

| Slug de chaîne | `si_id` de lecture observé |
|---|---|
| `france-2` | `006194ea-117d-4bcf-94a9-153d999c59ae` |
| `france-3` | `29bdf749-7082-4426-a4f3-595cc436aa0d` |
| `france-4` | `9a6a7670-dde9-4264-adbc-55b89558594b` |
| `france-5` | `45007886-f3ff-4b3e-9706-1ef1014c5a60` |
| `franceinfo` | `35be22fb-1569-43ff-857c-99bf81defa2e` |

Ces UUID sont des observations, à relire depuis la liste mobile ; le YAML ne doit pas les coder en dur. Les partenaires ARTE, LCP, Radio France, TV5MONDE, France 24, INA et Mieux possèdent également une cible mobile dans la réponse ; ne pas en déduire qu'ils ont tous une grille web.

Le HTML contient des cartes `li` avec lien `a[data-card-link]` vers un chemin de contenu, un `time[datetime]` RFC 3339 et un second `time[datetime]` de durée ISO. Exemple vérifié : début `2026-12-07T05:28:58.000Z`, durée `PT2H42M39S`, programme Télématin, lien sous `/france-2/`. Le titre secondaire de la carte mentionne une émission du 27 septembre alors que sa diffusion est le 7 décembre : utiliser l'instant de grille, jamais le titre ou une date de replay. La fin peut être calculée depuis cette durée explicite.

Attention au HTML streamé : les cartes figurent dans des blocs cachés `S:*`, hors du conteneur initial de chargement. Un sélecteur supposant que toutes les cartes sont descendants du premier logo de chaîne perdrait les données. Retenir la carte sémantique et son slug de lien, puis rapprocher ce slug d'une chaîne mobile existante ; si le rattachement est ambigu ou absent, ignorer le programme, sans inventer de chaîne. Les libellés de programme doivent provenir de la carte/attributs vérifiés, pas d'une classe CSS générée codée en dur.

Aucun endpoint JSON de journée ni paramètre de sélection de date n'est confirmé par cette investigation. Le HTML et ses données RSC confirment des créneaux, pas une API de navigation journalière. Choix : extraction HTML partielle pour les instants présents, filtre de fenêtre, `[]` sur les autres dates ou en cas d'échec. Ne pas interpréter `channel: francetv` dans une carte comme le slug de diffusion : ce champ générique ne distingue pas France 2 de France 3. Pas de décodeur RSC général ajouté pour cette source.

## M6+ : API JSON vérifiée, quatre chaînes et dates éditoriales

Sources : pages [M6](https://www.m6.fr/m6/programme-tv), [W9](https://www.m6.fr/w9/programme-tv), [6ter](https://www.m6.fr/6ter/programme-tv), [Gulli](https://www.m6.fr/gulli/programme-tv), toutes 200. Leurs états `root.__dehydratedState.__reduxState`, décodés deux fois comme JSON, contiennent respectivement 24, 20, 20 et 33 programmes pour le 7 décembre. La [page M6 du lendemain](https://www.m6.fr/m6/programme-tv/dans-1j) retourne bien la clé `2026-12-08`.

Le bundle `https://www.m6.fr/epg-7011f98c02f379ce.bundle.js` expose `fetchGuide`, route `{serviceCode}/guidetv`, paramètres `channel`, `from`, `to`, `limit`, `offset`, `with`. L'appel du site utilise `with=realdiffusiondates`, limite 99 et offset 0. Le format ISO avec `T` est refusé (400, contrainte de date explicite) ; le format **`YYYY-MM-DD HH:mm:ss`** est accepté.

[Requête API vérifiée](https://android.middleware.6play.fr/6play/v2/platforms/m6group_androidmob/services/6play/guidetv?channel=M6,W9,6T,gulli&from=2026-12-07%2000%3A00%3A00&to=2026-12-08%2000%3A00%3A00&limit=100&offset=0&with=realdiffusiondates) : HTTP 200, objet indexé par `M6`, `W9`, `6T`, `gulli`, mêmes cardinalités 24/20/20/33. Le premier programme M6 commence la veille à 23:10 et finit à 00:25 : le chevauchement de minuit est fourni, à conserver. Pour ce même objet, les horaires réels sont 23:20:19 et 00:41:55 ; ne pas additionner ou mélanger deux représentations horaires.

Choix d'extraction : privilégier `diffusion_start_date`/`diffusion_end_date`, avec repli sur `real_diffusion_*` seulement lorsqu'un champ principal est absent, comme le code de sélection du bundle. Qualifier chaque créneau après ce choix, rejeter une fin incohérente. Champs de programme : `id`, `title`, `subtitle`, `description`, `display_image.external_key`, classification disponible. Rattachement : clé de groupe ou `channel.code` → `link` existant, avec `m6→M6`, `w9→W9`, `6ter→6T`, `gulli→gulli`. Les autres codes FAST déclarés dans le YAML ne sont pas couverts par cette vérification ; repli `[]`.

Interpréter les dates sans offset dans `Europe/Paris`, puis convertir en secondes UTC. Pour une fenêtre utilisateur, fabriquer les bornes éditoriales couvrantes et filtrer les instants au retour. Aux changements d'heure, rejeter un instant local inexistant ou ambigu sans preuve d'offset ; ne pas choisir arbitrairement une occurrence. La réponse actuelle ne qualifie pas les changements d'heure.

Pagination d'intégration : prendre des fenêtres d'une journée, limite 100 par groupe et offset explicite ; si un groupe atteint la limite, poursuivre avec une borne de pages et un diagnostic de troncature. Le comportement d'offset au-delà d'une page pleine n'est pas démontré par ces réponses de moins de 100 éléments : ne pas promettre une couverture complète pour toutes les chaînes/dates. Le décodage de l'état HTML imbriqué n'est **pas nécessaire** pour le chemin retenu, puisque l'API JSON est vérifiée.

## TF1+ : contexte géographique conservé, émission actuelle qualifiée

Sources : [page France](https://www.tf1.fr/tf1/direct), [page Belgique](https://www.tf1.fr/fr-be/tf1/direct), et la query `android_home_sliders_url` déjà déclarée dans `tf1-fr.yaml`, interrogée sur `https://app-api.tf1.fr/graphql/fr-fr/android` et `/fr-be/android` avec son hash et ses variables existants. Les quatre requêtes répondent 200 ; les deux API contiennent chacune dix items `SliderOfLive`.

Les dix `streamId` sont identiques dans cet échantillon : `L_STAR-ACADEMY-LE-LIVE-76008164`, `L_TF1`, `L_TMC`, `L_TFX`, `L_TF1-SERIES-FILMS`, `L_LCI`, `L_ARTE`, `L_LCP-PUBLIC-SENAT`, `L_NOVO19`, `L_L-EQUIPE`. Cette égalité ne prouve pas l'égalité des droits ou des catalogues complets. Le YAML existant dérive déjà `catalog_code` du pays d'exécution (FR/BE/LU/CH, repli `fr-fr`) : **conserver ce contexte**, sans fusion FR/BE ni forçage français global.

Les items Android exposent `live.title`, `startAt`, `endAt`, `streamId`, décorations, `liveChannel`, `rights` et `authEnabled`. `L_TF1` donne les mêmes instants dans les deux API : `2026-12-07T09:57:19Z` à `10:39:09Z`. Utiliser l'ancre `actions_live_channel_id` pour conserver exactement la cible de lecture existante ; garder `live.id` comme identité de créneau si approprié, jamais comme `channel`.

Les pages contiennent un `initialCurrentChannel` avec `now` et `next` ; le suivant TF1 commence à `10:39:10Z`, finit à `10:50:33Z`. Ces données sont dans le flux RSC `self.__next_f`, pas dans `__NEXT_DATA__`. Le lot 4 peut livrer l'émission actuelle depuis l'API déjà qualifiée sans implémenter de RSC. La disponibilité d'une journée ou du suivant via cette API n'est pas démontrée : couverture partielle assumée, `programs: []` pour une fenêtre non couverte. Les horaires UTC ne deviennent jamais des dates sans offset.

## RTLplay : échec principal et complément statique

Sources essayées : [page tvi](https://www.rtlplay.be/rtlplay/direct/tvi) et [storefront](https://lfvp-api.dpgmedia.net/RTL_PLAY/storefronts/accueil?temsPerSwimlane=20). Toutes deux retournent 403 ; un second GET du storefront avec les en-têtes du YAML (`lfvp-device-segment: TV>Android`, `x-app-version: 28`, type JSON) retourne également 403. Aucun endpoint de grille ni réponse de teaser n'est considéré validé par ces appels.

Le mapping local `live_entries` connaît `channelSeoKey`, `channelId`, `startsAt`, `endsAt`, titres et images. Réutiliser `actions_normalize_live_channel` pour la cible, et ne migrer un programme que si titre et début vérifiables existent. Les anciens `get_date` qui tronquent au jour ne conviennent pas aux horaires du guide. Couverture retenue en cas d'accès indisponible : aucune grille.

Le complément `append_static_items` existant intervient **après** la requête principale : un 403 empêche son exécution. Il ne garantit donc pas les six chaînes lors d'une erreur principale. Pour les conserver au lot 4, retenir une base statique déclarative (RTL tvi, RTL club, RTL plug, bel RTL, Radio Contact, RTL District), enrichie par une requête facultative via le mécanisme générique du lot 3 ; garder le diagnostic du storefront. Cette restructuration est interne au YAML prévu par le plan, sans repli RTL codé dans `catalog.rs`. Les cibles statiques sont les cibles existantes ; aucune lecture réelle supplémentaire n'est validée ici.

## Audit des primitives Scrapyfy et décisions pour le lot 3

Les chemins suivants sont relatifs à `server/crates/arachnea-scrapyfy/`. Ils décrivent le code actuel, pas un nouveau schéma YAML déjà disponible.

| Besoin | Preuve dans le code actuel | Décision minimale |
|---|---|---|
| Dates vers secondes UTC | `src/scrapyfy/actions/get_date.rs` rend du texte `%F %T`, ou conserve l'entrée non reconnue ; pas de conversion IANA paramétrable. `chrono` est disponible, pas de dépendance IANA déclarée dans cette crate. | Ajouter une conversion générique stricte, séparée de `get_date`, avec format d'entrée et unité explicites (RFC 3339, secondes, millisecondes, date locale avec fuseau IANA). Pas de détection par grandeur ni de modification des actions de catalogue existantes. Erreurs de créneau isolables ; sortie `type: number`. |
| Fenêtres éditoriales et paramètres fournisseur | Les paramètres sont des chaînes de template, pas un calendrier par source ; `ListLivesRequest` est encore vide. | Validation de bornes dans Stream ; résolution des jours et formatage de dates par primitives génériques, fuseau fourni par configuration. Injecter les fenêtres effectives par source **avant** construction des clés, y compris sans bornes explicites. Fournir l'addition de durée ISO explicite pour France TV ; pas de fin déduite du programme suivant. |
| JSON imbriqué | `actions/json_extract_text.rs` ne retourne que scalaires ; `pre_processes.rs` ne propose que `remove_text_blocks`. `http_client.rs::extract_next_data_json` cherche exactement le script `__NEXT_DATA__`. | Pour mewatch, extraire l'objet JSON littéral délimité par une affectation configurée avec un parseur JSON, puis l'exposer au moteur JSON. Une transformation de réponse générique et bornée suffit ; pas d'évaluation JavaScript distante. Aucun décodeur Redux/RSC n'est requis par M6/TF1 avec les chemins retenus. |
| Rattachement et normalisation | Groupes `object[]` et sous-queries disponibles ; `merge_items_by_field` fusionne des frères d'un même groupe, `set_nested_fields` ajoute des champs à des éléments imbriqués, `sort_items` trie numériquement si possible. `project_json_relations` projette des graphes de chaînes, pas des grilles. | Réutiliser ces primitives lorsqu'elles suffisent. Pour deux réponses séparées, prévoir un rattachement générique par clés explicites source/destination qui conserve les éléments non appariés de la liste de base ; configuration fournisseur en YAML. Déduplication, filtre de fenêtre et validation des créneaux restent génériques, jamais propres à M6 dans la façade. |
| Erreur facultative | `scraper/query_executor/sub_queries.rs` utilise `await?` ; `query_executor.rs` propage l'échec, y compris `apply_post_processes`. `post_processes/fetch_actions_to_field.rs` propage aussi l'erreur réseau. | Ajouter une politique **opt-in** d'enrichissement facultatif et borné. Préserver la liste de base et son tableau vide, abandonner les mutations partielles de l'enrichissement échoué, collecter une erreur contextualisée source/query/étape dans l'enveloppe. Ne pas convertir globalement les erreurs en succès, ni utiliser `empty_on_statuses` pour effacer le diagnostic. |
| Budget d'attente et pagination | Délai HTTP par défaut 25 s (`src/lib.rs`), sous-queries d'entrée généralement séquentielles, fetch racine à concurrence bornée ; `derive_pagination` décrit la suite mais ne parcourt pas toutes les pages d'un appel. | L'enrichissement doit avoir un budget global d'attente (proposition : 8 s par source) et concurrence maximale deux, avec plafonds de pages/éléments/segments explicites. Une requête par émission est exclue. Les pages nécessaires à la liste mewatch sont de la collecte principale : signaler une collecte incomplète, ne pas la confondre avec un guide vide. |
| Tableau vide | `scraper_data_node/render.rs::render_object_array` retourne `Value::Null` lorsque `items` et `children` sont vides, même avec `output_type: ObjectArray`. | **Déclarer `type: object[]` seul ne garantit pas `[]`.** Ajouter une option générique explicite de conservation des tableaux vides, par défaut désactivée pour préserver les sorties existantes. La propager jusqu'au rendu ; l'appliquer à `programs` seulement dans les configurations migrées. Ne pas utiliser un objet vide comme fausse émission. |

### Erreurs partielles et ETag : changement générique obligatoire

`QueryContext.validation` est réservé à la requête racine ; les contextes des sous-queries le mettent à `None`. Dans `scraper/query_executor/fetch.rs::fetch_responses_with_validation`, un 304 ou hash racine identique produit `FetchedResponse::NotModified` **avant** l'exécution des enrichissements. `scraper_agregator/execution.rs` peut ensuite servir les lignes enrichies en cache ou court-circuiter toute la réponse. Les téléchargements en post-traitement ne contribuent pas davantage au validateur racine.

Conséquence : une liste de chaînes inchangée peut masquer un guide modifié. Ajouter seulement les bornes aux paramètres ne corrige pas ce défaut. `global_etag.rs` assemble les fragments par source ; son assemblage ne découvre pas les dépendances HTTP manquantes.

Choix pour la première intégration : sur une query explicitement enrichie, recharger/revalider les dépendances nécessaires, empêcher le court-circuit 304 fondé sur la seule racine, puis calculer un validateur du résultat enrichi final déterministe. Une liste racine peut être réutilisée seulement si cela n'empêche pas de récupérer le guide. Une indisponibilité facultative doit restituer les chaînes et le diagnostic ; ne pas répondre 304 avec un ancien guide réussi ni supprimer le diagnostic parce que les seules données sont identiques. Une option simple est de ne pas émettre de validateur pour une exécution dégradée. Conserver le parcours conditionnel actuel des queries sans enrichissement ; pas de TTL EPG ajouté.

`server_cache_key` inclut groupe, source, query, paramètres triés, filtres et hash YAML. `server_cache_key_for_source` fusionne les paramètres spécifiques avant calcul : réutiliser cette identité en y mettant les fenêtres résolues. Vérifier également l'isolement session/profil existant pendant l'intégration ; le seul ajout de bornes ne constitue pas sa validation.

L'enveloppe `ScraperAggregationResult` possède déjà `data`, `errors` et `validations`, mais le chemin d'exécution actuel renvoie des lignes ou une erreur fatale : prévoir un collecteur de diagnostics d'enrichissement jusqu'à l'agrégateur, sans remplacer le succès de la source par une erreur totale. Les erreurs de la collecte principale restent visibles et conservent leur sémantique.

## Sortie du lot et suites

Chaque source étudiée possède un chemin d'extraction vérifié ou un repli explicite ; aucun endpoint déduit d'un bundle n'est annoncé comme fonctionnel sans réponse exploitable. L'API M6 vérifiée évite une extension Redux ; l'API TF1 actuelle évite une extension RSC ; la découverte mewatch justifie seulement l'extraction de JSON littéral. Les changements génériques d'erreur, rendu vide, temps, rattachement, pagination bornée et validation enrichie sont identifiés, **pas implémentés**.

Les vérifications restantes ne bloquent pas le lot 3 : lecture mewatch dans un contexte autorisé, accès RTLplay, autres dates France TV, journée complète TF1, pagination M6 saturée, charges maximales et changements d'heure. Elles conditionnent la couverture réellement livrée au lot 4. Si mewatch reste illisible, son ajout jouable doit être déclaré non livré, sans modifier silencieusement le périmètre validé.

Validation effectuée : décodage des réponses et états JSON, comptage des cinq pages mewatch et de leurs identifiants, comparaison FR/BE TF1, comparaison des quatre grilles M6, contrôle des bornes UTC et de l'intersection mewatch, inspection des chemins d'erreur et de validation du code. Les budgets et politiques proposés devront être exercés par les vérifications existantes lors du lot 3 ; ce rapport ne prétend pas les avoir exécutés.
