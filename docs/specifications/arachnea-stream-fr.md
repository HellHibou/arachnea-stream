# Spécification du format YAML arachnea-stream

Déclarer `service_types: [arachnea-stream]` à la racine du YAML.
L’inventaire `services/services.json` importe les manifestes de groupes existants ;
les types explicites déterminent l’inscription indépendamment du répertoire.
Un ancien YAML sans ce champ hérite du groupe de la branche configurée. Les règles
de découverte, d’identité et de services multitypes figurent dans la
[spécification commune](arachnea-scrapyfy-fr.md#16-inscription-des-services-servicesjson).

## 1. Aperçu

Une collection arachnea-stream déclare une source de streaming (plateforme
légale ou catalogue alternatif). Chaque source définit des requêtes nommées qui
produisent des données catalogues structurées — pages d'accueil, catégories,
recherche, détails d'entrée, épisodes, directs.

Ces requêtes produisent les données de catalogue et de lecteurs exposées par le
backend. Le YAML doit mettre en forme la réponse selon les structures décrites
ci-dessous.

Ce document ne décrit que les champs et conventions propres au format stream.
La structure générale d'un fichier YAML (`id`, `constants`, `parameters`, `http`, `queries`,
`entries`, `actions`, `shared`, etc.) est documentée dans
[la spécification YAML commune](arachnea-scrapyfy-fr.md).

---

## 2. Structure de la collection

Les fichiers YAML sont organisés en sous-dossiers thématiques :

```
services/arachnea-stream/
├── services.json                 # Inscription et activation des sources
├── legal-stream/                 # Plateformes légales
│   └── example-source.yaml
└── dark-stream/                  # Catalogues alternatifs
    └── example-catalogue.yaml
```

### 2.1 Constantes, paramètres et configuration HTTP

Chaque source définit ses propres paramètres (`base_url`, clés d'API,
identifiants de chaîne, limites de pagination). Utiliser le mode HTTP `direct`
pour les requêtes directes ou `auto` pour la gestion automatique des challenges.

```yaml
http:
  mode: direct
  user_agent_profile: firefox
```

---

## 3. Requêtes standard


Chaque source peut implémenter tout ou partie des requêtes suivantes :

