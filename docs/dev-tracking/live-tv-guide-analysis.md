# Analyse — Programme TV et lecture des directs

Date : 7 décembre 2026. Statut : lots 1 à 6 livrés (lot 4 avec repli mewatch prévu) (contrat, [inventaire complet](live-tv-guide-inventory.md) et [qualification technique](live-tv-guide-qualification.md)) ; lot 7 à réaliser.

Révision : format demandé par l'utilisateur intégré — chaque chaîne porte un tableau `programs` ; les métadonnées des émissions sont déplacées dans ses entrées. Les lots 1 à 6 sont documentés et livrés selon leurs limites explicites ; la validation intégrée reste à réaliser au lot 7.

## 1. Objectif et périmètre

Faire évoluer la vue « Directs » pour présenter les chaînes et leurs programmes TV, puis ouvrir le flux de la chaîne au clic. Chaque source doit pouvoir fournir son guide lorsqu'il existe ; une chaîne sans programme doit rester affichée et accessible.

Cette analyse couvre le backend Rust, les configurations YAML des cinq sources demandées et le frontend public Vue. Le lot 1 fige le contrat et l'inventaire ; aucun comportement applicatif n'est modifié à ce stade.

Périmètre validé pour la première version :

- Afficher une journée de programmes par chaîne, avec navigation par date et mise en évidence de l'émission en cours.
- Accepter une couverture partielle : certaines sources peuvent ne fournir que le programme actuel et le suivant.
- Un clic sur la chaîne ou sur une émission ouvre le **direct actuel de cette chaîne**, quelle que soit la date de l'émission. Un programme futur ne programme pas une lecture ultérieure ; un programme passé ne déclenche pas un replay. L'interface doit rendre cette action explicite.
- Conserver les liens directs restaurés depuis les routes et les directs événementiels existants.
- Ne pas ajouter de fournisseur EPG externe, de rappels, d'enregistrement ou de fonction « reprendre au début » dans ce périmètre.

## 2. État actuel dans le dépôt

### Backend

Dans `server/crates/arachnea-stream/src/stream_scraper.rs`, `ListLivesRequest` est vide ; `GetLiveRequest` reçoit `source` et `channel`.

Les méthodes effectives sont dans `src/stream_scraper/catalog.rs` :

- `list_lives` exécute la query du même nom sur les sources configurées, injecte `source` dans les résultats et utilise `CacheType::FullCache`.
- `get_live` exécute la query d'une seule source avec l'identifiant opaque `channel`, et retourne notamment les lecteurs disponibles.
- L'enregistrement des commandes se fait dans `src/reloadable_stream_scraper.rs`, via le contrôleur partagé. Une nouvelle commande doit fonctionner à travers REST et Tauri.

Le contrat actuel de `list_lives` représente une chaîne par entrée : `key`, `title`, `link`, `web-link`, images et parfois `title/alt`, `release-date`, `expire`. Ces derniers champs décrivent éventuellement l'émission actuelle ; ils ne constituent pas une grille de programmes.

Les réponses passent par `ScraperAggregationResult`, avec données, erreurs et validations. Il faut conserver ce mécanisme pour les échecs partiels.

La spécification actuelle est décrite dans `docs/specifications/arachnea-stream-fr.md`, sections 5.10 et paramètres des queries, ainsi que dans sa version anglaise.

### Frontend

| Fichier | Responsabilité actuelle |
| --- | --- |
| `front/public-app/src/views/LivesView.vue` | Décodage de la route live et montage de la page |
| `src/components/LiveEntryDetails.vue` | Liste des chaînes, sélection, chargement des lecteurs et composition du lecteur |
| `src/services/rustify/live.ts` | Appels `list_lives` / `get_live` et normalisation en `MediaItem` |
| `src/types/media.ts` | `MediaItem` et cible explicite `LiveSelectionTarget` |
| `src/services/rustify/apiClient.ts` | Transport REST/Tauri, cache conditionnel et traitement des réponses agrégées |

La liste est actuellement affichée avec `EntryDetailsCatalogSection`. Le chargement de la liste ne sélectionne pas automatiquement une chaîne. Une cible explicite peut être lue même si elle n'appartient pas à `list_lives` : ce comportement doit rester disponible.

`LiveSelectionTarget` fournit déjà la bonne identité de lecture : `{ source, channel }`. L'identifiant d'une émission ne doit pas remplacer l'identifiant de la chaîne envoyé à `get_live`.

## 3. Investigation des cinq sources

### Méthode et limites

Les pages demandées ont été interrogées le 7 décembre 2026. La lecture web a été complétée par des récupérations HTTP des pages et, pour mewatch et M6, des bundles publics liés par ces pages. Les scripts ont été inspectés comme texte, sans exécution. Une requête de programmes mewatch a également été vérifiée.

Les observations ci-dessous sont ponctuelles : elles ne garantissent ni la disponibilité future des endpoints ni leur couverture complète. Les captures temporaires restent hors du dépôt ; elles ne servent pas de fixtures ou de nouveaux tests.

### Synthèse

| Source | État du YAML actuel | Observation distante | Conséquence |
| --- | --- | --- | --- |
| mewatch | Contenus `video/live` reconnus dans le catalogue, mais **aucune query `list_lives` ou `get_live`** | Page et API de programmes accessibles | Ajouter aussi le parcours de liste et lecture live |
| France TV | `list_lives` via l'API mobile `/generic/directs?platform=apps` ; lecteur existant | Page des chaînes avec grille, dates ISO et durées | Relier la grille web aux identifiants de lecture mobiles |
| RTLplay | Liste via le storefront, complétée par six chaînes statiques ; lecteur existant | Page demandée : HTTP 403 depuis cet environnement | Ne pas annoncer une grille validée ; qualifier l'API avant extraction |
| M6+ | Liste via `/6play/live`, émission actuelle et dates de diffusion ; lecteur existant | Page du programme avec données structurées par chaîne et date | Extraire la grille, en respectant les codes des chaînes et le fuseau |
| TF1+ | Liste via les sliders live Android, métadonnées et horaires actuels ; lecteur existant | Page belge avec données `now` / `next`, horaires et `streamId` | Supporter d'abord la couverture effectivement disponible ; vérifier l'accès à une journée complète |

