# Spécification de rédaction YAML arachnea-stream-hoster

Déclarer `service_types: [arachnea-stream-hoster]` à la racine du YAML.
L’inventaire `services/services.json` importe les manifestes de groupes existants ;
les types explicites déterminent l’inscription indépendamment du répertoire.
Un ancien YAML sans ce champ hérite du groupe de la branche configurée. Les règles
de découverte, d’identité et de services multitypes figurent dans la
[spécification commune](arachnea-scrapyfy-fr.md#16-inscription-des-services-servicesjson).

## 1. Responsabilité et prérequis

Ce groupe reconnaît les pages de lecteurs vidéo externes et extrait les flux
lisibles. Il ne fournit ni catalogue, ni recherche, ni saisons, ni listes
d'épisodes. Le YAML du catalogue émet un descripteur de lecteur ; ce groupe
résout sa cible.

Consulter [la spécification YAML commune](arachnea-scrapyfy-fr.md) pour les champs
de collection, HTTP, entrées, actions, sous-requêtes, prétraitements et
post-traitements. Consulter [la spécification stream](arachnea-stream-fr.md) pour
les descripteurs de lecteurs et les métadonnées publiques de lecture. Ces documents
contiennent le contrat de rédaction ; aucune recherche dans les sources n'est
nécessaire.

Placer une collection par hébergeur dans `server/services/arachnea-stream-hoster/`.
Inscrire son fichier dans le `services.json` du dossier :

```json
[{"path":"example-hoster.yaml","enabled":true}]
```

Ajouter au tableau existant sans remplacer les autres hébergeurs. L'ordre du
manifeste définit la priorité de résolution. Les ID de collection doivent être
uniques dans le groupe. Une collection doit avoir `resolve_stream` et au moins
une reconnaissance utilisable pour être sélectionnée. Chaque reconnaissance est
facultative individuellement ; les omettre toutes les deux rend la collection
inaccessible par le résolveur générique.

## 2. Appelant et entrées des opérations

Un catalogue peut produire ce descripteur JSON de lecteur avec des entrées YAML :

```json
{"name":"Example host","resolver":"stream-resolver",
 "target":"https://player.example.org/embed/123"}
```

La forme objet historique équivalente utilise `resolver > kind: stream-resolver`
et `resolver > target_id: <URL du lecteur>`. La cible doit utiliser HTTP(S).

`query_url` est un alias de l’URL cible, aussi après les redirections de la phase
HTML. Il reste distinct du champ déclaratif `query_url` de la requête, qui peut
viser un autre point d’entrée API sans écraser cette entrée runtime.

| Requête | Type conseillé | Entrées | Sortie utile obligatoire |
|---|---|---|---|
| `can_resolve_url` | `static` | `url`, `query_url`, `origine` | Scalaire `resolver` non vide si l'URL correspond |
| `can_resolve_html` | `static` ou `html` | `url`, `query_url`, `origine`, `html` | Scalaire `resolver` non vide si le document correspond |
| `resolve_stream` | `html`, `json` ou `text` | `url`, `query_url`, `origine` ; `html` seulement pendant le repli HTML | Une ligne contenant `streams` ou un `error_message` terminal |

`url` est la cible originale pour la reconnaissance et l'extraction directes,
puis l'URL finale après redirections pour la reconnaissance et l'extraction HTML.
`origine` s'écrit volontairement ainsi : schéma, nom d'hôte et port facultatif,
sans chemin final. `html` est le document récupéré, pas une URL. Les paramètres
communs `service_*` et `{source}` sont aussi disponibles. Ne pas supposer la
présence de paramètres de recherche ou pagination du catalogue. L'application
fournit son chemin de proxy public lorsqu'il est configuré ; ne pas coder en dur
son nom d'hôte ou son port.

La reconnaissance vérifie **seulement qu'une ligne contient une valeur `resolver`
non vide**. Cette valeur ne choisit pas un autre service ; émettre `{service_id}`
pour la clarté. Une regex sans correspondance ne doit produire aucune valeur,
pas la chaîne `false`, qui est non vide et provoquerait une reconnaissance.
Reconnaître un nom d'hôte précis ou une signature distinctive du document.
Ne pas reconnaître toute page HTML contenant une balise générique `<video>`.

## 3. Ordre de résolution et échecs

1. Parcourir les hébergeurs actifs dans l'ordre du manifeste. Exécuter
   `can_resolve_url` ; une reconnaissance absente ou négative saute l'extraction
   directe pour cet hébergeur.
2. En cas de reconnaissance positive, exécuter `resolve_stream` avec une requête
   réseau. Seule la première ligne de sortie est consommée. Un flux utilisable
   est retourné immédiatement. Une ligne absente ou un flux vide fait continuer
   avec l'hébergeur suivant. Un échec technique direct n'arrête pas seul la recherche.
3. Si aucune extraction directe ne réussit, récupérer la page pour la détection
   HTML partagée. Exiger un statut HTTP de réussite, `Content-Type: text/html`
   (les paramètres comme charset sont acceptés) et un corps d'au plus 1 Mio
   (1 048 576 octets). La limite de redirections HTTP est 16. Les affectations
   littérales simples `window.location.href = "..."` sont suivies avec des
   récupérations HTTP bornées ; cette détection n'exécute pas de JavaScript arbitraire.
4. Parcourir les requêtes `can_resolve_html` dans l'ordre du manifeste, avec l'URL
   finale et le HTML récupéré. La première reconnaissance positive choisit
   l'extracteur. Pour une requête HTML, déclarer `input_html: "{html}"` dans la
   reconnaissance et l'extraction si elles doivent réutiliser le corps. Sans ce
   champ, une requête HTML peut récupérer à nouveau la page. Les requêtes JSON/text
   ne prennent pas en charge ce champ de réutilisation HTML.
5. Si l'extracteur choisi par HTML échoue ou ne produit aucun flux, retourner une
   erreur ; ne pas essayer le service reconnu suivant. La reconnaissance doit
   être précise.
6. Si la récupération partagée réussit sans reconnaissance HTML, retourner un
   repli iframe contenant `embed-link` et `web-link`, tous deux égaux à la cible
   originale. Les erreurs de récupération partagée (statut, type, taille, limite
   de redirections ou transport) retournent des erreurs, pas ce repli.

Un `error_message` non vide sur la première ligne d'extraction est prioritaire
sur `streams` dans les deux phases et arrête la résolution. L'utiliser pour
une erreur métier confirmée, telle qu'une vidéo supprimée. Une valeur vide ou
absente n'a pas d'effet terminal. Ne pas produire une erreur permanente parce
qu'un sélecteur facultatif n'a rien trouvé.

## 4. Schéma du flux extrait

Ces champs appartiennent à la première ligne de `resolve_stream`, avant que
l'application enveloppe le résultat et applique le proxy. Utiliser exactement
les noms avec soulignements indiqués.

| Champ | Type de sortie YAML | Obligatoire / signification |
|---|---|---|
| `streams` | `object[]` | Variantes non vides obligatoires ; aucun identifiant |
| `streams > url` | `string` | URL média absolue obligatoire |
| `streams > type` | `string` | Format canonique obligatoire : hls, dash, mp4, webm ou ogg |
| `streams > quality`, `streams > lang` | `string` | Qualité et langue facultatives |
| `streams > stream_headers` | `object` | En-têtes amont internes propres à la variante |
| `streams > license_url`, `streams > license_headers` | `string`, `object` | Licence et en-têtes DRM facultatifs propres à la variante |
| `storyboard_vtt_url`, `storyboard`, `storyboard_video` | `string`, `object` | Métadonnées communes des miniatures |
| `chapters`, `subtitles` | `object[]` | Chapitres et sous-titres externes communs |
| `title`, `image/title > link` | `string` | Titre/image facultatifs du player |
| `error_message` | `string` | Erreur métier terminale facultative, prioritaire sur le flux |

La qualité des variantes utilise `quality` (SD, HD ou 1080p, par exemple).
L’ancien champ de variante `label` n’est plus accepté ; les libellés des
sous-titres et des lecteurs sont des champs distincts.

Seul le contrat structuré est accepté. Aucun alias de compatibilité `stream_url`,
`manifest_type`, `stream-url` ou `manifest-type`. `embed-link` seul ne produit pas
un flux vidéo extrait. Les variantes invalides sont ignorées ; il faut au moins
une variante utilisable. Chapitres et sous-titres communs sont lus au même niveau que `streams`. L’ancien
objet `stream` n’est plus accepté.
Utiliser `zip_fields` pour matérialiser les champs alignés avant conversion.

Utiliser `resolve_url` pour rendre les résultats relatifs absolus. Les en-têtes
média sont internes : ils sont intégrés aux requêtes proxy et omis du JSON public.
Le convertisseur ajoute `Referer: <URL source courante>` si la clé exacte
`Referer` est absente. La casse des noms de ce dictionnaire est préservée ; écrire
`Referer` de façon cohérente. `request_headers` configure la requête de la page
lecteur ; `stream_headers` configure les requêtes média ultérieures. Leurs portées
sont différentes.

L'application applique le proxy aux URL média lorsque son point d'entrée public
est configuré. Utiliser `resolve_url` avec `proxy: true` pour les images,
sous-titres ou miniatures qui nécessitent le proxy, avec leurs `proxy_headers`.
Pour les redirections et remplacements spécifiques, `resolve_url` accepte aussi
`proxy_follow_redirects` et `proxy_replace_all` ; leur syntaxe complète figure
dans la spécification commune. Examiner les URL produites sans ajouter un second
préfixe proxy manuellement.

Les parcours catalogue `scraper-query` et générique `stream-resolver` partagent
l’exécution de la source sélectionnée : paramètres, requête, erreurs terminales,
validation, conversion et proxy. La reconnaissance des candidats reste dans cette
façade hébergeur. Un échec technique peut laisser essayer un autre candidat direct ;
un `error_message` YAML non blanc reste terminal.

Pour les enfants HLS nécessitant des en-têtes et options proxy, envelopper le manifeste
avec l’action existante `resolve_url`, `proxy: true`, `proxy_headers` et
`proxy_replace_all`. Une règle ciblant les lignes d’URL absolues et les attributs
`URI` entre guillemets peut utiliser `{proxy_inherited}` dans son remplacement pour
transmettre ces options aux enfants. Les enfants relatifs restent sous le chemin proxy.
Les URL média déjà enveloppées dans le YAML conservent leurs options sans second
préfixe ; les autres URL média doivent être HTTP(S). Aucun champ résultat supplémentaire
n’est nécessaire.

L’unique YAML social-stream YouTube déclare les rôles catalogue et hébergeur, activés
par défaut. Le prédicat statique partage le validateur d’identifiant vidéo de
l’extraction native : watch, youtu.be, shorts, embed, formes live et embeds nocookie
sont reconnus. Chaînes, liens de playlist seule, hôtes ressemblants et identifiants
invalides sont rejetés. La reconnaissance ne fait aucun appel HTTP ; les contenus
live restent refusés par la validation de la réponse du lecteur natif. YouTube configure
la réécriture HLS héritée avec `resolve_url`. Ses lecteurs catalogue conservent `scraper-query`,
indépendamment de l’activation du rôle hébergeur.

Le traitement frontend des trailers reste indépendant du fournisseur : utiliser
le flux ou `embed-link` retourné avec le lecteur générique. Pour permettre un repli
iframe après échec, le producteur fournit une cible intégrable stable dans son
descripteur ; le front ne convertit pas les URL de page fournisseur. Le repli exige
une confirmation hors mode `safe` ; les fonds décoratifs conservent la vidéo native
ou l’image. Déployer ensemble backend, inventaire complet et frontend reconstruit,
en conservant les activations enregistrées. Le [bilan de qualification](../dev-tracking/youtube-native-trailers-multi-service-analysis.md#6-qualification-de-livraison--18-décembre-2026)
distingue les contrôles Chrome authentifiés des vérifications restantes : Tauri,
son audible, expiration des URL signées et réseau du déploiement.

### Métadonnées de sprite

| Enfant de `storyboard` | Type | Règles |
|---|---|---|
| `url` | `string` | URL non vide obligatoire ; `link` est un alias ; peut contenir le littéral `{index}` |
| `columns`, `rows` | `number` | Entiers positifs obligatoires |
| `width`, `height` | `number` | Dimensions positives facultatives d'une miniature ; déduites par le lecteur si absentes |
| `first_page_index` | `number` | Entier non signé facultatif ; le lecteur utilise 0 par défaut |
| `index_padding` | `number` | Largeur positive facultative de remplissage par zéros du `{index}` substitué |
| `interval` | `number` | Secondes positives facultatives entre les miniatures |

Une grille obligatoire absente, une URL vide ou une grille/dimension nulle fait
ignorer le storyboard. Préserver le littéral `{index}` pour le lecteur ; ce
n'est pas un paramètre du service. Sans `interval`, le lecteur le déduit de la
durée et de la grille. `storyboard_vtt_url` est prioritaire ; les métadonnées de
sprite servent de repli si le chargement ou l'analyse VTT échoue. Le rendu VTT
actuel prend en charge un sprite unique avec des cellules uniformes.

### Métadonnées de storyboard vidéo

`storyboard_video` est un objet générique commun aux variantes de lecture :

| Enfant | Type | Règles |
|---|---|---|
| `url` | `string` | URL HTTP(S) obligatoire d'une vidéo de prévisualisation navigable et décodable par le navigateur |
| `width`, `height` | `number` | Dimensions entières positives facultatives en pixels ; aucune résolution fixe |

La vidéo de prévisualisation partage les positions temporelles du contenu en
secondes. Le lecteur recherche les images sans lire la vidéo ni activer son son.
Les storyboards VTT/images restent prioritaires ; la vidéo sert si aucune
métadonnée d'image exploitable n'est disponible. Les dimensions absentes sont
lues dans `videoWidth`/`videoHeight` ; une dimension déclarée seule est complétée
selon le ratio réel du fichier. Les images sont contenues dans l'aperçu adaptatif
existant avec une échelle uniforme, sans recadrage ni déformation, même si les
dimensions déclarées diffèrent du ratio réel. La recherche est bornée à la durée
de l'aperçu et les déplacements rapides sont regroupés. Le changement de source
et la destruction du lecteur annulent les opérations et libèrent les ressources.
Le téléchargement d'un storyboard vidéo seul conserve son fichier original.

Le YAML expose cet objet à côté de `streams`, jamais comme variante de lecture.
Le résolveur générique applique le proxy avec les en-têtes de la première
variante, sa localisation et sa politique TLS, sans réécriture HLS. Une URL
invalide est ignorée ; les dimensions facultatives invalides sont omises pour
permettre leur déduction depuis le fichier.

```yaml
- name: storyboard_video
  type: object
  select: first
  pointer: /preview
  entries:
    - name: url
      type: string
      pointer: /url
    - name: width
      type: number
      pointer: /width
    - name: height
      type: number
      pointer: /height
```

### Sous-titres externes

Chaque élément `subtitles` contient `link` obligatoire et `lang` et `label`
facultatifs, tous de type chaîne. Utiliser une URL HTTP(S) ou de proxy applicatif
servant du WebVTT lisible par le navigateur. Les liens vides ou invalides sont
ignorés. Les valeurs facultatives vides sont omises ; les codes de langue sont
préservés. Une liste vide est omise du JSON public. Appliquer le proxy aux pistes
qui exigent des en-têtes ou ne sont pas directement accessibles au navigateur.
Aucune piste externe n'est activée par défaut.

## 5. Exemple HTML complet avec reconnaissance d'URL

Ce fichier complet illustre l'extraction d'un hébergeur HTML hypothétique.
Adapter ses sélecteurs et son domaine au fournisseur réel ; ce n'est pas une
source en ligne.

```yaml
id: example-hoster
service_types: [arachnea-stream-hoster]
title: Example hoster
description:
  en: "Extracts HTML5 media from the example host."
http:
  mode: direct
queries:
  - name: can_resolve_url
    scraper_type: static
    entries:
      - name: resolver
        type: string
        value: "{url}"
        actions:
          - type: regex_find_all
            pattern: '^https?://player\.example\.org/embed/'
            format: "{service_id}"

  - name: resolve_stream
    scraper_type: html
    base_url: "{url}"
    query_url: "{url}"
    row_selector: html
    request_headers:
      - name: Referer
        actions:
          - type: format_text
            argument: "{url}"
    entries:
      - name: streams > url
        type: string[]
        selector: "video source[src]"
        actions:
          - type: get_attribut
            argument: src
          - type: resolve_url
      - name: streams > type
        type: string
        select: first
        actions:
          - type: format_text
            argument: mp4
      - name: title
        type: string
        select: first
        selector: title
        actions:
          - type: get_text
      - name: streams > stream_headers > Referer
        type: string
        select: first
        actions:
          - type: format_text
            argument: "{url}"
    post_process:
      - type: zip_fields
        source: "streams"
        values_field: url
```

## 6. Ajouter la reconnaissance du contenu sans autre récupération du lecteur

Ajouter cette requête à la liste `queries` du fichier précédent :

```yaml
  - name: can_resolve_html
    scraper_type: static
    entries:
      - name: resolver
        type: string
        value: "{html}"
        actions:
          - type: regex_find_all
            pattern: 'data-player-engine="example-hoster"'
            format: "{service_id}"
```

Ajouter aussi `input_html: "{html}"` à la requête HTML `resolve_stream`, ainsi
que cette valeur par défaut de collection avant `queries` :

```yaml
constants:
  - name: html
    value: ""
```

En mode direct, aucune entrée `html` n'est fournie ; la valeur vide conserve le
GET ordinaire. Sans cette valeur par défaut, l'absence de `{html}` est une erreur.
Pendant le repli HTML, le corps non vide fourni remplace le défaut et le GET.
Pour reconnaître le contenu avec des sélecteurs, utiliser une requête HTML avec
`base_url: "{url}"`, `query_url: "{url}"`, `input_html: "{html}"`, un
`row_selector` précis et un champ `resolver` construit avec `format_text`.

## 7. Liste de contrôle de rédaction

1. Confirmer que la cible est une page de lecteur, pas un catalogue ou un manifeste.
2. Inscrire l'hébergeur et vérifier activation et priorité.
3. Reconnaître précisément ; vérifier aussi une URL et un document sans correspondance.
4. Pour la reconnaissance du contenu, réutiliser explicitement le HTML et tenir
   compte de l'URL finale après redirections.
5. Extraire une ligne unique avec toutes les URL média candidates dans `streams`.
6. Séparer les en-têtes de page et de média. Vérifier l'accès au manifeste, aux
   segments, sous-titres et sprites selon les cas.
7. Vérifier qu'une vidéo supprimée produit une erreur utile sans transformer
   l'absence ordinaire d'un champ facultatif en erreur terminale.
8. Valider séparément le chargement YAML, le JSON extrait et la lecture réelle.
   Une validation syntaxique ou de schéma ne prouve pas qu'un hébergeur fonctionne.

## 8. Résolution en plusieurs étapes

Un résolveur peut combiner des sous-requêtes YAML et des actions `exec_js` isolées
si l’extraction nécessite plusieurs requêtes ou transformations. Par exemple, un
hébergeur fictif peut retourner un document intermédiaire contenant une URL média
temporaire. Résoudre cette URL par rapport à la bonne origine de réponse et
n’émettre que les champs normalisés de lecture.

Borner le nombre de requêtes et l’exécution des scripts selon les limites de la
spécification commune. Valider les réponses intermédiaires et les expirations
avant utilisation ; une donnée absente ou un budget épuisé ne doit pas produire
un flux apparemment utilisable. Exclure les jetons temporaires et champs de calcul
des résultats publics et des journaux. Utiliser uniquement les capacités décrites
pour le moteur HTTP/JavaScript choisi. Conserver l’authentification des requêtes,
les en-têtes média et le proxy des ressources auxiliaires dans leurs périmètres
respectifs, comme décrit aux sections 3–4.