| Nom de requête | Type | Description |
|---|---|---|
| `service_stream_metadata` | `static` | Métadonnées du service (nom, logo, thèmes) |
| `load_home` | `json` / `html` | Page d'accueil (catégories, sections, bannières) |
| `get_category` | `json` / `html` | Contenu filtré par chaîne/catégorie |
| `get_section` | `json` / `html` | Section paginée (liste d'entrées) |
| `get_banners` | `json` / `html` | Données de bannières promotionnelles chargées depuis un lien de l'accueil |
| `search` | `json` / `html` | Recherche avec filtres |
| `get_entry` | `json` / `html` | Détail d'une entrée (programme) |
| `get_recommendations` | `json` / `html` | Recommandations différées d'une entrée (voir 5.7.2) |
| `get_season` | `json` / `html` | Épisodes d'une saison |
| `get_players` | `json` / `html` | Liste différée de lecteurs |
| `resolve_stream` | `json` / `html` / `text` | Extraction facultative propre à la source, choisie via `scraper-query` |
| `list_lives` | `json` / `html` | Liste des chaînes en direct |
| `get_live` | `json` / `html` | Détail d'un direct (joueur) |

Les commandes qui produisent un ETag global participent à la validation
conditionnelle sur les deux transports. REST les renvoie avec
`Cache-Control: private, no-cache` et `Vary: Cookie` : le cache privé du
navigateur conserve la réponse, renvoie `If-None-Match` au chargement suivant
et résout un `304 Not Modified` avec le corps mis en cache sans impliquer
l'application. Les réponses sans validateur restent en `no-store`. L'IPC Tauri
n'a pas de cache HTTP : le client natif envoie le validateur dans le champ
réservé `arachneaEtag` du payload d'invoke et reçoit une réponse conditionnelle
sous `__arachnea_conditional_reply` avec `etag`, `not_modified` et `value`. Les
commandes sans validateur conservent leur payload brut.

---

## 4. Types de médias

Les sources déclarent leurs types de médias via une section `shared` avec un
alias YAML :

```yaml
shared:
  media_types_ma_source: &media_types_ma_source
    - collection
    - video/movie
    - video/show/serie
    - video/show/anime
    - video/show/documentary
    - video/show/sport
    - video/show/other
    - video/news
    - video/live
    - images/manga
    - images/webtoon
```

Hiérarchie des types :

| Type | Description |
|---|---|
| `collection` | Collection / catégorie |
| `video/movie` | Film |
| `video/show/serie` | Série TV |
| `video/show/anime` | Animé / dessin animé |
| `video/show/documentary` | Documentaire |
| `video/show/sport` | Sport |
| `video/show/kids` | Jeunesse / enfant |
| `video/show/other` | Autre type d'émission |
| `video/news` | Information / magazine |
| `video/live` | Direct TV |
| `video/other` | Vidéo non classée |
| `images/manga` | Manga / scan |
| `images/webtoon` | Webtoon |

`media_types` sur une requête déclare ses capacités de sélection/filtrage backend ;
il est distinct du `media-type` de sortie qui route chaque carte. Déclarer
`collection` pour les requêtes qui retournent des collections.

---

## 5. Structure des données de sortie

### 5.1 Métadonnées du service — `service_stream_metadata`

Requête statique. Chaque source retourne exactement une ligne.

```yaml
- name: service_stream_metadata
  scraper_type: static
  entries:
    - name: id
      type: string
      value: "{service_id}"
    - name: title
      type: string
      value: "{service_title}"
    - name: logo
      type: string
      value: "{service_logo}"
    - name: description
      type: object
      value: "{service_description}"
    - name: metadata
      type: object
      value: "{service_metadata}"
    - name: search_themes
      type: string[]
      value:
        - "Action"
        - "Comedy"
        - "Drama"
```

| Champ | Type | Obligatoire | Description |
|---|---|---|---|
| `id` | `string` | oui | Identifiant unique de la source (ex. `example-source`) |
| `title` | `string` | oui | Nom affiché (ex. Source exemple) |
| `logo` | `string` | oui | URL du logo |
| `description` | `object` | oui | Description multilingue (ex: `{ fr: "…", en: "…" }`) |
| `metadata` | `object` | non | Tags déclarés à la racine du YAML, ou `{}` |
| `category_url_patterns` | `string[]` | non | Expressions régulières JavaScript qui doivent correspondre à l’URL publique entière pour retrouver directement une catégorie épinglée ou son contenu |
| `search_themes` | `string[]` | non | Liste des thèmes disponibles pour filtrer la recherche |
| `themes` | `string[]` | non | Variante de `search_themes` |

La commande publique `get_service` ajoute `supported_queries: string[]` à chaque
ligne, trié depuis le registre catalogue chargé et joint par l’identifiant exact
`id`/nom de collection. Seules les opérations Stream sont exposées :
`service_stream_metadata`, `load_home`, `get_category`, `get_section`, `get_banners`,
`search`, `get_entry`, `get_recommendations`, `get_season`, `get_episode`, `get_players`,
`resolve_stream`, `list_lives` et `get_live`. La reconnaissance d’hébergeur
(`can_resolve_url`, `can_resolve_html`) et les requêtes internes restent privées.
Ce champ n’est pas maintenu manuellement en YAML. Une source multitype fournit une
seule ligne catalogue lorsque son rôle Stream est actif, et aucune si seul son rôle
hébergeur est actif. Les recherches restent aussi dans le groupe Stream. Un
identifiant de métadonnées sans correspondance reçoit une liste vide ; le
sélecteur des homes sources liste uniquement les services annonçant `load_home`.
Ni la découverte ni le filtre ne réactivent une source désactivée/non chargée.

Quand l’URL correspond et que la source annonce `get_category`, l’accueil
personnalisé utilise l’identifiant de la source et `query_url` pour retrouver la
catégorie. Le contenu et les bannières passent par `get_category`. Une section
épinglée reste sélectionnée par son identifiant stable. Déclarer uniquement des
URL publiques stables que `get_category` accepte sans paramètre supplémentaire.
En l’absence de correspondance, la recherche suit le chemin depuis `load_home`.

---

### 5.2 Page d'accueil — `load_home`

La commande publique REST/Tauri accepte `sources: string[]` optionnel : des
identifiants exacts de collections backend, pas des titres ou des descripteurs
de catégories.

- `{}` conserve le comportement toutes sources chargées.
- `{"sources":[]}` retourne `{"data":[],"errors":[]}` sans fournisseur ni ETag.
- `{"sources":["example-source","example-catalogue"]}` exécute uniquement ces sources ; la
  sélection est triée et les doublons sont supprimés.
- `null`, les types JSON incorrects et les identifiants vides/blancs sont rejetés
  à la désérialisation. Aucun identifiant n'est corrigé ou tronqué implicitement.
- Les sources inconnues, désactivées/non chargées ou sans `load_home` produisent
  des erreurs contextuelles dans `errors`, sans repli toutes sources. Une
  sélection mixte conserve les résultats valides. Aucun ETag n'est publié sur
  une réponse explicitement filtrée contenant des erreurs ; les requêtes sans
  filtre conservent leur comportement de cache existant.

REST : `GET /api/load_home?sources=%5B%22example-source%22%5D` (tableau encodé en JSON).
Tauri : `invoke('load_home', { sources: ['example-source'] })`. L'omission et le tableau
vide sont distincts. L'enveloppe et la provenance restent inchangées ; les
`sources` de `get_category` conservent leur signification de descripteurs.

Le frontend public utilise `/sources` pour une vue d'ensemble des sources
annonçant `load_home` et expose `/source/:sourceId` pour les accueils de source
isolés. Le lien de navigation `Accueil` ouvre toujours `/sources`, tandis que
`/` résout l'accueil par défaut du profil. Il découvre les métadonnées sans
précharger chaque accueil de fournisseur.
Les signets sont filtrés par source ; les préférences de sections sont écrites
sous `source:<identifiant-source-encodé>:<clé-héritée>` dans le magasin IndexedDB
existant, avec les styles hérités comme repli de lecture uniquement. Aucun
signet ni préférence globale n'est migré ou réinitialisé.

`load_home` est la requête légère de découverte de la page. Quand l'API amont
propose des endpoints séparés pour les bannières, le contenu d'une catégorie ou
les éléments d'une section, elle doit retourner leurs liens au lieu de charger
et d'intégrer tout leur contenu immédiatement. Le frontend appelle ensuite
`get_banners`, `get_category` ou `get_section` à la demande.

**Ne pas utiliser des `sub_queries` YAML dans `load_home` pour enrichir chaque
bannière, catégorie ou section lorsqu'une de ces requêtes stream standard peut
charger le même payload.** Ce modèle transforme une requête d'accueil en N+1
requêtes, augmente la charge du cache et du fournisseur, et retarde le premier
affichage. Les `sub_queries` restent réservées aux cas où aucune requête stream
dédiée ne peut représenter le contrat de suivi.

Structure produite par chaque source :

```yaml
- name: load_home
  scraper_type: json
  entries:
    - name: categories        # Filtres par chaîne
      type: object[]
      entries:
        - name: key
          type: string
        - name: label
          type: string
        - name: link
          type: string
        - name: request > query_url
          type: string

    - name: sections          # Rails de contenu
      type: object[]
      entries:
        - name: label
          type: string
        - name: link
          type: string
        - name: entries       # Cartes de fiches/catégories/directs
          type: object[]
          entries: [ … ]
        - name: subsections   # Rails sélectionnables optionnels
          type: object[]
          entries:
            - name: key
              type: string
            - name: label
              type: string
            - name: entries   # Cartes de fiches/catégories/directs propres à la sous-section
              type: object[]
              entries: [ … ]

    - name: banners           # Bannières promotionnelles
      type: object[]
      entries:
        - name: key
          type: string
        - name: title
          type: string
        - name: description
          type: string
        - name: image
          type: string
        - name: logo
          type: string
        - name: link
          type: string
        - name: web-link
          type: string
```

#### Catégorie

| Champ | Type | Description |
|---|---|---|
| `key` | `string` | Identifiant de la catégorie (ex: `news`, `sports`, `all`) |
| `label` | `string` | Nom affiché (ex: « Actualités », « Sports », « Tout le catalogue ») |
| `link` | `string` | URL ou chemin pour les appels suivants |
| `description` | `string` | Description optionnelle |
| `request > query_url` | `string` | URL de l'API pour `get_category` |
| `request > channel` | `string` | Identifiant de chaîne pour les paramètres |
| `request > channel_label` | `string` | Nom de chaîne |
| `request > page_size` | `number` | Taille de page |
| `request > source` | `string` | Identifiant de source pour `get_category` |

Pour une catégorie chargée paresseusement, `request > query_url` est l'endpoint
de catégorie consommé par `get_category`. `request > name` (ou
`request > source`) doit identifier la source propriétaire de cet endpoint.

Chaque élément de `get_category.data` peut fournir un objet `channel` au même
niveau que `banners`, `categories` et `sections`. Il reprend les champs `name`
et `logo` de `get_entry`. `name` identifie la chaîne et `logo` est une URL
d’image facultative. Le client lit la chaîne après avoir chargé la réponse de
la route courante. La barre de titre affiche la chaîne si toutes les lignes
s’accordent sur son identité. En l’absence de chaîne, elle affiche l’identité
du service lorsqu’il est unique. Le nom de la chaîne reste visible si son logo
est absent ou échoue au chargement. Les URL de catégorie contiennent le libellé,
les requêtes des sources et les chemins d’origine facultatifs.

#### Section

| Champ | Type | Description |
|---|---|---|
| `label` | `string` | Titre du rail (ex: « Derniers ajouts », « Tendances ») |
| `key` | `string` | Identité persistante du rail, à portée source et indépendante du titre |
| `entries` | `object[]` | Cartes de fiches, catégories ou directs (voir section suivante) |
| `link` | `string` | URL pour `get_section` (pagination) |
| `next_url` | `string` | URL facultative pour la page suivante, utilisée après les éléments immédiats |
| `subsections` | `object[]` | Rails optionnels sélectionnables sous la section parente |

Pour une section chargée paresseusement, émettre `link` même si `entries` est
initialement absent ou vide. `get_section` reçoit ce lien et le numéro de page
un basé demandé. Ne pas précharger les entrées de chaque section dans
`load_home` au moyen d'une `sub_query`.

Les nouveaux mappings d'identité utilisent `key: rail:<provider-id>` en JSON
comme en HTML. Utiliser l'identifiant du rail/conteneur fournisseur, jamais
celui d'un média, le titre, l'index ou un identifiant de slider aléatoire.
Un unique rail fixe de catégorie peut utiliser `rail:category-content`, dans
la portée de son bloc de catégorie. Les clés déjà publiées restent inchangées
pour préserver les références. La portée source vient de la ligne parente.
Conserver le secours par descripteur lorsqu'il existe pour les rails sans
identifiant de conteneur persistant. Les références par titre sont fragiles.
Un identifiant fournisseur peut changer si le rail est remplacé : une référence
manquante doit être réparée, jamais rapprochée d'un titre similaire.

Une sous-section contient un `key` stable, un `label`, des `entries` et peut
porter les mêmes champs de pagination que la section (`link`, `next_url`, `current_page`,
`have_more`). Les entrées de sous-sections distinctes ne sont jamais aplaties ni
fusionnées entre elles : lors de l'agrégation multi-source, elles sont fusionnées
par `key` sous leur section parente. Le frontend affiche un seul rail actif à la
fois, dont le titre combine le libellé de la section et celui de la sous-section.

#### Collection de bannières

`load_home` et `get_category` peuvent retourner la même collection de bannières.

| Chemin de sortie YAML | Type | Description |
|---|---|---|
| `banners > entries` | `object[]` | Entrées fournies directement. Un tableau `banners` fournit aussi des entrées directes. |
| `banners > link` | `string` | Lien différé transmis à `get_banners`. Il peut accompagner des entrées directes. Utiliser `get_banners` pour charger les données différées après la requête initiale. |
| `banners > source` | `string` | ID de la source de la collection. Par défaut, il provient de la ligne parente. Il sert à la requête différée et les entrées en héritent. |

Les bannières de catégorie intégrées ou différées utilisent `channel.logo` de
la ligne dans l’emplacement du logo du fournisseur. Le logo du service sert
de repli si celui de la chaîne est absent ou échoue au chargement.

#### Entrée de bannière

| Chemin de sortie YAML | Type | Description |
|---|---|---|
| `key`, `id` | `string` | Identifiant stable facultatif. `id` est prioritaire sur `key`. |
| `source` | `string` | ID de source facultatif prioritaire sur celui de la collection. Les anciennes entrées peuvent fournir `source > name`. |
| `title`, `subtitle`, `description` | `string` | Titre principal, texte secondaire et description. |
| `image` | `string` | Visuel affiché derrière le contenu de la bannière, y compris pendant la lecture. Alias `image_url` et `imageUrl`. |
| `logo` | `string` | Logo facultatif du contenu mis en avant, affiché séparément du logo de la collection. |
| `media-type`, `request` | `string` ou `string[]`, `object` | Respecter le contrat de navigation des MediaItem de la section 5.3. Les catégories utilisent `request > query_url` et les directs utilisent `request > channel`. |
| `link` | `string` | URL interne de la fiche. Le client accepte aussi `entry_url` et `entryUrl`. |
| `web-link` | `string` | URL publique. Le client accepte aussi `web_url` et `webUrl`. |
| `video-kind` | `object` | Descripteur de lecture facultatif. Dans une définition de requête, utiliser des entrées imbriquées ou un chemin comme `name: video-kind > kind`. |
| `video-kind > kind` | `string` | `video` limite la lecture à la bannière. `trailer` permet aussi la lecture en arrière-plan de la page si l’option correspondante est activée. |
| `video-kind > url` | `string` | URL de lecture directe facultative. Le client accepte aussi les alias `video_url`, `videoUrl` et `video` à la racine de l’entrée. |
| `video-kind > image` | `string` | Affiche facultative de la zone du lecteur. Elle peut s’afficher pendant la résolution, avant la lecture native, au chargement d’un lecteur intégré et pendant sa mise en pause. |
| `players` | `object[]` | Lecture facultative via un résolveur. Le premier lecteur fournissant `resolver > kind` et `resolver > target_id` non vides fournit le descripteur. |
| `players > resolver > kind`, `players > resolver > target_id` | `string` | ID du résolveur enregistré et cible à résoudre. |
| `players > resolver > source` | `string` | ID de collection facultatif pour un résolveur propre à une source. |
| `players > resolver > proxy > countries` | `string[]` | Pays facultatifs pour la résolution (voir section 5.10). |
| `players > resolver > proxy > rewrite_manifest_urls` | `string` ou `boolean` | Option de réécriture des URL HLS absolues (voir section 5.10). |

La navigation des bannières utilise le même registre de types que les cartes
des sections. Les bannières vidéo exposent explicitement `media-type: video`
(ou un sous-type vidéo existant) et un `link` vers une entrée ; les bannières de
catégorie exposent `media-type: collection` et `request > query_url`, en
conservant le type de page du fournisseur. Le `web-link` public ne remplace pas
la requête de catégorie. Les anciennes bannières sans type conservent la
navigation vers une entrée. Lorsqu’une action distante peut viser un catalogue
ou une vidéo, classer sa destination depuis les éléments de réponse et émettre
la requête normalisée ou le lien d’entrée correspondant. Séparer le `web-link`
public des descripteurs de requête API. Donner à chaque grille extraite un titre
de section utilisable pour éviter son retrait par le filtre des sections sans titre.

Une URL directe utilisable est prioritaire sur `players`. Avec un résolveur, le
frontend appelle `get_stream` à la demande. Les anciennes réponses peuvent
fournir `video-kind` sous forme de chaîne. La valeur de repli générale est
`trailer` si le type est absent ou inconnu. Renseigner explicitement le type
dans les nouvelles bannières. Le visuel d’une vidéo intégrale reste utilisable
comme image d’arrière-plan.

Une bannière s’affiche si elle fournit un titre, un visuel, un logo, une URL
vidéo, une affiche ou un résolveur utilisable. Le bouton de navigation apparaît
lorsque les champs définissent une route valide. Une bannière de chaîne peut
utiliser le nom de la chaîne comme titre et ajouter le nom de la vidéo mise en
avant comme sous-titre, son aperçu comme affiche et l’URL de sa fiche comme cible.
Une bannière de direct peut employer les mêmes champs et une cible de direct.
Le YAML sélectionne la vidéo à lire et peut prévoir un enregistrement comme repli
lorsque le direct est indisponible.

Exemple de résultat émis par `get_category`.

```yaml
channel:
  name: "Example Studio"
  logo: "https://images.example.org/studio.png"
banners:
  entries:
    - key: studio-feature
      title: "Example Studio"
      subtitle: "Behind the scenes"
      image: "https://images.example.org/studio-cover.jpg"
      media-type: video
      link: "https://example.org/videos/42"
      video-kind:
        kind: video
        image: "https://images.example.org/videos/42-poster.jpg"
        url: "https://media.example.org/videos/42.mp4"
```

---

### 5.3 Objet MediaItem (entrée catalogue)

Présentation utilisée dans les rails d'accueil/catégorie, sous-sections,
recherches, recommandations, bannières et listes de directs. Le `media-type` de
chaque carte choisit sa page via le registre frontend unique
`front/public-app/src/services/mediaRouting.ts` :

| Type | Route | Opération backend |
|---|---|---|
| `collection` | `category` | `get_category` |
| `video/live` | `entry-details` | `get_entry` |
| `video` ou `video/*` | `entry-details` | `get_entry` |
| `audio` / `audio/*`, `images` / `images/*` | `entry-details` | `get_entry` (compatibilité temporaire) |

Les contenus audio et images ne disposent pas encore de vues dédiées ; ce mapping
ne fournit pas leur prise en charge complète. Les identifiants sont nettoyés,
convertis en minuscules et dédupliqués. `video/live` utilise la fiche vidéo
ordinaire. Les familles respectent la frontière `/`. Plusieurs types résolus vers le
même gestionnaire sont acceptés ; les combinaisons incompatibles comme
`collection` et `video/movie`, les types explicites inconnus et les valeurs non
textuelles rendent la carte non ouvrable, avec un diagnostic de normalisation
pour les types inconnus ou contradictoires. Un type absent/null/vide préserve la
fiche historique, notamment pour les anciens signets. Une cible de collection ou
de direct incomplète ne se replie jamais vers `get_entry`.

Une collection fournit `title`, une source émise ou héritée et `request.query_url`.
Les autres paramètres textuels de `request` sont conservés ; `request.name` ou
`request.source` peuvent remplacer la source héritée. `link` ne remplace pas ce
descripteur. Les collections normalisées conservent leurs types bruts et requêtes,
vident les métadonnées exclusivement média et n'ont aucune URL de fiche. Leur
présentation garde l'effet de vignettes empilées. La déduplication utilise
l'opération et les descripteurs complets de source. La bande des catégories
utilise le même registre.

Les vidéos live de `load_home`, `get_category`, `get_section`, des recherches,
recommandations et bannières fournissent un `link` accepté par `get_entry`, comme
les autres vidéos. `request.channel` ne sélectionne pas la vue dédiée aux directs.

L'entrée « Directs » continue de charger `list_lives`. Seules cette liste et les
routes live restaurées créent des cibles explicites pour `get_live`, à partir
d'une source et de `request.channel` ou du `link` opaque historique. Ces cibles
conservent un descripteur live et leur lien opaque interne ; la déduplication
utilise la source et l'identifiant live. Les libellés de durée et de prix sont
vidés dans cette vue dédiée. Les routes live restaurées appellent immédiatement
`get_live`, indépendamment du chargement ou de la disponibilité de `list_lives`.
Les champs facultatifs de titre, image, description et URL publique restent dans
la route live v1 ; les anciens liens source/channel restent valides. Une réponse
tardive de liste, sélection ou résolution ne remplace pas une cible plus récente.

Les vrais liens et les sélections utilisent le même constructeur de route, y
compris les recherches, recommandations et bannières. Les rails différés/paginés,
sous-sections fusionnées et accueils personnalisés conservent types et cibles.
Les descripteurs de rails choisissent toujours `get_section` ; aucun champ de type
de carte ou section supplémentaire n'est utilisé. Les versions de routes et
références sauvegardées ne nécessitent aucune migration. Les futures familles
prises en charge enregistreront leur destination et présentation dans ce registre.

```yaml
entries:
  - media-type: collection
    source: example-source
    title: "Exemple de catégorie"
    request:
      query_url: "https://example.org/category/1"
  - media-type: video/movie
    source: example-source
    title: "Exemple de film"
    link: "https://example.org/movie/1"
  - media-type: video/live
    source: example-source
    title: "Exemple de direct"
    link: "https://example.org/live/event-1"
```

| Champ YAML | Type YAML | Obligatoire | Description |
|---|---|---|---|
| `source` | `string` | oui pour une carte ouvrable | Identifiant de la source. Il doit être émis par le YAML sur chaque `MediaItem`, ou sur son enveloppe de résultat afin que le frontend puisse l'hériter. Il n'est pas injecté automatiquement pour toutes les formes de réponse. |
| `title` | `string` | oui | Titre principal |
| `title/alt` | `string` | non | Titre alternatif |
| `link` | `string` | pour les fiches | URL interne pour `get_entry` |
| `request` | `object` | pour les catégories | Paramètres textuels de cible : `query_url` pour une catégorie ; `channel` peut identifier un direct dans `list_lives` |
| `web-link` | `string` | non | URL publique du contenu |
| `description` | `string` | non | Synopsis / description |
| `media-type` | `string` ou `string[]` | pour la navigation typée | Type de routage (ex : `collection`, `video/live`) et sous-type média (ex: `video/show/serie`). Les formes personnalisées `video/other/<libellé>` et `video/show/other/<libellé>` affichent directement leur libellé dans le frontend. |
| `duration` | `number` ou `string` numérique | non | Durée formatée |
| `release-date` | `string` | non | Date de publication (`YYYY-MM-DD`) |
| `expire` | `string` | non | Date d'expiration |
| `year` | `number` | non | Année de production ou copyright |
| `theme` | `string[]` | non | Genres / thèmes |
| `lang` | `string[]` | non | Langues disponibles |
| `audio` | `string[]` | non | Variante de `lang` |
| `language` | `string[]` | non | Variante de `lang` |
| `label` | `string` | non | Étiquette de substitution (fallback titre) |
| `rating` | `number` | non | Note / score |
| `price` | `string` | non | `free`, `premium` ou `<montant> <DEVISE>`, par exemple `2.99 EUR` ; les formats inconnus sont ignorés |
| `episode > label` | `string` | non | Étiquette d'épisode sur les cartes |
| `season` | `string` | non | Saison |
| `tags` | `string[]` | non | Tags |
| `key` | `string` | non | Identifiant pour les lives |
| `img/poster > link` | `string` ou `string[]` | non | URL(s) du poster |
| `img/portrait > link` | `string` | non | URL portrait |
| `img/landscape > link` | `string` | non | URL paysage |
| `img/preview > link` | `string` | non | URL d'aperçu |
| `img > link` | `string` | non | Image générique de repli |
| `img/logo > link` | `string` | non | URL du logo |

> **Note** : `execute_query_async` peut injecter `source` lorsque le champ
> `ScraperAggregationOptions::source_field_name` vaut `Some("source")`. Les requêtes qui ne demandent pas
> cette injection, notamment `search`, doivent extraire `source` dans le YAML
> sur la ligne de résultat ou sur chaque `MediaItem` afin de conserver une carte
> ouvrable.

---

### 5.4 Page catégorie — `get_category`

Reprend la structure de `load_home` (catégories + sections). Les sections
contiennent des `entries` (cartes de fiches/catégories/directs) et des métadonnées de pagination :

```yaml
- name: get_category
  entries:
    - name: categories   # Mêmes catégories que load_home
    - name: sections     # Rails paginés
      entries:
        - name: label
        - name: link
        - name: current_page
        - name: total_pages
        - name: page_size
        - name: total
        - name: entries   # Cartes de fiches/catégories/directs
    post_process:
      - type: compute_items_field
      - type: derive_pagination
```

`get_category` est le pendant chargé à la demande d'une catégorie émise par
`load_home`. Elle reçoit le descripteur de catégorie via les champs `request`,
dont `request > query_url`, et doit charger elle-même le payload de catégorie.
Ne pas précharger chaque catégorie dans `load_home` par des `sub_queries`.

Une source peut découvrir les chaînes et rubriques depuis son menu distant.
Associer chaque destination à la catégorie ou au direct correspondant, conserver
les visuels de chaîne disponibles et différer le contenu paginé vers la requête
appropriée.

---

### 5.5 Section paginée — `get_section`

Retourne des cartes de fiches, catégories ou directs avec pagination. C'est le pendant chargé à la
demande d'une section émise par `load_home` : le backend reçoit le `link` de la
section et la valeur `page` un basée demandée.

| Champ YAML | Type | Description |
|---|---|---|
| `current_page` | `number` | Page courante |
| `have_more` | `boolean` | Indique si plus de pages existent |
| `next_url` | `string` | URL facultative transmise à `get_section` pour la page suivante ; le `link` initial reste stable |
| `total_pages` | `number` | Nombre total de pages (consommé par `derive_pagination`) |
| `page_size` | `number` | Taille de page |
| `infer_have_more_from_full_page` | `boolean` | Inférer `have_more` depuis une page pleine |
| `entries` | `object[]` | Cartes typées de fiches ou catégories |

La pagination est généralement calculée via le post-processeur
`derive_pagination` :

```yaml
post_process:
  - type: derive_pagination
    total_pages_field: total_pages
    page_size_field: page_size
    remove_fields:
      - total_pages
      - page_size
```

### 5.5.1 Bannières promotionnelles — `get_banners`

Retourne un tableau `banners` d’entrées de bannière (voir section 5.2) pour le
`banners > link` émis par `load_home` ou `get_category`. Le backend expose ce
lien au YAML sous les paramètres `{query_url}` et `{link}`.

```yaml
- name: get_banners
  scraper_type: json
  base_url: "{base_url}"
  query_url: "{query_url}"
  row_pointer: /
  entries:
    - name: banners
      type: object[]
      pointer: /items/*
      select: all
      entries:
        - name: key
          type: string
          pointer: /id
        - name: title
          type: string
          pointer: /title
        - name: image
          type: string
          pointer: /image
```

Utiliser `get_banners` plutôt qu'une `sub_query` de `load_home` dès que les
données de bannières ont leur propre endpoint ou sont coûteuses à assembler.
Cela accélère le chargement initial de l'accueil et permet aux bannières de
profiter de leur propre durée de cache client.

---

### 5.6 Recherche — `search`

Structure similaire à `get_section` :

| Champ YAML | Type | Description |
|---|---|---|
| `source` | `string` | Source (injectée) |
| `current_page` | `number` | Page courante |
| `total_pages` | `number` | Nombre total de pages |
| `have_more` | `boolean` | Indicateur de suite |
| `entries` | `object[]` | Objets MediaItem |

La requête de la commande accepte `query`, `page`, `mediaTypes`, `themes`,
`sourceParams` et `services` (également accepté comme `sources`). `services`
est une liste d'identifiants de sources ; une liste vide ou absente interroge
toutes les sources activées, ce qui correspond au choix « tous les services »
du frontend. Les identifiants inconnus, désactivés ou sans requête `search`
sont signalés comme erreurs d'exécution et exclus ; la commande renvoie un
résultat vide lorsqu'il ne reste aucun identifiant valide. Pour les pages
suivantes, la sélection est croisée avec les sources renvoyées par les
`sourceParams` de la page précédente.

Paramètres d'exécution disponibles :

| Paramètre | Description |
|---|---|
| `{search_query}` | Requête brute (encodée) |
| `{search_terms}` | Termes de recherche (alias) |
| `{search_query_json}` | Requête formatée pour JSON |
| `{media_types}` | Types de médias filtrés |
| `{media_type_filter}` | Filtre formaté pour URL |
| `{themes}` | Thèmes sélectionnés |
| `{themes_filter}` | Thèmes formatés pour URL |
| `{page}` | Numéro de page |
| `{page_index}` | `page - 1` |

Les mappings de paramètres (`query_param_mappings`) permettent de traduire
les types de médias et thèmes internes en paramètres d'URL :

```yaml
query_param_mappings:
  - target_param: media_type_filter
    source_param: media_types
    item_suffix: "&"
    values:
      video/show/anime: "type%5B%5D=Anime"
      images/manga: "type%5B%5D=Scans"
```

---

### 5.7 Détail d'une entrée — `get_entry`

Retourne un objet unique avec les métadonnées complètes d'un programme.

| Champ YAML | Type | Description |
|---|---|---|
| `title` | `string` | Titre |
| `title/alt` | `string` | Titre alternatif |
| `description` | `string` | Synopsis |
| `media-type` | `string[]` | Type de média |
| `link` | `string` | Lien API |
| `web-link` | `string` | Lien public |
| `channel` | `object` | Attribution de chaîne facultative (voir ci-dessous) |
| `channel > name` | `string` | Nom affiché de la chaîne |
| `channel > logo` | `string` | URL du logo autonome, facultative |
| `channel > request` | `object` | Paramètres de catégorie à transmettre à `get_category`, dont `query_url` |
| `video/trailer` | `string` | URL directe de bande-annonce ; les anciennes URL de page HTTP(S) sont adaptées au résolveur générique |
| `trailer > resolver` | `string` | Résolveur explicite, par exemple `stream-resolver` ; prioritaire sur `video/trailer` |
| `trailer > target` | `string` | Cible vidéo stable du résolveur, plutôt qu’une URL média éphémère |
| `year` | `number` | Année |
| `release-date` | `string` | Date de sortie |
| `expire` | `string` | Date d'expiration |
| `duration` | `number` ou `string` numérique | Durée |
| `count-season` | `number` | Nombre de saisons |
| `content-advisor` | `string` | Avertissement (ex: « Déconseillé aux -10 ans ») |
| `price` | `string` | Indication facultative : `free`, `premium` ou montant décimal et devise de trois lettres majuscules, par exemple `2.99 EUR` |
| `lang/audio` | `string[]` | Libellés des langues audio |
| `lang/subtitles` | `string[]` | Libellés de langues de sous-titres ; ce ne sont pas des URL de pistes |
| `language` | `string[]` | Langues |
| `subtitles` | `string[]` | Sous-titres |
| `theme` | `string[]` | Genres |
| `genre` | `string[]` | Genres (variante) |
| `director` | `string[]` | Réalisateurs |
| `casting` | `string[]` | Acteurs |
| `rating` | `number` | Note |
| `program-id` | `string` | Identifiant interne du programme |
| `seasons` | `object[]` | Saisons (voir 5.7.1) |
| `recommendations` | `object` | Recommandations éditoriales (voir 5.7.2, optionnel) |
| `players` | `object[]` | Lecteurs (voir 5.9) |
| `img/poster > link` | `string` | Poster |
| `img/portrait > link` | `string` | Portrait |
| `img/landscape > link` | `string` | Paysage |
| `img/logo > link` | `string` | Logo |
| `img/preview > link` | `string` | Aperçu |

`channel` est additif : les réponses qui ne l’exposent pas restent valides. Le
scraper omet l’attribution lorsqu’il ne peut pas identifier la chaîne ou construire
sa catégorie. Le client masque également le lien si le nom ou la destination est
inutilisable ; un logo absent ou en échec de chargement n’empêche pas l’affichage
du nom. Les paramètres de `channel > request` sont opaques et appartiennent au
fournisseur : le client ajoute l’identifiant de source de la fiche pour construire
le descripteur envoyé à `get_category`.

`duration` représente des secondes, y compris sous forme de chaîne numérique.
Utiliser `normalize_duration` pour les durées textuelles avant sérialisation.
`price` est une chaîne : point décimal, espace et devise en majuscules ; `2,99 €`
n'est pas le format canonique. `free` et l'absence de prix n'affichent aucun
avertissement d'accès. Les champs fournisseurs arbitraires (`morality`, `quality`,
`hoster-infos`, `server-index`) ne deviennent pas automatiquement des fonctionnalités
publiques du lecteur. Garder les champs temporaires locaux et les retirer après
post-traitement.