### mewatch — `mewatch-sg.yaml`

Source : [TV Guide](https://www.mewatch.sg/channel-guide).

La page répond HTTP 200. Elle embarque un objet `window.__data` contenant notamment :

- La configuration du guide sous `cache.page["/channel-guide"]`.
- Une liste « All Channels », identifiant observé `239614`, avec des items de type `channel`.
- Une pagination : 117 éléments annoncés, taille de page 24 et cinq pages lors de l'observation. Extraire uniquement la première page ferait disparaître des chaînes.
- Un objet `schedule` vide dans le HTML observé : les programmes ne sont donc pas déjà tous présents dans cet état initial.

Le bundle public `axis` définit des lectures `/schedules`, `/schedules/{id}` et `/next-schedules`. La méthode de liste accepte notamment `channels` (CSV), `date`, `hour`, `duration`, `intersect`, `limit`, `sub`, `segments` et `lang`.

Une [requête publique de programmes](https://cdn.mewatch.sg/api/schedules?channels=97098&date=2026-12-07&hour=0&duration=24&sub=Anonymous&segments=all&lang=en) a répondu HTTP 200 avec une liste contenant `schedules`. Les émissions observées fournissent `channelId`, `id`, `startDate`, `endDate`, `isGap` et un objet `item` contenant titre, description, images et informations de restriction. Les horaires sont des dates ISO avec `Z`.

Approche : conserver l'API de catalogue déjà configurée (`https://cdn.mewatch.sg/api`), découvrir et paginer les chaînes, puis charger leurs programmes par lots bornés. Ne pas traiter l'identifiant de liste observé comme une constante universelle sans vérifier la découverte depuis la page/configuration.

Pour `get_live`, réutiliser autant que possible le parcours de résolution générique déjà utilisé par les entrées de type `channel` : le YAML sait déjà interroger `/items/{id}/videos`. Il faut néanmoins vérifier une lecture réelle et les éventuelles restrictions premium, géographiques ou DRM ; la présence d'un programme ne prouve pas sa lisibilité.

À qualifier : unité et limites de `duration`, sémantique de `date/hour` par rapport au fuseau, couverture aux limites de journée, pagination complète, restriction des offres et format exact des identifiants de lecture. Le fuseau éditorial attendu est `Asia/Singapore` ; les instants UTC observés doivent rester intacts.

### France TV — `francetv.yaml`

Source : [La grille des programmes](https://www.france.tv/chaines/).

La page répond HTTP 200 et affiche des groupes par chaîne et une sélection de dates. Le HTML contient des éléments `<time dateTime="…Z">` et des durées ISO `PT…`. Les données d'hydratation Next.js contiennent notamment `channel`, `isoDate`, `isoDuration`, `programTitle` et `broadcastBeginDate`.

Approche : privilégier un endpoint JSON du site s'il peut être identifié et validé ; sinon extraire le HTML sémantique en conservant le regroupement par chaîne. Les classes CSS générées sont fragiles. Le flux React Server Components `self.__next_f` observé n'est pas un bloc `__NEXT_DATA__` : l'option existante `extract_next_data` ne doit pas être supposée compatible.

Points à traiter : correspondance entre slugs web (`france-2`, etc.) et `channel/si_id` ou `partner/si_id` utilisés par `get_live`, choix effectif de la date, et présence de partenaires dans la grille. Ne pas ajouter une chaîne partenaire à la liste jouable tant qu'une cible de lecture valide n'a pas été établie.

Une fin peut être calculée à partir d'un début et d'une durée ISO explicite. L'heure de début suivante ne suffit pas à prouver la fin réelle d'une émission. Vérifier également que la date représente bien la diffusion linéaire, et non la date originale d'un contenu replay.

### RTLplay — `rtlplay-be.yaml`

Source : [RTL tvi en direct](https://www.rtlplay.be/rtlplay/direct/tvi).

La récupération HTTP de cette page renvoie **403**. La structure du guide et ses endpoints ne sont pas validés pendant cette analyse.

Le YAML apporte déjà une base utile : les teasers `LIVE_CHANNELS` exposent notamment `channelSeoKey`, `channelId`, `startsAt` et `endsAt`. `list_lives` complète les résultats avec RTL tvi, RTL club, RTL plug, bel RTL, Radio Contact et RTL District via `append_static_items`.

Approche : inspecter les réponses de l'API storefront existante et le chargement du direct dans un environnement permettant son accès pour identifier une éventuelle grille. Les champs du programme en cours ne doivent pas être présentés comme une journée complète.

Le guide devra utiliser la même normalisation des identifiants que `get_live`. L'absence de grille pour une chaîne radio ou FAST est un résultat acceptable. Le complément statique actuel doit être conservé ; il ne constitue toutefois pas à lui seul une garantie de repli si la requête principale échoue avant son post-traitement. Ce cas doit être vérifié explicitement.

### M6+ — `m6play-fr.yaml`

Source : [Programme TV M6](https://www.m6.fr/m6/programme-tv).

La page répond HTTP 200 et fournit titres, horaires et descriptions. Son état `root.__dehydratedState` contient une chaîne JSON `__reduxState`, qui contient elle-même `epg.programByDateByChannel`, indexé par code de chaîne puis par date. Les objets observés fournissent notamment `diffusion_start_date`, `diffusion_end_date`, `title`, `subtitle`, `description`, `channel` et `display_image`.

Le bundle du guide confirme l'utilisation de ces dates et la possibilité de dates de diffusion réelles alternatives. L'extraction nécessite donc de décoder proprement l'état externe puis le JSON imbriqué, ou d'identifier l'endpoint JSON équivalent. Le support actuel de prétraitement des réponses ne constitue pas un décodeur générique de cet état.

Approche : préférer l'API de grille si elle est vérifiée ; sinon extraction déclarative de l'état sérialisé avec un mécanisme générique adapté. La page M6 seule ne prouve pas que toutes les chaînes du YAML ont un guide accessible au même endroit.

Préserver la correspondance existante des codes, notamment `m6 → M6`, `w9 → W9`, `6ter → 6T`. Les dates de diffusion observées n'ont pas d'offset : il faut les interpréter dans `Europe/Paris`, avec changement d'heure, avant conversion UTC. Ne pas ajouter arbitrairement `Z`.

### TF1+ — `tf1-fr.yaml`

Source : [TF1 en direct, version belge](https://www.tf1.fr/fr-be/tf1/direct).

La page répond HTTP 200. Son hydratation `self.__next_f` expose notamment `initialCurrentChannel`, des structures `now` et `next`, `startAt`, `endAt`, `streamId` et des informations de chaîne. Les dates observées portent `Z` ; un identifiant observé est `L_TF1`.

Le YAML connaît déjà la conversion des identifiants de stream en identifiants de lecture. Cette conversion doit être partagée avec l'extraction du guide, sans envoyer l'UUID d'une émission à `get_live`.

Approche : examiner en priorité les API JSON/GraphQL déjà utilisées par la source. Le HTML confirme au moins des émissions actuelles et suivantes ; **l'accès à une grille journalière complète n'est pas démontré**. Ne pas extrapoler une journée à partir de ces données.

La page demandée utilise le contexte `fr-be`, alors que la source existante est française. Il faut comparer les chaînes et droits disponibles, conserver explicitement le contexte géographique choisi et éviter une fusion silencieuse de catalogues FR/BE. Comme pour France TV, `extract_next_data` seul ne traite pas le format RSC observé.

## 4. Options d'architecture

| Option | Avantages | Limites |
| --- | --- | --- |
| **Enrichir chaque chaîne de `list_lives` avec `programs`** | Format demandé, une identité de chaîne et un parcours de lecture conservés, pas de jointure frontend | Nécessite de borner la grille et d'isoler les erreurs de récupération des programmes |
| Ajouter une commande de programmes séparée | Chargement indépendant par source/date | Contrat supplémentaire et jointure frontend ; inutile pour le format retenu en première version |
| Fournisseur EPG central extérieur aux sources | Peut homogénéiser certaines grilles | Dépendance et correspondances supplémentaires ; hors demande actuelle |

**Approche retenue pour le plan : enrichir `list_lives` avec `programs`, conformément à la proposition de l'utilisateur.** La chaîne reste l'élément principal et son guide un enrichissement facultatif. La recommandation précédente d'une commande séparée est remplacée. L'extraction, les correspondances et la mise en forme propres aux sources restent en YAML/actions ou dans des traitements génériques Scrapyfy, conformément aux instructions du dépôt.

## 5. Contrat validé

### Commandes

- Conserver `get_live` et la cible `{source, channel}` sans changement.
- Étendre les éléments de `list_lives` avec `programs`, toujours sérialisé comme un tableau, éventuellement vide. Ne pas ajouter de commande `get_live_programs` dans cette première version.
- Pour la navigation par date, étendre `ListLivesRequest` avec les paramètres facultatifs `start` et `end`, fournis ensemble. Sans fenêtre explicite, charger la journée UTC courante commune. Le frontend fournit sa fenêtre pour afficher une journée cohérente dans le fuseau utilisateur.
- `start` et `end` sont des **timestamps Unix entiers en secondes**, en entrée comme dans les programmes. Fenêtre semi-ouverte `[start, end[`. Retourner les émissions qui intersectent cette fenêtre, y compris celles ayant commencé avant minuit.
- Le backend valide les types, la présence conjointe des bornes, leur ordre et l'amplitude maximale. Sept jours maximum (604800 secondes) par appel ; le frontend demande une journée à la fois.
- Les adaptateurs YAML traduisent cette fenêtre vers les paramètres du fournisseur. Les conversions de fuseaux et de durées qui nécessitent du Rust doivent être génériques ; leur faisabilité avec les actions existantes doit être vérifiée avant de choisir une extension de schéma.
- Une source sans guide produit ses chaînes avec `programs: []`. Le frontend n'a pas besoin de découvrir une nouvelle commande. Une éventuelle capacité de couverture du guide devra être fondée sur la configuration effective, si sa présentation devient nécessaire.

Réponse : réutiliser l'enveloppe `ScraperAggregationResult` et ses erreurs contextualisées. Exemple d'un élément de chaîne dans les données de `list_lives` :

```json
{
  "source": "provider-id",
  "key": "channel-key",
  "link": "opaque-live-channel-id",
  "title": "Channel name",
  "media-type": "video/live",
  "web-link": "https://example.org/channel/live",
  "img/logo": { "link": "https://example.org/channel-logo.png" },
  "programs": [
    {
      "key": "provider-program-id",
      "title": "Program title",
      "title/alt": "Episode title",
      "description": "Optional program description",
      "start": 1796670000,
      "end": 1796673600,
      "img/landscape": { "link": "https://example.org/program.jpg" }
    }
  ]
}
```

La structure d'image et les noms `title`, `title/alt`, `description` et `key` reprennent les conventions existantes ; les horaires du guide utilisent les nouveaux champs numériques `start` / `end`. Les clés JSON `img/landscape` et `title/alt` restent littérales. Dans le YAML, l'URL de l'imagette s'écrit `img/landscape > link`.

| Niveau | Métadonnées à conserver ou déplacer |
| --- | --- |
| Chaîne | `source`, `key`, `link`, `web-link`, nom et éventuel titre alternatif de la chaîne, logo et description propres à la chaîne |
| `programs[]` | Titre de l'émission, titre alternatif ou d'épisode, début/fin, imagette, synopsis et éventuelles métadonnées propres à l'émission déjà exposées : langues, thèmes, classification ou durée |

Les métadonnées d'émission actuellement à la racine doivent être déplacées, notamment `title/alt`, `release-date`, `expire`, description et images **lorsqu'elles décrivent le programme**, et non la chaîne. Les horaires migrent vers `start` / `end` ; ne pas conserver deux représentations horaires concurrentes. Le nom de la chaîne reste dans `title`. Un titre alternatif propre à la chaîne reste à la racine. Ne pas déplacer mécaniquement tous les champs portant le même nom : vérifier leur sens dans chaque source.

Chaque entrée exploitable nécessite un titre et un début valide. `key`, `title/alt`, `end`, l'imagette et les autres métadonnées sont facultatifs. Une fin inconnue reste absente ; ne pas utiliser `0` ou une valeur inventée. Une source qui ne donne que l'émission en cours peut produire un seul élément. L'absence de guide produit `programs: []`, sans fausse émission reprenant le nom de la chaîne.

L'identité d'une chaîne est toujours le couple `(source, link)`, qui devient `{source, channel: link}` pour `get_live`. Les programmes héritent de cette cible et ne portent pas un identifiant de lecture indépendant. L'identité d'une émission utilise `key` lorsqu'il existe, sinon une clé composée de la chaîne et de son début ; jamais son index dans la réponse. Dédupliquer, trier et borner les résultats sans fusionner les chaînes de fournisseurs différents.

Cette migration des métadonnées est une modification du contrat de `list_lives` : adapter ensemble les YAML, les consommateurs frontend, les fixtures et les spécifications. Les autres commandes de catalogue conservent leurs champs actuels.

### Règles temporelles

- Normaliser les instants en timestamps Unix en secondes en préservant leur sens ; conserver/configurer le fuseau éditorial de la source. Convertir explicitement les millisecondes éventuelles des fournisseurs, sans détection implicite côté frontend.
- Construire les limites de journée à partir du fuseau choisi pour l'interface, puis convertir en UTC : une journée peut durer 23 ou 25 heures.
- Affichage : fuseau de l'utilisateur, indiqué dans la vue, avec conversion des horaires de Singapour et d'Europe.
- Ne pas réutiliser aveuglément `get_date` : le format `yyyy_mm_dd_hh_mm_ss` actuel produit un texte sans offset, même lorsqu'il reçoit du RFC 3339. Cela perd l'information nécessaire au guide.
- Une émission est en cours si `start <= now < end`, lorsque sa fin est connue. Sans fin vérifiée, ne pas inventer une progression ou une durée.
- Écarter les créneaux invalides sans supprimer la chaîne ; conserver les trous de grille et les restrictions connues.

### Absence et erreur de guide

Le backend enrichit chaque chaîne avec son tableau `programs` en YAML/actions ou via un mécanisme générique. Il conserve la chaîne si le chargement du guide échoue. Le frontend affiche directement cette structure et ne filtre jamais une chaîne sur la présence d'émissions.

Un tableau vide suffit pour afficher « Programme indisponible » et le bouton de lecture. Il ne permet pas à lui seul de distinguer absence de couverture et erreur : conserver les erreurs contextualisées dans l'enveloppe existante. Ne pas inventer cette distinction depuis `programs: []`. Une erreur de guide ne doit pas invalider une liste de chaînes récupérée avec succès.

Point de qualification obligatoire : vérifier comment les sous-requêtes Scrapyfy propagent leurs erreurs. Si une sous-requête de guide invalide actuellement le résultat parent, ajouter un mécanisme **générique et explicite** d'enrichissement facultatif, limité aux erreurs du guide. Ne pas masquer les erreurs de la requête principale ni ajouter de repli propre à un diffuseur dans `stream_scraper/catalog.rs`.

Les programmes dont aucune cible de chaîne valide n'est connue ne doivent pas créer de fausses entrées jouables. Le clic doit toujours utiliser une cible de lecture vérifiée, indépendamment de l'état du guide.

## 6. Interface proposée

Conserver la route et le lecteur actuels. Remplacer la collection de cartes de chaînes de la vue Directs par une présentation de programme TV : une ligne par chaîne avec nom/logo, bouton de lecture et émissions de la journée. Sur petit écran, utiliser des listes verticales de créneaux ; une grille horizontale dense n'est pas indispensable à la première version.

Prévoir un sélecteur de date, une action « Maintenant », les horaires, le titre et la mise en évidence de l'émission en cours. Afficher « Programme indisponible » et conserver le bouton « Regarder le direct » lorsque nécessaire. Pour un créneau passé ou futur, le libellé de l'action précise qu'il ouvre le direct actuel.

Découpage Vue proposé, avec Composition API et TypeScript :

| Élément | Responsabilité et contrat |
| --- | --- |
| `LivesView.vue` | Conserver le décodage de route et la composition générale |
| `LiveEntryDetails.vue` | Conserver le parcours de sélection et lecture ; accueillir le guide |
| `LiveTvGuide.vue` | Présenter date, chargements et liste ; reçoit les chaînes avec `programs` et leurs états, émet sélection de date et cible live |
| `LiveTvChannelRow.vue` | Présenter une chaîne et ses créneaux ; reçoit la chaîne avec `programs` et l'heure courante, émet la cible live sélectionnée |
| `useLiveTvGuide.ts` | Charger `list_lives` pour la fenêtre sélectionnée, gérer réponses périmées et rafraîchissement |
| Types dédiés au guide | Définir `LiveProgram` et `LiveChannel` avec `programs: LiveProgram[]` ; conserver `MediaItem` pour le raccordement au lecteur |

Limiter l'extraction de logique de `LiveEntryDetails` au nécessaire. Ne pas refondre les composants génériques du catalogue ni les lecteurs des autres vues.

Conserver les protections contre les réponses périmées lors d'un changement rapide de date, de source, de session ou de profil. Au changement d'émission, actualiser la présentation sans relancer le lecteur du même direct. Préserver la sélection au rafraîchissement et arrêter les timers au démontage.

Les actions restent accessibles au clavier, avec libellés de chaîne et horaires compréhensibles. Utiliser les traductions existantes FR/EN pour tous les nouveaux messages.

## 7. Cache, performances et dégradation

Le cache Scrapyfy existant repose sur la revalidation ETag ; son TTL de stockage est une borne de sécurité, pas une politique fonctionnelle de fraîcheur. Ajouter arbitrairement un TTL EPG à cette couche serait une modification distincte.

Réutiliser le cache conditionnel existant avec des clés incluant la fenêtre et les sources de chaque exécution. Le validateur de la réponse enrichie doit refléter les programmes, pas seulement la liste de chaînes. Lorsque les bornes sont omises, résoudre la journée courante avant la construction de la clé de cache pour éviter un résultat conservé au changement de jour. Proposition initiale côté frontend : rafraîchir la journée courante toutes les cinq minutes uniquement lorsque la vue est active ; actualiser localement l'heure courante sans requête réseau. Les autres dates se chargent à la demande.

Préférer des requêtes groupées quand le fournisseur les supporte, borner pagination, concurrence et temps d'attente, et éviter un appel réseau par émission. L'enrichissement dans `list_lives` augmente potentiellement le délai du premier affichage : fixer un budget d'attente du guide et restituer les chaînes avec un guide vide en cas d'échec. Ne pas promettre un affichage progressif par source avec une réponse agrégée unique. Une chaîne déjà affichée reste lisible pendant le rafraîchissement. Un éventuel affichage du dernier résultat réussi doit porter un état périmé explicite et rester isolé par session/profil.

## 8. Plan d'implémentation

Les lots sont ordonnés par dépendance. Chaque lot doit garder documentation et contrats alignés ; la fonctionnalité complète nécessite l'ensemble des lots applicables.

### Lot 1 — Figer le contrat et inventorier les consommateurs (terminé)

État livré : spécifications [FR](../specifications/arachnea-stream-fr.md#510-directs--list_lives-et-get_live) et [EN](../specifications/arachnea-stream-en.md#510-live-channels--list_lives-and-get_live), [inventaire des 14 sources, consommateurs et fixtures](live-tv-guide-inventory.md). Les formats actuels et leur migration sont explicités ; aucune migration de code anticipée sur les lots 3 à 6.

1. Appliquer le contrat validé en section 5 : `programs`, `start`, `end`, unité seconde et règles de champs facultatifs.
2. Recenser toutes les sources déclarant `list_lives`, pas seulement les cinq étudiées, ainsi que tous les consommateurs de cette commande et leurs fixtures.
3. Pour chaque source, identifier les champs de chaîne et d'émission actuellement mélangés. Préparer leur migration vers `programs[]` sans perdre les noms/logos de chaînes.
4. Documenter les types et la fenêtre dans les spécifications Stream FR/EN ; conserver le contrat de `get_live`.

Livrable : contrat unique documenté et liste des fichiers à migrer. Critère de sortie : aucun consommateur de `list_lives` ni source existante n'est laissé avec un format contradictoire.

### Lot 2 — Qualifier les fournisseurs et les primitives génériques (terminé)

État livré : [rapport de qualification](live-tv-guide-qualification.md), avec API M6 multi-chaînes vérifiée, pagination et horaires UTC mewatch vérifiés, couverture partielle France TV/TF1 et replis explicites. Lecture mewatch non validée (403), RTLplay inaccessible (403). Audit préalable au lot 3 du moteur : erreurs de sous-queries fatales, validation limitée à la racine et tableau d’objets vide rendu `null` ; extensions génériques identifiées au lot 2 et livrées au lot 3. Les conclusions actualisées de ce rapport complètent les observations initiales de la section 3.

1. Confirmer les paramètres temporels et la pagination de mewatch ; vérifier son parcours de lecture de chaîne.
2. Qualifier les dates et identifiants France TV, les grilles multi-chaînes M6, le contexte FR/BE et la couverture TF1, puis les accès API RTLplay.
3. Examiner l'extraction de JSON imbriqué, la conversion de dates/fuseaux en timestamps numériques et le rattachement de programmes à leur chaîne dans les actions existantes.
4. Vérifier la propagation des erreurs de sous-requêtes et l'ETag des résultats enrichis. Prévoir uniquement les extensions génériques nécessaires à l'enrichissement facultatif et aux conversions temporelles.

Livrable : choix d'extraction par fournisseur, correspondances des identifiants et limites de couverture. Critère de sortie : chaque source a un chemin d'extraction vérifié ou un repli explicite sans programme ; aucun endpoint hypothétique n'est considéré comme livré.

### Lot 3 — Étendre l'exécution backend (terminé)

Correction demandée pendant le lot 3 : aucune nouvelle configuration `query_execution` ni aucun nouveau `query_param_mappings` pour les dates. La nullabilité se déclare directement sur les entrées (`nullable: false`, `true` par défaut). Les conversions vers les instants UTC réutilisent l'action `get_date`, avec `timezone` facultatif et formats Unix explicites ; l'affichage en heure locale reste au frontend. Sans bornes explicites, la journée UTC commune est résolue avant le cache, conformément au choix confirmé par l’utilisateur.


1. Ajouter les bornes facultatives à `ListLivesRequest` dans `stream_scraper.rs`, valider leur présence conjointe et leurs limites.
2. Faire transiter ces bornes dans l'enregistrement existant de `list_lives` dans `reloadable_stream_scraper.rs`, puis dans `stream_scraper/catalog.rs` comme paramètres de queries. Ne pas y façonner les données propres aux sources.
3. Fournir les conversions temporelles et le mécanisme générique d'enrichissement facultatif identifiés au lot 2, si les primitives actuelles ne suffisent pas. Lire les instructions des crates concernées avant modification.
4. Garantir un tableau `programs` vide par défaut via la configuration ou un traitement générique, y compris sur les sources non dotées de guide.
5. Vérifier les clés de cache, les validateurs des sous-requêtes, les erreurs contextualisées et la conservation des chaînes lors d'une erreur de guide.

État livré : validation des fenêtres et transmission REST/Tauri, `programs: []` sur les 14 sources existantes, sous-queries facultatives bornées (8 secondes, deux requêtes simultanées, 10000 éléments), extraction JSON embarqué, jointure et normalisation des intervalles. Les validateurs reflètent le résultat final ; une erreur de guide conserve les chaînes avec diagnostic et invalide le cache enrichi. Les vérifications existantes couvrent les erreurs principales, les erreurs de guide et délais dépassés, le changement de guide sans changement de racine, les limites temporelles et la persistance. Les guides fournisseurs et la migration de leurs métadonnées sont décrits au lot 4 ci-dessous.

Livrable : chemin REST/Tauri capable de retourner des chaînes enrichies dans la fenêtre demandée. Critère de sortie : une erreur d'enrichissement ne détruit pas les chaînes récupérées ; les erreurs principales restent visibles.

### Lot 4 — Migrer les YAML et intégrer les guides (livré avec repli mewatch)

État livré : migration des métadonnées des huit sources concernées ; les six autres gardent leurs tableaux vides déjà déclarés au lot 3. France TV rapproche les cartes HTML sémantiques des slugs mobiles et conserve les instants de diffusion mobiles ; la fin HTML utilise la durée ISO explicite. M6 utilise le guide multi-chaînes avec journées couvrantes, offsets 0/100/200 conditionnels, diagnostic si la dernière page est pleine et conversion `Europe/Paris`. TF1, RTBF et RTLplay exposent leurs émissions actuelles ; la base déclarative RTLplay conserve les six chaînes et le diagnostic du storefront lors d'un 403. Les 14 fixtures existantes vérifient le type tableau et leur adaptateur commun contrôle les créneaux, l'ordre, les identités et les anciens champs horaires.

**Limite explicite : l'ajout live et la pagination mewatch ne sont pas livrés.** Le descripteur vidéo exact a de nouveau répondu 403 le 7 décembre 2026. Le repli validé au lot 2 s'applique : aucune nouvelle capacité `list_lives` / `get_live` n'est annoncée pour cette source. Ce point reste suivi, sans présenter sa grille comme jouable. Aucun frontend n'est modifié dans ce lot.

#### Bilan du lot 4

Vérifications du 7 décembre 2026, sans nouveau scénario de test ni infrastructure ajoutée :

| Contrôle | Résultat et limites |
| --- | --- |
| `cargo check -p arachnea-stream` | Réussi |
| `cargo test -p arachnea-stream --lib` | 14 réussis, 5 scénarios distants ignorés ; les serveurs locaux nécessitent une exécution hors restriction de sockets du bac à sable |
| Chargement/aller-retour des YAML Scrapyfy | Scénario existant `service_configs_load_and_round_trip` réussi |
| Erreurs facultatives et cache enrichi | Scénario existant `execute_query_async_preserves_partial_success_and_error_code` réussi (403, délai, erreurs principales et changement du guide seul) |
| Captures conservées du lot 2, exécutées avec les YAML migrés | France TV : 16 chaînes, 65 créneaux ; M6 : quatre chaînes, 94 créneaux ; TF1 : dix chaînes, dix émissions actuelles. Vérification manuelle via un exécutable et des serveurs HTTP temporaires hors dépôt ; la réponse principale M6 est reconstituée depuis les données qualifiées, les réponses de grille restent celles du lot 2 |
| Pagination M6 adaptée temporairement | Une première page de 100 éléments déclenche `offset=100` et restitue 101 créneaux M6. Trois pages pleines déclenchent un diagnostic d’enrichissement, conservent les quatre chaînes et les éventuels créneaux actuels ; aucune grille tronquée n’est présentée comme complète |
| RTLplay 403 local | Six chaînes conservées avec `programs: []` et diagnostic |
| Listes distantes réelles | France TV : 16 chaînes/82 créneaux ; M6 : huit chaînes/100 créneaux (dont des émissions FAST actuelles) ; TF1 : dix/dix ; RTLplay : six/six ; RTBF : sept entrées/sept créneaux avant déduplication des cibles ; ARTE : une/aucun ; LN24 : une/aucun ; RMC BFM : seize/aucun |
| mewatch | `/items/97098/videos` avec les paramètres YAML : nouveau HTTP 403 ; aucune capacité live ajoutée |
| Formatage | `rustfmt --check` réussi sur l’aide modifiée et `git diff --check` réussi ; `cargo fmt --all --check` signale un espacement préexistant dans `src/services/francetv_resolver.rs:49`, hors périmètre et laissé intact |

Ces nombres sont des observations ponctuelles, pas des garanties de couverture ni des preuves de lecture vidéo. Le storefront RTLplay, refusé au lot 2, est accessible lors de cette vérification ; seul son programme actuel est intégré. Les émissions RTBF sont regroupées par cible `link` lorsque le widget répète une chaîne. Les contrôles existants de sources vérifient désormais tableaux, titres/débuts, fins strictement postérieures, ordre, identités et absence de `release-date`/`expire` concurrents. Le type et les bornes restent ceux du lot 3.

La pagination M6 distante au-delà d’une page pleine reste non rencontrée en production ; son parcours est vérifié localement avec les primitives existantes. Les fins HTML France TV sont calculées uniquement depuis les durées ISO explicites ; aucun horaire de replay ni créneau suivant n’est utilisé. Les dates non couvertes donnent un guide vide. Les grilles restent partielles, les changements d’heure restent soumis au rejet des instants locaux ambigus/inexistants, et le budget facultatif peut réduire la couverture des fenêtres longues. Le frontend, REST/Tauri de bout en bout et la lecture réelle restent aux lots 5 à 7.

Étapes du périmètre :

1. Migrer les métadonnées d'émission vers `programs[]` dans toutes les sources concernées par le nouveau contrat. Utiliser `programs: []` lorsque rien n'est disponible.
2. Ajouter la liste et la lecture live mewatch, puis l'extraction de ses horaires. Borner et parcourir toutes les pages de chaînes.
3. Intégrer France TV et M6 avec leurs correspondances d'identifiants et leurs conversions temporelles.
4. Intégrer les données TF1 effectivement vérifiées, puis RTLplay selon le résultat de qualification ; documenter les couvertures partielles et maintenir la chaîne si son guide est indisponible.
5. Adapter les fixtures et assertions existantes affectées sans créer de nouvelle infrastructure ou de nouveaux scénarios de test.

Livrable : sorties homogènes de `list_lives`. Critère de sortie : titres, horaires et imagettes d'émissions figurent dans `programs` ; aucune cible de lecture n'utilise l'identifiant d'une émission.

### Lot 5 — Adapter les types et le chargement frontend (terminé)

État livré : types partagés `LiveChannel`, `LiveProgram` et `LiveGuideWindow` dans `front/public-app/src/types/live.ts` ; normalisation de `programs` et bornes dans `services/rustify/live.ts`. Les chaînes et programmes sont dédupliqués par identité stable et les programmes triés ; une émission sans titre/début numérique entier ou avec une fin invalide est ignorée. Une fin inconnue reste absente et ne suffit pas à désigner une émission en cours. Les images, titres alternatifs, descriptions, langues, thèmes et durées reprennent les conventions existantes.

`useLiveTvGuide.ts` charge la journée locale (23/24/25 heures selon la date) ou une fenêtre explicite réactive ; il conserve la sélection et les cibles hors liste, ignore les réponses dépassées et purge les données au changement de session/profil. La liste existante de `LiveEntryDetails.vue` utilise cet adaptateur ; aucune chaîne n'est sélectionnée automatiquement. Les routes et la liste partagent désormais la même identité `get_live` fondée sur `(source, link)`. L'émission actuelle enrichit la présentation, sans modifier la cible ni relancer le lecteur. Une chaîne sans guide reste sélectionnable. L'horloge locale est actualisée toutes les 30 secondes ; la fenêtre couvrant aujourd'hui est rechargée toutes les cinq minutes uniquement lorsque la vue est active et visible, avec arrêt des timers et retrait des écouteurs au démontage. Le passage à minuit renouvelle la journée locale par défaut. Les autres fenêtres se chargent à la demande.

Un échec de rafraîchissement conserve la dernière liste avec un état périmé explicite FR/EN et laisse le lecteur visible. Le transport partagé rejette aussi les réponses d'un ancien profil avant de réutiliser/remplir son cache conditionnel. Les diagnostics d'enrichissement partiel continuent de passer par le mécanisme agrégé existant ; ils ne signifient pas que toute la grille est disponible.

Vérifications du 7 décembre 2026 : `npm run type-check`, `npm run build-only`, `npm run lint:css` réussis. Le build signale les avertissements de taille de chunks et de répertoire de sortie hors racine du projet. Aucun test ajouté. La validation interactive navigateur/Tauri, les lectures réelles et le guide visuel restent aux lots 6 et 7.

1. Définir les types partagés `LiveProgram` et `LiveChannel` ; conserver les conventions d'images et titres existantes.
2. Adapter `src/services/rustify/live.ts` pour normaliser `programs`, accepter les bornes et garder l'identité stable de la chaîne. Une émission invalide est ignorée sans supprimer la chaîne.
3. Conserver un adaptateur vers `MediaItem` / `LiveSelectionTarget` pour le lecteur et les routes restaurées. Les métadonnées affichées du programme actuel sont dérivées de `programs`, sans déplacer son identifiant dans la cible de lecture.
4. Ajouter `useLiveTvGuide.ts` pour le chargement par fenêtre, les réponses périmées, la conservation de la sélection, le rafraîchissement et le nettoyage des timers.

Livrable : modèle normalisé et chargement du guide raccordés au parcours live existant. Critère de sortie : une chaîne avec un tableau vide est sélectionnable et une route hors liste reste lisible.

### Lot 6 — Présenter le guide et raccorder la lecture (terminé)

État livré : `components/live-tv/LiveTvGuide.vue` présente les dates et états du guide, `LiveTvChannelRow.vue` présente une chaîne et ses créneaux. Le guide remplace la collection de cartes dans `LiveEntryDetails.vue` et occupe la largeur disponible sous le lecteur. Les chaînes exposent nom/logo, source, sélection et bouton « Regarder le direct », même sans programme. Les émissions affichent horaires locaux avec offset UTC, titre, titre d'épisode, imagette éventuelle et indication « En cours ». Les fins inconnues restent explicitement inconnues ; les créneaux traversant minuit affichent leur date aux bornes concernées. L'aide FR/EN précise le fuseau, la couverture partielle et l'ouverture du direct actuel pour tout clic, y compris passé/futur.

La date native et l'action « Maintenant » chargent une journée locale ; revenir à aujourd'hui réactive le suivi de minuit. Les rails de programmes défilent horizontalement sur bureau et deviennent des listes verticales sur mobile. « Maintenant » repositionne les rails de bureau sur leur émission actuelle sans déplacer le focus. Les actions sont des boutons natifs utilisables au clavier, les champs sont étiquetés, les états sont annoncés et les images en échec sont ignorées via le mécanisme existant. La préférence de cadrage des imagettes reste transmise par la vue live.

Toute sélection transmet uniquement `LiveSelectionTarget` de la chaîne. Cliquer à nouveau sur le même direct déjà résolu/en chargement ne le relance pas ; une nouvelle chaîne invalide immédiatement la résolution précédente. Les changements de programme/date ne remplacent pas la source du lecteur. Le guide reste accessible au chargement, en erreur ou vide, y compris avec une route hors liste. La fenêtre du dernier résultat réussi est exposée par le composable pour afficher sa date explicitement si la date demandée n'a pas encore été chargée, tout en conservant les chaînes sélectionnables.

Vérifications du 7 décembre 2026 : `npm run type-check`, `npm run build-only`, `npm run lint:css` et `git diff --check` réussis. Avertissements de build : chunks de plus de 500 kB et sortie hors racine du projet. Aucun test ni infrastructure ajouté au dépôt.

Contrôle navigateur de l'implémentation réelle via un aperçu Vite et Chrome temporaires hors dépôt, avec API/lecteur entièrement simulés : deux chaînes dont une sans programme ; clics passé/futur vers la chaîne ; une seule résolution et même élément iframe après nouveau clic, changement de date et frontière de programme ; conservation des chaînes/lecteur après HTTP 503 ; activation au clavier de la chaîne sans guide ; affichage FR/EN ; 390 px sans débordement horizontal et programmes en colonne ; fenêtres locales de 23/25 heures aux changements d'heure de Luxembourg ; réponse tardive du 9 décembre ignorée après sélection du 10 ; cible événementielle hors liste lisible malgré une liste en échec ; changement de profil supprimant lecteur et sélection. Aucune erreur JavaScript de page observée. Ces contrôles ne prouvent ni une lecture vidéo fournisseur ni le transport natif Tauri ; ces validations restent au lot 7.

1. Ajouter les composants de guide et de ligne de chaîne décrits en section 6, avec props et événements typés.
2. Remplacer la collection de cartes dans `LiveEntryDetails.vue` par le guide sans refonte des autres vues.
3. Ajouter sélection de date, retour à maintenant, horaires, titres, imagettes et indication du programme actuel.
4. Raccorder le clic sur une émission à la cible de sa chaîne ; conserver un bouton de lecture lorsqu'aucun programme n'est disponible.
5. Mettre à jour les textes FR/EN, l'affichage mobile et la navigation clavier. Lors du changement de programme, rafraîchir les métadonnées sans redémarrer le flux.

Livrable : guide utilisable avec et sans programmes. Critère de sortie : le comportement du clic et le fuseau sont explicites, la lecture actuelle et les liens restaurés fonctionnent.

### Lot 7 — Valider et documenter la livraison

1. Exécuter les vérifications de la section 9 et corriger les régressions dans le périmètre.
2. Mettre à jour les spécifications Stream FR/EN, les README concernés et, si ses primitives changent, les spécifications Scrapyfy FR/EN.
3. Documenter les limites réellement constatées par fournisseur et les éventuels travaux encore ouverts.
4. Actualiser ce suivi, `docs/TODO.md` et le changelog dans les modules concernés ; ne marquer terminés que les éléments effectivement livrés.

Livrable : changement complet, vérifié et documenté. L'utilisateur a validé le contrat et le plan : la confirmation préalable prévue par le `AGENTS.md` racine est acquise pour ce périmètre. La présente mise à jour consigne cette validation ; elle ne constitue pas une implémentation.

## 9. Validation prévue pour l'implémentation

Ne pas créer de nouveaux tests sans demande explicite. Adapter les scénarios, fixtures et aides de vérification existants lorsqu'ils sont affectés.

- Exécuter `cargo check -p arachnea-stream` depuis `server/`, ainsi que les tests existants pertinents de Stream et, s'il est modifié, Scrapyfy.
- Exécuter les vérifications de sources existantes sur chaque source concernée ; les accès distants sont des validations manuelles dépendantes des droits et de la disponibilité des fournisseurs. Ne pas considérer leur réussite comme acquise.
- Exécuter `npm run type-check`, `npm run build-only` et `npm run lint:css` dans `front/public-app` pour les changements frontend.
- Vérifier REST et Tauri, restauration d'une route live, accès à un événement hors liste, lecture après clic et changement rapide de chaîne/date.
- Vérifier chaîne sans guide, grille vide, 403, erreur partielle d'une source et conservation des chaînes des autres sources.
- Vérifier la sérialisation `programs: []`, les timestamps numériques en secondes, la migration des métadonnées vers les émissions et l'invalidation du cache lorsque seul le programme change.
- Vérifier pagination mewatch, correspondance des identifiants, émission traversant minuit, UTC/Singapour/Europe, changement d'heure et fin inconnue.
- Vérifier clavier, mobile, nettoyage des requêtes/timers et absence de redémarrage du lecteur au changement d'émission.

Cette étape d'analyse n'a exécuté aucun test de code : seuls la lecture du dépôt, l'inspection des pages/scripts et l'appel public mewatch décrits ci-dessus ont été réalisés.

## 10. Décisions validées et vérifications restantes

L'utilisateur a validé le contrat et le plan d'implémentation de la section 8 :

- Tableau `programs[]` rattaché à chaque chaîne, contenant les métadonnées des émissions.
- Champs `start` / `end` exprimés en timestamps Unix en secondes.
- Fenêtre temporelle optionnelle dans `list_lives`.
- Journée affichée dans le fuseau utilisateur.
- Lecture du direct actuel de la chaîne au clic sur une émission.
- Couverture partielle acceptée selon le fournisseur.
- Maintien de l'affichage et de la lecture des chaînes sans programme, avec `programs: []`.

Les conclusions du lot 2 sont consignées dans le [rapport de qualification](live-tv-guide-qualification.md) : les limites d'accès et de couverture y sont explicites, notamment la lecture mewatch non validée. Aucune clarification fonctionnelle bloquante ne reste nécessaire pour le lot 3. Les vérifications techniques à mener pendant l'implémentation portent notamment sur l'accès au guide RTLplay, la couverture journalière complète de TF1 et la propagation des erreurs de guide sans perte des chaînes (vérifiée au lot 3). Ces vérifications ne bloquent pas le démarrage du plan et ne garantissent pas une grille complète chez tous les fournisseurs. Un changement de périmètre ou de contrat qui en découlerait devra être présenté à l'utilisateur avant sa mise en œuvre.