#### 5.7.1 Saison

| Champ YAML | Type | Description |
|---|---|---|
| `label` | `string` | Nom de la saison |
| `link` | `string` | URL pour `get_season` |
| `episodes` | `object[]` | Épisodes pré-chargés (optionnel) |

#### 5.7.2 Recommandations

`recommendations` est un objet section optionnel : une source qui ne fournit
aucune relation l'omet sans faire échouer `get_entry`. Son `label` est
facultatif et n'est jamais requis pour afficher les recommandations.

| Champ YAML | Type | Description |
|---|---|---|
| `entries` | `object[]` | Objets `MediaItem` immédiats |
| `link` | `string` | URL pour `get_recommendations` (données différées ou paginées) |
| `current_page` | `number` | Page déjà renvoyée (vaut normalement `1` pour une réponse immédiate) |
| `have_more` | `boolean` | Indique la disponibilité d'une page suivante via `get_recommendations` |
| `label` | `string` | Libellé de section facultatif |

Une source fournit soit les cartes déjà présentes dans la réponse de détail
(`recommendations > entries`), soit un `link` de recommandations. Dans ce
second cas, le frontend appelle `get_recommendations` avec le `source` courant,
ce `link` et la page un basée demandée (défaut `1`). La réponse reprend le
format de `get_section` (`entries`, `current_page`, `have_more`), sans
enveloppe de section additionnelle. `get_section` ne doit pas être réutilisé :
son contrat représente les rails génériques du catalogue. Ne pas charger des
recommandations externes au moyen d'une `sub_query` de `get_entry` et ne pas
inventer des recommandations depuis une recherche ou une catégorie : la relation
doit être explicitement fournie par la source.

Paramètres d'exécution disponibles pour `get_recommendations` :

| Paramètre | Description |
|---|---|
| `{query_url}` / `{link}` | URL de recommandations émise par `get_entry` |
| `{page}` | Numéro de page un basée demandée (défaut `1`) |
| `{page_index}` | `page - 1` |


Une source peut également fournir `recommendations.subsections`, un tableau
ordonné de sections de recommandations. Chaque sous-section porte une `key`
stable, un `label` facultatif et les mêmes champs `entries`, `link`,
`current_page` et `have_more`. Le frontend affiche un rail titré par
sous-section, charge son lien à l'affichage via `get_recommendations` et conserve
un chargement, une erreur et une pagination indépendants. Cet endpoint renvoie
le format de page existant pour la sous-section demandée. Les sources à liste
unique conservent leur format actuel.

Un onglet de recommandations déclaré par le fournisseur peut utiliser un flux de
catégorie lorsque sa page vidéo utilise explicitement ce flux pour cette relation.
BitChute le fait pour Related, For You et Recent Uploads. Recent Uploads trie chaque
lot par date de publication et conserve la catégorie initiale sur les pages suivantes.

---

### 5.8 Saison et épisodes — `get_season`

| Champ YAML | Type | Description |
|---|---|---|
| `current_page` | `number` | Page courante |
| `have_more` | `boolean` | Suite |
| `next_url` | `string` | URL de saison facultative pour demander la page suivante |
| `episodes` | `object[]` | Liste d'épisodes |

Lorsque `next_url` est présent, le client le transmet comme URL `season`
au prochain appel `get_season`, avec le numéro de page incrémenté. Le lien
initial reste l’identité de la saison. Sans `next_url`, le client réutilise
ce lien initial avec la page suivante. La pagination manuelle, la recherche
d’un favori et la navigation entre saisons suivent cette même règle.

Pour YouTube, une demande directe de la page 2 peut utiliser l’URL canonique
de la playlist. Le scraper récupère la page 1 pour obtenir le curseur, puis
renvoie les épisodes de la page 2. Transmettre le `next_url` dans `season`
permet de faire une seule requête à YouTube et reste nécessaire à partir de
la page 3. Si vous construisez la requête HTTP à la main, encodez `season`
pour que le fragment `#youtube_cursor=…` parvienne à l’API.

#### Épisode

| Champ YAML | Type | Description |
|---|---|---|
| `title` | `string` | Titre de l'épisode |
| `title/alt` | `string` | Titre alternatif |
| `description` | `string` | Synopsis |
| `duration` | `number` ou `string` numérique | Durée |
| `release-date` | `string` | Date de diffusion |
| `expire` | `string` | Date d'expiration |
| `link` | `string` | Lien de détail |
| `web-link` | `string` | Lien public |
| `season-name` | `string` | Nom de la saison associée |
| `episode-number` | `string` | Numéro de l'épisode |
| `season` | `string` | Saison |
| `players` | `object[]` | Lecteurs (voir 5.9) |
| `img/preview > link` | `string` | Aperçu |
| `img/poster > link` | `string` | Fallback aperçu |

### 5.8.1 Lecteurs différés — `get_players`

Commande dédiée au chargement différé des lecteurs d'un élément isolé
(typiquement un épisode) dont le payload d'origine ne déclare aucun `players`.
Le backend la lance avec l'URL média de l'élément.

| Champ YAML | Type | Description |
|---|---|---|
| `query_url` | `string` | URL média de l'élément, fournie par le backend |
| `link` | `string` | Alias de `query_url` |
| `players` | `object[]` | Lecteurs (voir 5.9) |

La requête produit le même `players` que `get_entry`. Lorsqu'une source
n'expose pas de lecteurs embarqués sur ses épisodes, elle doit déclarer
`get_players` : le frontend publie le `link` média de l'épisode comme collection
`players` et charge celle-ci via cette commande. Sans cette requête, l'API ne
renvoie aucun lecteur et la lecture reste indisponible pour ces éléments. Le
lien peut contenir un fragment utilisé uniquement par le scraper pour sélectionner
une table d'épisode côté client ; ce fragment n'est jamais envoyé à la source et
est exposé au YAML sous la forme `{url_fragment}`.

```yaml
- name: get_players
  scraper_type: json
  base_url: "{base_url}"
  query_url: "{query_url}"
  row_pointer: /
  entries:
    - name: players
      type: object[]
      pointer: /uuid
      select: all
      entries: *entries_player
```

---

### 5.9 Lecteur (`players[]`)

Structure utilisée dans `get_entry`, `get_season` et `get_live` pour
décrire les options de lecture.

| Champ YAML | Type | Description |
|---|---|---|
| `name` | `string` | Nom du lecteur |
| `lang` | `string` | Langue audio : code du catalogue de langues partagé (`fr`, `fr-CA`, `en`, `ja`, `ko`, `zh`, `ar`, …) ou `original` pour la version originale |
| `lang/subtitles` | `string[]` | Langues des sous-titres incrustés dans la vidéo de cette version, en codes de langue ; `null` ou absent si la version n’en a pas |
| `lang/subtitles/source` | `string` | Tag de provenance de `lang/subtitles` ; `embedded` signifie que les sous-titres font partie de l’image et ne peuvent être ni désactivés ni traduits |
| `streams` | `object[]` | Flux directs ; métadonnées communes au niveau du lecteur ; voir ci-dessous |
| `resolver` | `string` | Identifiant global du résolveur (format plat, ex: `stream-resolver`) |
| `target` | `string` | Cible pour le résolveur (URL ou identifiant) |
| `resolver > kind` | `string` | Type de résolveur (format objet legacy, ex: `example-video`) |
| `resolver > target_id` | `string` | Identifiant cible pour le résolveur (format objet legacy) |
| `resolver > stream > kind` | `string` | Type de flux (legacy, ex: `example-license-proxy`) |
| `subtitles` | `object[]` | Pistes externes WebVTT communes aux flux |

`lang` porte une langue audio et non un code de version propre à la source :
les codes `vostfr`, `vf` ou `va` sont convertis dans le YAML de chaque source.
`original` est une langue à part, jamais équivalente à la langue parlée de la
version originale (par exemple `ja`). Lorsque l’audio n’est pas français, les
versions portent généralement des sous-titres français incrustés dans la vidéo ;
ils sont déclarés dans `lang/subtitles` avec le tag `embedded`. Une version dont
l’audio est français (y compris `fr-CA`) ne déclare aucun sous-titre incrusté.
Les variantes régionales utilisent des codes BCP-47 comme `fr-CA` ; un code
inconnu est retourné tel quel. Les codes de version qui ne diffèrent que par une
variante, comme `vf1` et `vf2`, sont tous deux convertis en `fr` et ne se
distinguent plus que par le nom du lecteur.

Les sous-titres incrustés ne sont pas des pistes : ils ne doivent jamais être
ajoutés à `subtitles[]`, réservé aux pistes WebVTT téléchargeables avec un
`link`. Un sous-titre incrusté n’a aucune piste activable et ne peut donc être
ni désactivé ni traduit ; le front propose un sélecteur de version distinct.
Au niveau de l’entrée, `lang/audio` et `lang/subtitles` restent des libellés
d’affichage, et non des codes de lecteur, indépendants de ces champs du lecteur.

Un player fournit un tableau `streams` directement lisible ou un descripteur
`{ resolver, target }` à résoudre côté backend. Les hébergeurs distincts restent des
players séparés ; formats, qualités et langues interchangeables appartiennent à
`streams`. Les champs communs `storyboard_vtt_url`, `storyboard`, `storyboard_video`, `chapters`, `timeline_heatmap` et `subtitles`
sont voisins de `streams` sur le lecteur, ou à la racine des réponses `get_stream`
et `resolve_stream`. Aucune rétrocompatibilité du schéma vidéo : l’ancien objet
`stream`, `direct-link`, `stream_url` et `manifest_type` ne sont plus lus ni produits. Déployer serveur et
frontend ensemble.

Exemple avec résolveur générique (format plat) :

```yaml
- name: players
  type: object[]
  entries:
    - name: name
      type: string
      actions:
        - type: format_text
          argument: "Hébergeur externe"
    - name: resolver
      type: string
      actions:
        - type: format_text
          argument: "stream-resolver"
    - name: target
      type: string
      actions:
        - type: build_url
          base: "https://player.example/embed/{id}"
          fields:
            id: /video_id
```

Exemple avec résolveur enregistré (format objet legacy) :

```yaml
- name: players
  type: object[]
  entries:
    - name: name
      type: string
      actions:
        - type: format_text
          argument: "Example player"
    - name: resolver
      type: object
      entries:
        - name: kind
          type: string
          actions:
            - type: format_text
              argument: "example-video"
        - name: target_id
          type: string
          pointer: /id
```

### 5.9.1 Résolution de flux — `get_stream`

La commande backend `get_stream` reçoit `{ resolver, target }` et retourne
une réponse de type union exclusive :

| Champ | Type | Description |
|---|---|---|
| `streams` | `object[]` | Alternatives non vides, sans `id` |
| `streams > url` | `string` | URL du média ou du manifeste |
| `streams > type` | `string` | `hls`, `dash`, `mp4`, `webm`, `ogg` |
| `streams > quality` | `string` | Label de qualité facultatif (HD, SD, 1080p) |
| `streams > lang` | `string` | Langue facultative ; absente = inconnue |
| `streams > license_url` | `string` | Licence DRM de cette variante uniquement |
| `streams > license_headers` | `object` | En-têtes de licence propres à cette variante |
| `storyboard_vtt_url` | `string` | URL WebVTT des miniatures communes |
| `storyboard` | `object` | Métadonnées du sprite commun |
| `storyboard_video` | `object` | Vidéo de prévisualisation navigable : `url` HTTP(S), `width` et `height` positifs facultatifs en pixels |
| `chapters` | `object[]` | Chapitres de la chronologie commune |
| `timeline_heatmap` | `object` | Courbe facultative d’intensité relative, commune aux variantes : `metric` et `segments` |
| `subtitles` | `object[]` | Pistes WebVTT externes communes |
| `title`, `image/title > link` | `string` | Titre/image facultatifs du player |
| `embed-link` | `string` | Repli iframe, exclusif de `streams` |

`timeline_heatmap` contient une métrique `replay`, `engagement` ou `highlight` et un
tableau non vide `segments` d’objets `{start, end, value}`. Les bornes numériques
finies décrivent un intervalle `[start, end[` en secondes depuis le début du
contenu, avec `0 <= start < end`. Le score numérique fini est compris dans `[0, 1]` ;
il ne représente ni un nombre de vues ni une proportion de spectateurs.

La conversion des résolveurs YAML et la désérialisation de `PlayerStream` écartent
les segments invalides, trient les autres par début et suppriment les doublons
exacts. Tout chevauchement restant invalide la courbe entière, y compris deux
intervalles identiques de scores différents. Une métrique inconnue, un conteneur
incorrect ou une courbe vide entraîne l’omission du champ sans invalider les flux.
Les champs supplémentaires sont ignorés. Les chaînes numériques ne sont pas
converties : cette conversion éventuelle appartient à l’adaptateur source.

Les trous, les scores nuls et les bornes source sont conservés sans renormalisation
ni troncature selon une durée supposée. Les producteurs de players directs du
catalogue doivent respecter le même contrat : leurs résultats de scraper ne
traversent pas la conversion typée `PlayerStream`. Le backend prend en charge ce
transport et YouTube produit cette métadonnée ; le lecteur public affiche les courbes valides
sur les vidéos natives avec contrôles et durée finie.

Le frontend normalise ce champ en `timelineHeatmap` et applique défensivement les
mêmes invariants, y compris sur les players directs qui ne traversent pas la
conversion Rust. La courbe appartient à la source vidéo commune transmise au
renderer, sans copie dans les variantes techniques. En lecture de fiche, une
courbe valide de la réponse résolue est prioritaire ; à défaut, le descripteur
courant peut la fournir pour la même chronologie. Cette correspondance est une
garantie du contrat du producteur, pas une déduction des URL ou des durées.
Les réponses obsolètes sont écartées ; une nouvelle source sans courbe reçoit
`null`. Les iframes ne reçoivent pas cette métadonnée.

La courbe SVG lissée et remplie se place au-dessus de la barre de progression.
Son contour supérieur distinct utilise la couleur principale du thème et un trait
constant de 2 px, sans contourner la base ni les côtés. La surface translucide
conserve sa couleur et son opacité. Une B-spline cubique combine les centres voisins
avec une courbure continue. Les points de contrôle restent bornés par les valeurs
voisines ; les pics locaux peuvent être adoucis. Seule la présentation change,
pas les valeurs transmises.
Une plage entièrement nulle conserve une base remplie de 5 px, selon la hauteur
des points de contrôle avant lissage
`5 + value * (H - 5)` pour une hauteur réelle de SVG `H`. Ce minimum reste de
5 pixels CSS après redimensionnement ; les trous sans données restent vides et
un score de un se projette au sommet avant lissage.
Il attend les métadonnées du média, utilise sa durée réelle et tronque les bornes
hors de `[0, durée]` sans étirer la courbe. Chaque trou ferme la plage précédente
et laisse un espace vide. Les vidéos sans contrôles et les durées indisponibles
ou infinies n’affichent aucune courbe. La surcouche laisse passer les événements
de pointeur, suit le redimensionnement et le plein écran, et porte un libellé
accessible traduit selon la métrique. Aucun point focalisable ni recalcul à
chaque progression de lecture n’est ajouté ; le remplacement de source et la
destruction libèrent le tracé et ses ressources.
La courbe apparaît uniquement au survol de la barre de progression, avec une
hauteur responsive plafonnée à 54 px. Un graphique disponible décale le storyboard
vers le haut de cette hauteur, en conservant son espacement habituel. Sans
graphique exploitable, la position du storyboard reste inchangée ; le focus
clavier seul ne révèle pas la courbe.

L’extraction YouTube réutilise la requête anonyme `watch` du storyboard, avec
`SOCS=CAI`, sans requête supplémentaire. Elle exige le même identifiant vidéo et
une seule liste `MARKER_TYPE_HEATMAP` dans `ytInitialData`. Les millisecondes entières
numériques ou sous forme de chaînes sont converties en secondes ; les marqueurs
incorrects sont écartés. Le parsing des deux objets de la page est indépendant,
sans exécution des scripts YouTube. Une courbe absente ou malformée, un document
inattendu ou un échec facultatif de cette requête ne bloque pas le flux natif ;
le storyboard natif reste disponible comme repli.

La qualité des variantes utilise `quality` (SD, HD ou 1080p, par exemple).
L’ancien champ de variante `label` n’est plus accepté ; les libellés des
sous-titres et des lecteurs sont des champs distincts.

`streams` et `embed-link` sont exclusifs. Chaque source porte son format et son
contexte DRM ; les en-têtes de transport restent intégrés aux URL proxy. Aucun
identifiant dans les sources : leur index est interne à la génération de lecture.

Le frontend préfère HLS, puis DASH, puis MP4 (autres fichiers pris en charge ensuite),
après application des choix manuels de langue/qualité. Les qualités fixes et langues
se sélectionnent dans le lecteur ; les contrôles du manifeste adaptatif actif restent
accessibles.
Une erreur vidéo fatale essaie les variantes restantes de même langue/qualité,
puis les autres qualités, la langue inconnue et les autres langues. Une erreur de source
n'est émise au parent qu'après épuisement des variantes. Pour une fiche ou un épisode,
le parent essaie ensuite les serveurs restants dans la langue sélectionnée, avec les lecteurs
natifs avant les iframes et l'ordre backend conservé dans chaque groupe. Le chargement d'une
fiche ou d'un épisode démarre au premier serveur ; un changement de langue privilégie le
serveur portant le même nom que le serveur courant, puis parcourt les candidats restants
dans l'ordre trié. Les serveurs en échec sont ignorés jusqu'au
changement d'épisode, de langue ou de sélection explicite du serveur. Seul l'épuisement
des serveurs affiche l'erreur finale. Les erreurs de résolution suivent ce même repli.
La sélection explicite d'un serveur désactive ce repli : son erreur de résolution ou son
erreur vidéo finale s'affiche directement. Changer d'épisode, de fiche ou de langue réactive
le repli automatique ; conserver un serveur par son nom n'est pas une sélection explicite.
Les liens embed sont des indices initiaux : ils peuvent se résoudre en flux vidéo natifs.
Les flux natifs connus précèdent les candidats à résoudre, qui précèdent les iframes
confirmées ; chaque groupe conserve l'ordre backend. Une iframe découverte à la résolution
attend les candidats natifs et à résoudre restants, y compris les autres liens embed, sauf si ce serveur
a été choisi explicitement ou conservé par nom lors d'un changement de langue. Les erreurs
internes aux iframes externes peuvent être indétectables ; les règles de sécurité restent actives.
Un chargement actif dispose d'un délai de 20 secondes ; pause, refus d'autoplay et
échec des ressources auxiliaires ne sont pas des erreurs vidéo fatales. Une bascule
conserve l'état de lecture compatible, les métadonnées communes et la fenêtre live.

Les champs de métadonnées ci-dessous sont au même niveau que `streams`.

Lorsqu'un résolveur déclare `storyboard_vtt_url` avec l'action `resolve_url`, `proxy: true` et une
règle `proxy_replace_all`, `get_stream` retourne une URL proxy. Le proxy réécrit alors chaque cue
WebVTT dont la ligne commence par `http://` ou `https://` vers une URL proxy, puis le frontend
convertit les coordonnées `#xywh` en configuration de sprite Video.js. Les VTT qui utilisent une
image sprite unique et des cellules homogènes sont pris en charge. En cas de chargement ou de format
incompatible, le frontend utilise le champ `storyboard` lorsqu'il est disponible.

`chapters` contient les chapitres ordonnés partagés par les variantes de flux.

| Champ | Type | Description |
|---|---|---|
| `start` | `number` | Début obligatoire en secondes, sous forme de nombre fini. |
| `end` | `number` | Fin obligatoire en secondes, sous forme de nombre fini supérieur à `start`. |
| `type` | `string` | Type obligatoire. Utiliser `chapter` pour les chapitres du contenu. |
| `title` | `string` | Titre facultatif affiché dans le lecteur. |

Le lecteur public ignore les chapitres dont les bornes sont absentes ou invalides.
Pour construire les chapitres à partir de repères temporels, utiliser le repère
suivant comme fin du chapitre courant. Utiliser la durée de la vidéo pour fermer
le dernier chapitre lorsqu’elle est disponible.

`subtitles` contient des pistes WebVTT externes lisibles par le navigateur, dans l'ordre du
résolveur :

| Champ | Type | Description |
|---|---|---|
| `lang` | `string` | Code de langue optionnel annoncé par la source ; il est conservé sans conversion |
| `label` | `string` | Libellé humain optionnel affiché par le lecteur |
| `link` | `string` | URL WebVTT HTTP(S), ou URL de proxy applicatif, obligatoire |
| `auto_translate` | `boolean` | Indicateur optionnel de piste traduite automatiquement ; la transcription automatique seule ne positionne pas cet indicateur |

Les pistes dont `link` est vide ou invalide sont ignorées. Les valeurs `lang` et `label` vides sont
omises ; une piste reste toutefois conservée lorsqu'elles sont toutes les deux absentes.
`auto_translate` est omis lorsqu'il est absent ou invalide. Une liste vide n'est pas sérialisée dans
la réponse JSON. Les résolveurs doivent proxifier les URLs de sous-titres qui nécessitent des en-têtes
de requête ou qui ne seraient pas lisibles directement par le navigateur. Le lecteur public ajoute ces
pistes comme pistes distantes Video.js après avoir défini
la source média et retire ses propres pistes distantes lors d'un
changement de source ou de la destruction du lecteur. Les pistes texte natives HLS/DASH restent
gérées par leurs moteurs de lecture respectifs. Les pistes externes de sous-titres ne sont pas
préchargées : Video.js récupère leur contenu lorsqu'elles sont activées, manuellement ou par
un profil. Un changement de langue peut donc nécessiter un bref téléchargement.
Les pistes peuvent être activées automatiquement
par les profils de sélection de piste configurés (langue audio, sous-titres selon la priorité de
langues, audiodescription en dernier recours) ; sinon, aucune piste n'est activée par défaut.

Chaque chargement `get_entry` initialise le lecteur public avec les profils audio/sous-titres
configurés, sans reprendre les choix manuels durables des fiches précédentes. Les choix manuels
faits ensuite restent prioritaires entre les épisodes, saisons et sources de cette même fiche.
Ouvrir une autre fiche, rouvrir la même fiche ou recharger ses détails réapplique les profils
configurés. Les autres réglages persistants, dont le volume et la qualité, restent disponibles.

Pour HLS, les choix audio/sous-titres sauvegardés attendent que VHS ait initialisé
son API de renditions après le chargement de la première playlist audio. Un
changement audio plus précoce peut interrompre cette initialisation et laisser
le menu des qualités vide pendant la lecture.

Dans une fiche, la correspondance d'un choix manuel repose sur un même identifiant non généré
par DASH ou sur une même langue normalisée, un même type et un même libellé. Un choix indisponible
laisse le profil s'appliquer sans remplacer la préférence manuelle conservée. La désactivation
manuelle des sous-titres s'applique aux épisodes de cette fiche. Les préférences conservent leur
origine `manual` ou `profile` en stockage ; les lecteurs contrôlés autonomes peuvent toujours
reprendre les choix durables, y compris les anciennes préférences sans origine. Les lecteurs
d'arrière-plan n'appliquent pas les profils.

Modifier les profils de pistes, la priorité des langues de sous-titres, les autorisations de
traduction ou l'autorisation de l'audiodescription efface les choix audio/sous-titres manuels
enregistrés et réapplique immédiatement les nouveaux paramètres aux lecteurs contrôlés montés.
L'état conservé lorsque la surface média est temporairement démontée est également actualisé.
Il n'y a plus d'action distincte pour réappliquer les préférences.

Les codes ISO 639-1 à deux lettres et ISO 639-2 terminologiques/bibliographiques à trois lettres
sont comparés via le catalogue partagé (`fr`/`fra`/`fre`, `en`/`eng`, `de`/`deu`/`ger`), y compris
avec des sous-étiquettes régionales. Lorsque le moteur n'expose aucune liste de pistes audio, un
profil `original` applique tout de même son mode de sous-titres ; l'audio reste géré nativement par
le moteur. Un événement de métadonnées relit les paramètres courants au lieu de reprendre ceux
capturés lors de l'affectation de la source.

Les paramètres du lecteur public proposent des profils audio/sous-titres ordonnés, à raison d'un
profil par langue audio du catalogue partagé (piste originale incluse), et une liste de priorité
de dix langues de sous-titres au maximum, reliée à
`videoPlayer.subtitleLanguagePriority`. Cette liste suit la langue d'interface jusqu'à sa
personnalisation et se réordonne avec les boutons monter/descendre. L'ancienne valeur
`videoPlayer.subtitleLanguages` sert uniquement de repli de migration en l'absence de priorité
enregistrée. À langue correspondante identique, les sous-titres externes humains sont préférés
aux pistes marquées `auto_translate: true`. Les ajouts tardifs de pistes HLS réappliquent la
sélection pendant toute la source courante, y compris après le début de lecture ; les écouteurs
et le délai de réapplication sont libérés au changement de source ou à la destruction du lecteur.

Le champ `storyboard` contient :

| Champ | Type | Description |
|---|---|---|
| `url` | `string` | URL de l'image sprite ; peut contenir le placeholder littéral `{index}` |
| `width` | `number` | Largeur optionnelle d'une vignette ; déduite de la première image sprite lorsqu'elle est absente |
| `height` | `number` | Hauteur optionnelle d'une vignette ; déduite de la première image sprite lorsqu'elle est absente |
| `columns` | `number` | Nombre de colonnes dans le sprite |
| `rows` | `number` | Nombre de lignes de vignettes par image sprite |
| `first_page_index` | `number` | Index optionnel de la première image d'un modèle URL `{index}` ; vaut `0` par défaut |
| `index_padding` | `number` | Largeur de remplissage optionnelle du `{index}` substitué avec des zéros ; sans remplissage si absent ou `0` |
| `interval` | `number` | Intervalle optionnel entre vignettes (secondes) ; le frontend utilise la durée vidéo divisée par `rows × columns` lorsqu'il est absent |

Par exemple, un storyboard à douze colonnes, six lignes et `first_page_index: 1` remplace `{index}`
par `1` pour charger sa première image. Un sprite unique déclare tout de même `rows: 1`.
Avec `index_padding: 3` et `first_page_index: 1`, les trois premières URL se terminent par
`001`, `002`, `003`.
Lorsque les dimensions sont absentes, le frontend précharge cette première image et calcule la taille
d'une cellule à partir de sa largeur naturelle divisée par `columns` et de sa hauteur naturelle
divisée par `rows`. Pour un sprite à image unique, les lignes de séparation homogènes entre les
cellules sont retirées avant le rendu des vignettes.

Les aperçus sprite conservent le seuil de débit du plugin de vignettes : lorsque
Network Information indique moins de 1,5 Mbit/s, ils peuvent rester masqués même
si les métadonnées du storyboard sont présentes.

### 5.9.2 Proxy de licence DRM — `get_drm_license`

La commande binaire `get_drm_license` remplace l'ancienne commande
`get_stream` pour le proxy de licence DRM. Son chemin public est
`/api/get_drm_license/{source}/{token}`.

### 5.9.3 Résolveurs d'hébergeurs externes

Avec `resolver: stream-resolver`, la cible est une URL de lecteur externe. La
reconnaissance, `resolve_stream`, la réutilisation HTML, les en-têtes proxy, les
erreurs terminales et les exemples complets sont décrits dans
[arachnea-stream-hoster](arachnea-stream-hoster-fr.md). Conserver ces YAML dans
le groupe `arachnea-stream-hoster`.

Les parcours `scraper-query` et `stream-resolver` partagent l’exécution de la source
sélectionnée. Ils fournissent `url`, `query_url`, `origine`, ainsi que `html` lorsqu’il
a déjà été chargé. Les alias cible ne modifient pas l’URL déclarative de la requête.
La réponse structurée est validée avant l’enveloppement proxy ; un `error_message`
non vide est prioritaire. Le YAML peut configurer la réécriture héritée des enfants
HLS avec l’action existante `resolve_url` et ses options `proxy`, `proxy_headers` et
`proxy_replace_all`. Les URL média déjà proxifiées conservent leurs options sans
second préfixe.

YouTube utilise un seul YAML pour le catalogue et la résolution hébergeur, avec les
deux rôles activés par défaut. Les lecteurs catalogue existants conservent
`scraper-query`. Les cibles YouTube tierces peuvent utiliser `stream-resolver` ; le rôle
hébergeur ne commande pas les lecteurs du catalogue. Les choix d’activation enregistrés
restent indépendants et prioritaires. Sur une installation existante, réinitialiser
le rôle catalogue YouTube à son défaut depuis l’administration pour remplacer l’ancien
`false` persisté si souhaité. Cet état est conservé, car un ancien défaut synchronisé
ne peut pas être distingué d’une désactivation volontaire. Le nouveau rôle hébergeur
prend `true` si son groupe n’a pas encore d’état.

Anime-Sama émet `trailer: {resolver: stream-resolver, target: "https://www.youtube.com/embed/<video-id>"}`
uniquement pour un identifiant vidéo valide. Cette cible intégrable peut aussi être
résolue nativement par le backend. Le front adapte les anciennes URL de page HTTP(S)
des bandes-annonces et bannières au résolveur générique ; la reconnaissance et la
conversion des URL fournisseur restent dans le résolveur/YAML. La fiche et son fond
partagent une résolution native différée. Une réponse `embed-link` utilise le lecteur
intégré générique ; après un échec de résolution ou de lecture native, la cible
d’origine peut être proposée en repli sans conversion d’URL. Fournir une cible
intégrable pour ce repli. Les embeds de bande-annonce exigent une confirmation explicite,
même en mode `unsafe` ou avec une URL autorisée ; `safe` les bloque. La confirmation
est réinitialisée au changement de source. Les fonds conservent la vidéo native ou
l’image. Une erreur native renouvelle le flux une fois ; une réactivation après
inutilisation par les deux surfaces relance la résolution. La liste d’autorisation
compare les hôtes exacts, les préfixes de chemin sensibles à la casse et les restrictions
de requête configurées, sans alias fournisseur. La qualification locale Chrome vérifie
la fiche programme et le fond réels, les cues de sous-titres, le storyboard, le déplacement
et la boucle via le proxy applicatif authentifié. La lecture Tauri, le son physiquement
audible, l’expiration réelle des URL signées et le routage de production restent à
qualifier ; voir le [bilan](../dev-tracking/youtube-native-trailers-multi-service-analysis.md#6-qualification-de-livraison--18-décembre-2026).
Déployer ensemble le backend, l’inventaire complet et le frontend public correspondants.
Conserver les activations persistées par groupe. La source catalogue productrice doit
être activée indépendamment du rôle hébergeur ; le défaut Anime-Sama `base_url` vise
`.tv`, et une ancienne surcharge persistée doit être corrigée ou réinitialisée explicitement.

Avec `resolver: scraper-query`, conserver `resolve_stream` dans le YAML de cette
source de catalogue et définir `resolver > source` avec son ID de collection.
Ce chemin exécute seulement la requête fixe `resolve_stream` de la source ; il
ne permet pas d'appeler un nom de requête arbitraire. La cible doit être une URL
HTTP(S) absolue, exposée comme `{url}` et `{query_url}`. `{proxy_countries}` est un
tableau JSON sérialisé. Un `error_message` non vide est terminal ; un flux absent
ou vide est une erreur, sans repli iframe. Utiliser les champs de sortie de flux
de la spécification hoster. Les URL retournées doivent être HTTP(S) ou déjà
enveloppées par des actions YAML via le proxy applicatif courant. Ce chemin
ne nécessite pas de requêtes de reconnaissance d'hébergeur.

---

### 5.10 Directs — `list_lives` et `get_live`

#### `list_lives`

`list_lives` accepte des bornes facultatives conjointes, une journée UTC par
défaut, des tableaux `programs` non nuls, les diagnostics des sous-requêtes
facultatives et les validateurs du résultat final. La disponibilité du guide et
celle de la lecture sont indépendantes ; une liste valide ne garantit pas la
lecture du flux média.

La vue Directs affiche une journée locale dans une grille TV à défilement horizontal et vertical sur bureau et mobile, avec séparateurs blancs à 50 % d’opacité, contour des programmes en cours dans la couleur du thème, axe horaire fixe et en-têtes de chaînes fixes. Les deux bords verticaux de chaque programme utilisent la couleur de séparation de la grille, y compris à côté de l’imagette après un intervalle sans programme. Les titres des chaînes et programmes ainsi que les en-têtes horaires sont centrés et en gras. Les contrôles suivent l'ordre Maintenant, Jour précédent, sélecteur de date, Jour suivant et Actualiser ; les flèches suivent le calendrier local, y compris les changements d'heure. Les plages horaires n'affichent l'offset UTC qu'à la fin ; une fin inconnue reste explicitement inconnue. Les imagettes remplissent la hauteur de ligne et sont masquées plutôt que réduites si la case est trop étroite ou si le texte serait tronqué. L'imagette et le texte du programme courant restent dans la partie visible de sa case. Le guide reste dans la largeur du contenu disponible et conserve le défilement horizontal à l’intérieur de la grille. La hauteur du guide est limitée à celle de la fenêtre moins la barre supérieure et une marge de 32 px, titre, contrôles et messages d’état compris. Les logos des chaînes sont centrés horizontalement et verticalement dans leur case ; la popup partagée avec les vignettes de l’accueil et des catégories affiche le nom de la chaîne et sa source à la place de la source sous le logo. Les popups des vignettes de l’accueil, des catégories, des sources et des chaînes en direct s’ouvrent après une seconde de survol ou de focus ; quitter la vignette ou la démonter annule l’ouverture en attente. Les cases des émissions utilisent la même popup après une seconde, avec le titre, les horaires complets, l’imagette, le titre d’épisode, la chaîne, la source et la description disponibles, y compris au survol des cases passées ou futures. Le titre du programme ouvre le bloc de texte à côté de l’imagette au lieu d’apparaître au-dessus de l’image. Le texte de la popup s’écoule à côté de l’imagette puis continue en dessous ; sur les petits écrans, il se place entièrement sous l’image. Les popups des chaînes et programmes utilisent le nom de la source fourni par les métadonnées et l’omettent s’il est indisponible. Dans le guide TV uniquement, les popups des chaînes et programmes suivent le curseur sans utiliser les dimensions de la case ; le focus clavier conserve la case comme point d’ancrage en l’absence de position du curseur. Les autres vignettes gardent leur positionnement existant. Dans le guide TV uniquement, tout mouvement de souris masque immédiatement la popup et relance le délai d’une seconde ; elle réapparaît après une seconde d’immobilité. La popup reste dans la fenêtre visible même pour les cases longues. Les en-têtes de chaînes et les émissions en cours ouvrent le direct ; les cases passées ou futures sont désactivées. Une chaîne sans guide reste sélectionnable. La navigation par date et les changements d'émission conservent le lecteur ; sélectionner à nouveau le même direct ne relance pas sa résolution. Les contrôles restent disponibles pendant les erreurs et chargements, et un résultat conservé indique sa date lorsque la journée demandée diffère.

Déclarer `type: object[]` et `nullable: false` directement sur chaque entrée `programs`. L’enrichissement facultatif utilise `optional: true` sur les sous-queries ; les conversions réutilisent l’action `get_date` avec `timezone` facultatif et formats Unix explicites. Voir la [spécification Scrapyfy](arachnea-scrapyfy-fr.md). Aucune nouvelle configuration d’exécution ni correspondance de paramètres de dates n’est requise.

Conserver les endpoints, mises en page, alias de chaînes et en-têtes propres aux
fournisseurs dans les YAML de services. Joindre le guide par des identités de
chaînes stables ; retirer les lignes sans nom de chaîne ou `link` de lecture
requis, mais conserver les chaînes lisibles dont le guide est vide. Séparer
`img/logo > link` des visuels de programmes et ne pas déplacer les métadonnées
d’émission à la racine de la chaîne.

Convertir les dates explicites de diffusion en secondes Unix. Si la source ne
fournit que des heures locales, utiliser son fuseau déclaré et traiter les
passages de minuit sans deviner les dates ambiguës ou inexistantes. Déduire une
fin absente uniquement d’une durée positive fiable ; sinon la laisser absente.
Une fin estimée ne garantit pas la borne réelle de diffusion. Le frontend affiche
les émissions sans fin connue dans une case visuelle bornée à 15 minutes.

Dédupliquer les occurrences sans fusionner les rediffusions et conserver les
intervalles intersectant la fenêtre demandée. Sans fin connue, filtrer sur le
début. Borner la pagination, les requêtes, le temps écoulé et les éléments extraits ;
signaler tout enrichissement facultatif incomplet ou échoué par des diagnostics
en conservant les chaînes principales. La couverture publiée peut être plus
étroite que la fenêtre demandée et ne doit pas être extrapolée.

La commande REST/Tauri conserve l'enveloppe `ScraperAggregationResult` (données, erreurs et validations). Ses données sont une liste de chaînes `LiveChannel`, sans enveloppe `entries` par chaîne.

| Entrée de `ListLivesRequest` | Type JSON | Règle |
|---|---|---|
| `start` | Entier facultatif | Timestamp Unix en secondes, début inclus |
| `end` | Entier facultatif | Timestamp Unix en secondes, fin exclue |

Les deux bornes sont fournies ensemble ou omises ensemble. Refuser les types non entiers (y compris chaînes, booléens, fractions et `null`), les bornes isolées, `end <= start` et une amplitude supérieure à 604800 secondes (sept jours). Sans bornes, résoudre la journée UTC courante commune, avant la construction de la clé de cache. Le frontend construit les minuits de la journée choisie dans le fuseau utilisateur puis les convertit en instants UTC ; une journée peut durer 23 ou 25 heures. Les adaptateurs YAML traduisent la fenêtre en paramètres fournisseur, sans changer l'unité du contrat.

| Champ de `LiveChannel` | Type JSON | Sens |
|---|---|---|
| `source` | Chaîne | Source injectée par l'agrégateur |
| `key` | Chaîne | Identifiant de chaîne selon les conventions existantes |
| `title` | Chaîne | Nom de la chaîne, jamais titre de l'émission |
| `link` | Chaîne | Cible opaque de lecture transmise comme `channel` à `get_live` |
| `media-type` | Valeur existante `video/live` | Conserver les formes chaîne/tableau admises par le catalogue |
| `web-link` | Chaîne facultative | URL publique du direct |
| `title/alt`, `description`, `img/*` | Conventions existantes, facultatifs | Uniquement les métadonnées propres à la chaîne, notamment son logo |
| `programs` | Tableau de `LiveProgram`, obligatoire | Toujours sérialisé, y compris `[]` sans guide |

| Champ de `LiveProgram` | Type JSON | Règle |
|---|---|---|
| `title` | Chaîne non vide, obligatoire | Titre de l'émission |
| `start` | Entier, obligatoire | Timestamp Unix en secondes |
| `end` | Entier, facultatif | Timestamp Unix en secondes, strictement supérieur à `start` |
| `key` | Chaîne facultative | Identifiant fournisseur de l'émission |
| `title/alt`, `description`, `img/landscape` | Conventions existantes, facultatifs | Épisode, synopsis et imagette de l'émission |
| Autres métadonnées d'émission | Conventions existantes, facultatifs | Langues, thèmes, classification, durée, etc., lorsqu'ils sont fournis |

Les clés JSON `title/alt` et `img/landscape` sont littérales ; une image garde sa structure objet (par exemple `"img/landscape": {"link": "https://example.org/program.jpg"}`). En YAML, son URL se déclare avec `img/landscape > link`. Déplacer dans `programs[]` les métadonnées qui décrivent l'émission ; convertir ses anciens `release-date` / `expire` en `start` / `end`, sans représentation horaire concurrente. Préserver les descriptions et logos réellement propres à la chaîne, ainsi que les contrats des autres commandes qui partagent des ancres YAML.

```json
{
  "source": "provider-id",
  "key": "channel-key",
  "title": "Channel name",
  "link": "opaque-live-channel-id",
  "media-type": "video/live",
  "programs": [
    {"key": "program-id", "title": "Program title", "start": 1796670000, "end": 1796673600}
  ]
}
```

Conserver les émissions qui intersectent `[start, end[` : début antérieur à la borne de fin et fin connue postérieure à la borne de début. Sans fin connue, ne pas déduire une durée depuis le créneau suivant ; conserver les débuts dans la fenêtre et les émissions antérieures dont le fournisseur confirme l'intersection. Une fin inconnue reste absente, jamais `0` ou `null`. Écarter une émission sans titre/début valide ou avec une fin invalide sans supprimer sa chaîne. Convertir explicitement les millisecondes et les dates sans offset avec le fuseau éditorial ; ne pas perdre l'offset via un texte de date intermédiaire.

L'identité de chaîne est `(source, link)`. Les émissions héritent de sa cible `{source, channel: link}` ; leur `key` ne remplace jamais `channel`. Dédupliquer les émissions par `key`, sinon par identité de chaîne et `start`, puis trier par début et borner à la fenêtre. Ne jamais utiliser leur index comme identité ni fusionner deux fournisseurs. Seules les émissions en cours ouvrent le direct de leur chaîne ; les émissions passées, futures ou sans fin connue sont désactivées. Les en-têtes de chaînes restent sélectionnables à toute date. Une émission est en cours si `start <= now < end` avec une fin connue ; sans fin vérifiée, ne pas inventer de progression.

Un guide absent, vide ou en erreur conserve la chaîne avec `programs: []` et sa cible de lecture. Ne pas fabriquer une émission portant le nom de la chaîne. Les échecs de guide restent contextualisés dans l'enveloppe, sans invalider les chaînes récupérées ; les erreurs de requête principale restent visibles. Le tableau vide seul ne distingue pas absence de couverture et erreur. Conserver le cache conditionnel existant : clés comprenant la fenêtre résolue et les sources exécutées, validateur reflétant aussi les programmes, sans nouveau TTL fonctionnel.

Un lecteur peut demander un routage géographique ordonné pour une résolution
`scraper-query` en déclarant `resolver > proxy > countries` dans le YAML comme
liste de codes ISO alpha-2, par exemple `countries: ["FR", "BE"]`. Les valeurs
vides, invalides et dupliquées sont écartées ; les valeurs valides sont mises
en majuscules en préservant leur ordre. Le frontend transmet le résultat comme
`proxy_countries` à `get_stream`.

La query `resolve_stream` de la source peut consommer la liste JSON structurée
avec `http.proxy_countries: ["{proxy_countries}"]`. Les URLs proxy générées
embarquent la liste JSON ordonnée dans leurs `opts` sous
`Arachnea-Proxy-Countries`, afin que la récupération du manifeste tente les
pools de proxy dynamiques de chaque pays dans l'ordre. Une liste absente ou vide
ne demande aucun proxy géolocalisé et ne bascule pas vers un pays singulier.

#### Migration du routage géographique pour les intégrations externes

La liste plurielle est l'unique contrat de routage géographique accepté. Une
requête pour un seul pays utilise elle aussi une liste JSON/YAML à un élément.

| Ancien contrat (non accepté) | Contrat actuel |
|---|---|
| En-tête HTTP `Arachnea-Proxy-Country: FR` | `Arachnea-Proxy-Countries: ["FR"]` |
| Paramètre proxy `country=FR` | `countries=["FR"]` |
| YAML lecteur `resolver.proxy.country: FR` | `resolver.proxy.countries: ["FR"]` |
| JSON `get_stream` `{ "proxy_country": "FR" }` | `{ "proxy_countries": ["FR"] }` |
| Scrapyfy `http.proxy_country: "{proxy_country}"` | `http.proxy_countries: ["{proxy_countries}"]` |

`Arachnea-Proxy-Country`, `country`, `resolver.proxy.country`,
`proxy_country` et `proxyCountry` sont rejetés et ne doivent plus être émis par
les intégrations.

Un lecteur peut en outre demander la réécriture des URLs absolues rencontrées
dans les manifestes HLS proxifiés en déclarant
`resolver > proxy > rewrite_manifest_urls: "true"`. Le frontend la transmet
comme `proxy_rewrite_manifest_urls` à `get_stream`, et le backend ajoute alors
une action proxy `ReplaceAll` restreinte aux content-types de manifeste HLS.
Elle réécrit les lignes d’URL HTTP(S) et les URL absolues des attributs `URI`
entre guillemets, notamment les playlists audio/sous-titres séparées, les clés
et les ressources d’initialisation. Les ressources enfants réutilisent les options
de la requête courante (pays, en-têtes) via `{proxy_inherited}` ; les URL relatives
sont conservées.

#### `get_live`

Retourne les informations de lecture d'un direct :

| Champ YAML | Description |
|---|---|
| `players` | Tableau de lecteurs pour le direct demandé (voir 5.9) |

---

## 6. Section `shared` et alias YAML

Les sources utilisent la section `shared` avec des ancres YAML (`&`) et des
alias (`*`) pour factoriser les configurations répétitives :

```yaml
shared:
  media_types_ma_source: &media_types_ma_source
    - video/movie
    - video/show/serie

  actions_image_to_url: &actions_image_to_url
    - type: format_text
      argument: "https://images.example.com/{}/raw"

  entries_catalog_cards: &entries_catalog_cards
    - name: title
      type: string
      selector: "h2.card-title"
      actions:
        - type: get_text
    - name: link
      type: string
      selector: "a"
      actions:
        - type: get_attribut
          argument: href
        - type: resolve_url
```

---

## 7. Exemple minimal

```yaml
id: ma-source-stream
service_types: [arachnea-stream]
title: "Ma Source Streaming"
logo: "https://example.com/logo.png"
description:
  fr: "Description de ma source de streaming."
http:
  mode: direct

constants:
  - name: base_url
    value: https://api.example.com

queries:
  - name: service_stream_metadata
    scraper_type: static
    entries:
      - name: id
        type: string
        value: "{service_id}"
      - name: title
        type: string
        value: "{service_title}"
      - name: logo
        type: string
        value: "{service_logo}"
      - name: description
        type: object
        value: "{service_description}"

  - name: search
    scraper_type: json
    base_url: "{base_url}"
    query_url: "{base_url}/search?q={search_terms}&page={page}"
    media_types:
      - video/movie
      - video/show/serie
    row_pointer: /results
    entries:
      - name: current_page
        type: number
        actions:
          - type: format_text
            argument: "{page}"
      - name: total_pages
        type: number
        pointer: /total_pages
      - name: entries
        type: object[]
        pointer: /items/*
        select: all
        entries:
          - name: title
            type: string
            pointer: /title
          - name: description
            type: string
            pointer: /synopsis
          - name: media-type
            type: string[]
            pointer: /type
            actions:
              - type: map
                default: "video/show/other"
                argument:
                  movie: video/movie
                  serie: video/show/serie
          - name: link
            type: string
            pointer: /id
          - name: img/poster > link
            type: string
            pointer: /poster
    post_process:
      - type: derive_pagination
        total_pages_field: total_pages
        remove_fields:
          - total_pages
```

---

## 8. Entrées des opérations et procédure de rédaction

### Entrées d'exécution

Toutes les requêtes peuvent utiliser les valeurs par défaut de la collection,
`{service_id}`, `{service_title}`, `{service_logo}`, `{service_description}` et
`{source}`. Les entrées suivantes appartiennent à des opérations précises ; ne
pas supposer qu'elles existent pour les autres opérations :

| Requête | Entrées d'exécution |
|---|---|
| `service_stream_metadata`, `load_home` | Métadonnées et valeurs par défaut ; aucune URL de contenu nécessaire |
| `list_lives` | `{start}` et `{end}` toujours résolus en secondes Unix avant exécution et cache (§5.10) ; sans bornes, journée UTC courante |
| `search` | `search_query` (texte brut), `search_query_json` (chaîne JSON littérale avec guillemets), `search_terms` (texte encodé URL), `media_types` et `themes` (séparés par des virgules), `page` (au moins 1), paramètres de continuation propres à la source. La liste `services` de la requête sélectionne les sources mais n'est pas exposée comme paramètre YAML |
| `get_category` | Descripteurs contenant `name` ou `source` ; les autres clés deviennent des paramètres propres à la source, dont `query_url` s'il est déclaré ; `page` et paramètres de continuation. Les descripteurs répétés d'une même source sont exécutés indépendamment, chacun avec ses propres paramètres |
| `get_entry` | `query_url` |
| `get_season` | `query_url`, `page` (au moins 1) |
| `get_section`, `get_recommendations` | Lien non vide dans `query_url` et `link`, `page` (au moins 1) |
| `get_banners`, `get_players` | Lien non vide dans `query_url` et `link` |
| `get_live` | `channel` — utiliser `{channel}`, sans supposer l'existence de `{query_url}` |
| `resolve_stream` via `scraper-query` | `url`, `query_url`, `proxy_countries` ; voir 5.9.3 |

Les paramètres de pagination dérivés sont décrits dans la spécification commune.
Un `page_size` d'exécution ou par défaut est nécessaire pour dériver `offset`.
Retourner les paramètres de continuation de chaque source sous `source_params` ;
ne pas construire la requête suivante depuis le curseur d'une autre source.
Les paramètres de continuation existants sont prioritaires sur les paramètres
du descripteur de catégorie.

Les rails de sections home/catégorie acceptent une chaîne `next_url` facultative
avec `entries`, `current_page` et `have_more`. Le YAML construit cette URL avec le
curseur fournisseur et les filtres fixes. Après une page réussie, le frontend la
conserve par source et la transmet comme `link` et `query_url` à `get_section`
au chargement suivant. La requête passe toujours par le backend et le YAML.
Le lien initial et les paramètres de requête restent l'identité stable de la
section ; un échec conserve l'URL de continuation pour réessayer. Une `next_url`
absente, null ou blanche efface l'URL conservée. Les sources sans ce champ gardent
la pagination numérique ; `have_more` détermine toujours la disponibilité d'une
suite. Les sections différées chargent d'abord leur `link` initial. Les mêmes
règles s'appliquent aux sous-sections, avec un état indépendant par source dans un
rail fusionné. Aucun parcours générique de curseurs ni code frontend propre au
fournisseur n'est nécessaire.

### Construire et vérifier une source

1. Inscrire le YAML sous `server/services/arachnea-stream/`, directement ou via un
   manifeste importé. Choisir un `id` unique et l'utiliser dans les descripteurs.
2. Rédiger `service_stream_metadata` comme une ligne statique. Déclarer les types
   de médias des requêtes de catalogue ; réutiliser une liste ancrée.
3. Ajouter les opérations prises en charge. Une catégorie `load_home` doit porter
   le descripteur attendu par `get_category` ; un lien de section doit fonctionner
   avec `get_section` ; un lien d'entrée avec `get_entry.query_url`.
4. Utiliser les identités stables du fournisseur pour les sections si disponibles.
   Ne pas créer de clé stable à partir d'une position ou d'un titre traduit.
5. Pour une série, choisir des épisodes intégrés ou des liens de saisons. Chaque
   lien doit fonctionner avec `get_season`. Pour des lecteurs différés, émettre
   `players_link` et implémenter `get_players`. Ne pas précharger toutes les
   saisons ou pages de lecteurs depuis l'accueil.
6. Choisir un média direct, un résolveur natif enregistré, `stream-resolver` pour
   les hébergeurs externes ou `scraper-query` pour l'extraction YAML de cette
   source. Inclure la cible et la source nécessaires au chemin choisi. Une page
   publique n'est pas une URL de média directement lisible.
7. Utiliser `search_terms` dans les URL et `search_query_json` sans guillemets
   supplémentaires pour insérer une chaîne JSON dans un corps POST.
8. Vérifier première page, continuation, résultats vides et médias indisponibles.
   Les cartes doivent conserver leur source et appeler la bonne opération.
9. Suivre [la spécification de contrôle des sources](arachnea-stream-source-checks-fr.md)
   pour les vérifications existantes de métadonnées et en ligne. Le chargement
   ne qualifie pas la source distante ; distinguer réseau et contrat.

### Requêtes supplémentaires et enveloppes

Les requêtes auxiliaires restent internes à la collection. La navigation des
épisodes utilise les opérations documentées d'entrée, de saison et de lecteurs.

`>` crée des objets JSON imbriqués ; les noms contenant `/`, comme `img/poster`,
restent des clés littérales. Le backend enveloppe la sortie dans un résultat
agrégé contenant `data`, `errors` et les métadonnées de validation applicables.
Écrire dans le YAML les champs du contenu décrits en section 5 ; ne pas ajouter
une enveloppe YAML `data` sauf exigence explicite du contrat de contenu.
Des erreurs partielles peuvent accompagner un résultat ; un contenu vide ne
prouve pas à lui seul la réussite d'une opération.

## 9. API d’administration

Le backend expose une API d’administration indépendante du front de consultation.
En HTTP elle est montée sous `/api/admin/<opération>` (après le root public le cas
échéant) ; en desktop, elle est invocable via le handler Tauri `invoke` sous les
mêmes noms de commande.

### 9.1 Contrôle d’accès

- Les clients desktop sont toujours autorisés.
- En mode serveur, les clients loopback sont autorisés sans authentification.
- Tout autre client doit s’authentifier avec le mot de passe administrateur pour
  obtenir un cookie de session (`Set-Cookie:
  arachnea_admin_session=...; Path=/; HttpOnly; SameSite=Strict`).
- Les écritures doivent utiliser la méthode `POST` ; une requête portant un
  en-tête `Origin` ou `Referer` est refusée quand cette origine ne correspond
  pas à l’en-tête `Host`.
- Les échecs de connexion sont limités par adresse cliente.
- Toute réponse porte `Cache-Control: no-store`.

### 9.2 Opérations

| Opération | Méthode | Objet |
|---|---|---|
| `status` | GET | Mode d’exécution, capacités, authentification requise pour l’appelant et autorisation en cours. |
| `login` | POST | Valide le mot de passe administrateur et émet un cookie de session. |
| `logout` | POST | Invalide la session courante. |
| `services` | GET | Catalogue complet (services désactivés et indisponibles inclus), descriptions localisées, logos résolus depuis les paramètres connus et état d’activation effectif. |
| `set-service-enabled` | POST | Persiste un override d’activation pour un service. |
| `reset-service-enabled` | POST | Supprime l’override et revient au défaut déclaré par le manifest. |
| `credentials` | GET | État des credentials par service (présence et login masqué uniquement). |
| `set-credentials` | POST | Enregistre les credentials d’un service dans le store chiffré. |
| `clear-credentials` | POST | Supprime les credentials stockés d’un service. |
| `settings` | GET | Port, réseau et root effectifs avec leur provenance. |
| `update-settings` | POST | Persiste port/root/réseau, puis les applique à chaud au serveur en cours quand c’est possible (mode serveur) : réponse `applied: true` et `admin_url` si le port ou la racine change ; sinon `restart_required: true`. Détail de la réponse : `{restart_required, applied, apply_error, admin_url}`. |
| `set-admin-password` | POST | Définit ou change le mot de passe administrateur permanent (Argon2id). Lorsqu’un mot de passe permanent est déjà configuré, le mot de passe actuel est obligatoire ; une valeur absente ou incorrecte renvoie une erreur d’authentification. |
| `reload` | POST | Valide puis recharge tous les groupes administrables ; chaque runtime applicable est échangé atomiquement. Le corps doit être l’objet JSON vide `{}`. La réponse conserve `{applied, build_error}` pour le premier groupe et ajoute `groups: [{service_store_id, applied, build_error}]` pour tous les groupes. |

Les paramètres HTTP fournis en ligne de commande (`--server-port`, `--network`,
`--entrypoint-root`) sont masqués individuellement dans le formulaire admin et
absents des requêtes de sauvegarde. `update-settings` ignore ces champs imposés,
même explicitement envoyés, et conserve leurs valeurs persistées existantes.
Les autres paramètres HTTP restent modifiables et sont persistés normalement.

Le rechargement applique les changements d’activation des sources proxy
(`arachnea-proxies`) et IP-country (`arachnea-ip-countries`), même si toutes les
sources proxy étaient désactivées au démarrage. La route stable `/proxy` utilise
le runtime courant ; les requêtes en cours conservent leur runtime initial.
Les listes de proxys restent chargées à la demande pour le routage par pays,
et non immédiatement lors du rechargement. L’inventaire reconstruit réinitialise
son délai de nouvelle consultation fournisseur en mémoire, sans supprimer les
enregistrements persistants.

Un rechargement découvre un inventaire immuable par configuration, valide tous les
groupes avant d’appeler les adaptateurs, puis reconstruit chaque runtime partagé
une seule fois. Stream regroupe catalogue, hébergeurs, proxys, pays IP et traduction,
y compris `arachnea-stream-hoster`. La validation et la construction utilisent le
même instantané ; une édition de fichier pendant le rechargement sera vue à la
prochaine demande, sans mélange de générations. Les définitions activées de tous les
groupes Stream configurés doivent compiler, y compris les fournisseurs et la traduction.
Le démarrage tolère toujours les erreurs des branches facultatives ; un rechargement
échoué conserve la génération précédente entière.

Tous les groupes d’un même runtime annoncent `applied: false` si la validation ou la
construction échoue ; les diagnostics identifient le groupe et le chemin fautifs.
Les runtimes indépendants et l’application des réglages REST restent indépendants.
Les demandes de rechargement concurrentes sont sérialisées. Activation, paramètres
et identifiants chiffrés conservent leurs clés composites groupe/source : modifier un
rôle hébergeur n’écrase jamais le rôle catalogue. Aucun champ de réponse ne change.
La publication réussie conserve les chemins enregistrés et les requêtes en cours
qui détiennent l’ancien runtime, sous réserve de la remise à zéro du navigateur
partagé déjà appliquée au rechargement.

### 9.3 Format d’erreur

Les erreurs emploient une forme stable : `{"error":{"code":"<code>","message":"<message>"}}`
avec des statuts HTTP tels que `400 bad_request`, `401 unauthorized`,
`403 forbidden`, `404 not_found`, `405 method_not_allowed` et
`429 rate_limited`.


## Métadonnées, filtres et options administrables

Déclarer les langues dans `metadata.languages`. Le tag facultatif
`geo_countries` contient les pays où le service est accessible, sous forme de codes ISO 3166-1
alpha-2 minuscules. Un tag absent ou vide est non renseigné et
ne signifie pas « disponible partout ». Ne pas déduire les restrictions du nom du service.
Ces tags ne changent ni le pays du catalogue ni le routage proxy et ne garantissent pas
la disponibilité de chaque vidéo. Ils sont exposés dans `service_stream_metadata` sous
`metadata` via `{service_metadata}`, sans seconde déclaration dans la requête.

Déclarer les valeurs fixes dans `constants` et les valeurs éditables dans
`parameters`. Définir leurs valeurs par défaut dans le YAML. Les surcharges des
manifestes JSON non vides sont refusées. Le schéma `label`/`editor` est décrit
dans la spécification Scrapyfy.

Le catalogue admin expose `metadata`, `has_parameters` et `configuration_error`. Les lignes de services
affichent les tags entre le titre et la description, avec les libellés localisés des filtres configurés.
L’interrupteur indique l’activation ; les badges Activé/Désactivé sont supprimés.
Les boutons d’identifiants et de paramètres sont affichés côte à côte.
Les logos
sont calculés à partir des constantes et paramètres enregistrés, avec leurs dépendances et actions.
Le bouton Options apparaît seulement si des paramètres éditables existent, même pour une source
désactivée. « Rétablir les valeurs par défaut » restaure le brouillon ; « Enregistrer » confirme
et supprime les surcharges égales aux défauts YAML actuels. « Annuler » ne persiste rien.
La sauvegarde et la réinitialisation demandent ensuite le rechargement du runtime existant.

| Opération admin | Méthode HTTP | Contrat |
|---|---|---|
| `service-parameters` | GET | `service_store_id`, `service_id` obligatoires ; renvoie `parameters` avec nom, libellé, description, `default_value`, `value`, `has_override`, `editor` |
| `save-service-parameters` | POST | Même identité et objet `values` ; remplace atomiquement les surcharges après validation des valeurs et des requêtes ; noms inconnus et constantes refusés |
| `reset-service-parameters` | POST | Même identité ; supprime toutes les surcharges du service après validation des défauts |

Les écritures renvoient `{ "reload_required": true }`. Les mêmes opérations sont enregistrées
sur les transports REST et Tauri et utilisent les contrôles d’accès admin existants.
Les paramètres sont enregistrés dans la nouvelle table `arachnea-services-parameters`, dans
`data/arachnea-services.sqlite3`, sans modifier la table d’activation et d’identifiants.

Dans `front/admin-app/public/config.json`, la section optionnelle `service-filters` associe
chaque type de service à une liste de tags de recherche :

```json
{
  "service-filters": {
    "arachnea-stream": [
      {"key": "languages", "label": "services.filters.languages", "value_format": "language"},
      {"key": "geo_countries", "label": "services.filters.geo_countries"},
      {"key": "content_types", "label": "services.filters.content_types",
       "value_labels": {
         "local_tv": "services.contentTypes.local_tv",
         "movies": "services.contentTypes.movies",
         "series": "services.contentTypes.series",
         "documentaries": "services.contentTypes.documentaries"
       }}
    ]
  }
}
```

`label` est une clé de traduction non vide, résolue par la fonction `t()` existante dans
`front/admin-app/public/locales/*.json`. Les traductions intégrées à la configuration et les
libellés littéraux ne sont pas pris en charge. Les options viennent du catalogue complet du groupe ;
les filtres sont locaux, avec OU entre valeurs d’un tag et ET entre tags et recherche textuelle
(identifiant, titre, description). Ils sont réinitialisés lors d’un changement de groupe.

### Activation groupée des services filtrés

À gauche du champ de recherche, une case permet d’activer ou de désactiver tous les services
affichés après application de la recherche et des filtres de métadonnées. Elle est cochée
si tous les services modifiables affichés sont activés et partiellement cochée si seulement
certains le sont. Un clic sur l’état partiel active les services restants. Les services
indisponibles sont exclus et la case est désactivée en l’absence de résultats modifiables
ou pendant une opération. Les groupes et services masqués ne sont pas modifiés.

L’action capture les résultats visibles et ne modifie que ceux dont l’activation doit changer.
Si des identifiants requis manquent, une confirmation liste les services concernés et propose
d’annuler ou d’activer quand même ; aucun service n’est modifié avant cette confirmation.
Les écritures utilisent les opérations unitaires existantes, dans l’ordre, puis la liste est
actualisée. Le premier échec arrête le traitement : les changements déjà confirmés restent
appliqués, sans transaction globale. Le rechargement manuel reste nécessaire comme pour
les interrupteurs individuels.

Les messages de résultat de rechargement et les confirmations de sauvegarde des paramètres,
du mot de passe administrateur, du quota de profils et des identifiants de services proposent
un bouton Fermer. La fermeture masque le message courant ; une opération ultérieure peut
afficher une nouvelle confirmation.

### Disposition des paramètres et des utilisateurs

Les cartes des paramètres occupent au maximum trois colonnes, avec une largeur minimale
cible de 540 px (+50 % par rapport aux 360 px initiaux), et une seule colonne réduite à la
largeur disponible sur petit écran. Elles s’enchaînent de haut en bas dans chaque colonne,
puis dans la suivante, avec 24 px d’espacement, sans alignement sur des lignes communes :
une carte courte ne laisse donc pas de vide imposé par la hauteur d’une carte voisine.
Chaque carte reste entière. La fenêtre dédiée aux paramètres desktop conserve une colonne. Les formulaires et leurs actions de sauvegarde restent identiques.
La page Utilisateurs affiche le bouton Actualiser en haut à droite, à côté du titre,
comme le tableau de bord ; le bouton Ajouter reste dans la carte des comptes utilisateurs.

### Tableau de bord administrateur

L’accueil admin (`/` redirigé vers `/dashboard`) et la connexion réussie ouvrent le tableau
de bord. Une entrée du menu permet d’y revenir. Il affiche une carte cliquable par groupe
de `service-store`, dans l’ordre configuré, avec une icône de serveur à gauche du nom localisé, le nombre de services
activés / le total et un état. Le compteur utilise le champ `enabled` du catalogue admin ;
il ne vérifie pas la disponibilité réseau et ne garantit pas que le runtime a été rechargé.
Le total inclut les sources déclarées dont le YAML ne peut pas être chargé, sans compter
une seconde fois celles déjà présentes dans le catalogue.

La section optionnelle `service-empty-states` de `front/admin-app/public/config.json`
configure le niveau et le message lorsqu’aucun service du groupe n’est activé :

```json
{
  "service-empty-states": {
    "arachnea-stream": {"severity": "error", "label": "dashboard.empty.stream"},
    "arachnea-stream-hoster": {"severity": "warning", "label": "dashboard.empty.hoster"},
    "arachnea-translation": {"severity": "info", "label": "dashboard.empty.translation"},
    "arachnea-proxies": {"severity": "info", "label": "dashboard.empty.proxies"},
    "arachnea-ip-countries": {"severity": "info", "label": "dashboard.empty.ipCountries"}
  }
}
```

Chaque entrée doit désigner un groupe de `service-store`. `severity` est obligatoire
(`error`, `warning` ou `info`) ; `label` est une clé de traduction optionnelle, non vide
si présente. Sans entrée, un groupe vide affiche Info sans message. Dès qu’un service
est activé, l’état est OK et le message est masqué. Les messages fournis signalent
l’absence de streaming, d’hébergeurs ou de traduction ; pour les proxys, l’impossibilité
de contourner la géolocalisation ; pour les pays IP, la nécessité de préciser le code pays
dans les paramètres. Les traductions françaises et anglaises sont fournies.

Deux avertissements distincts apparaissent si aucun mot de passe administrateur permanent
n’est configuré ou si la liste des comptes utilisateurs est vide. Ils renvoient respectivement
aux paramètres et aux comptes utilisateurs. Le bouton Actualiser recharge les trois sources
indépendamment (catalogue, statut admin et comptes). Une lecture échouée affiche une erreur ;
elle ne produit ni faux compteur à zéro ni avertissement d’absence de comptes ou de mot de passe.
Un groupe absent de la réponse est indiqué comme indisponible.

### Types de contenu et libellés des filtres

Le tag multivalué `content_types` est exposé par les API de métadonnées et proposé
comme filtre admin. Les codes sont les mêmes dans le YAML, les réponses API et les filtres.

| Valeur | Libellé français |
|---|---|
| `local_tv` | TV locale |
| `movies` | Films |
| `series` | Séries |
| `documentaries` | Documentaires |

Une source peut combiner plusieurs types de contenu.

Le champ facultatif `value_labels` d’un filtre associe les valeurs à des clés de
traduction `locales/*`, utilisées dans les sélections et
les tags affichés sur les lignes. Sans correspondance, la valeur brute est affichée. Le champ
facultatif `value_format` n’accepte que `language` : il formate les valeurs brutes avec le
libellé partagé `<drapeau> <nom anglais> - <nom natif>`, dans les sélections comme dans les
tags des lignes. Il est déclaré filtre par filtre afin de laisser intacts les codes pays
comme `fr` ou `de`. Les valeurs de langue sont séparées par `, ` dans les tags, au lieu de ` - `.

Les valeurs d’une même métadonnée sont regroupées dans un seul tag, séparées par ` - `
(ou par `, ` pour un filtre de langues), par exemple « Contenu : Films - Séries - Documentaires ».
À partir du breakpoint `md`, chaque combobox occupe deux colonnes de grille, contre quatre
pour la recherche. Sur les petits écrans, les champs restent empilés et occupent toute la
largeur.

### Schéma de persistance des paramètres

`arachnea-services-parameters` contient une ligne par paramètre : clé primaire
`(service_store_id, source_id, parameter_name)` et colonne chaîne `value`.
Sauvegarde et réinitialisation remplacent ce périmètre atomiquement. La table est
ouverte directement, sans migration des anciennes données JSON. Une clé primaire
existante incompatible est refusée, sans conversion ni suppression de lignes.
Les contrats admin et le mécanisme de rechargement sont conservés.
