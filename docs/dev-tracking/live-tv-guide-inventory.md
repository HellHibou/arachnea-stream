# Programme TV — Inventaire de migration du lot 1

Mise à jour lot 4 : les métadonnées sont migrées et les couvertures réelles figurent dans le [bilan du lot 4](live-tv-guide-analysis.md#bilan-du-lot-4). Les six sources sans métadonnées à déplacer conservent leurs déclarations du lot 3.

Historique lot 3 : les 14 sources déclarent maintenant `programs` avec `type: object[]` et `nullable: false`. Les tableaux vides sont garantis par le moteur ; la migration des métadonnées et les guides restent au lot 4. Les tableaux ci-dessous conservent l’inventaire initial du lot 1.

Date : 7 décembre 2026. Lot 1 terminé : contrat figé et inventaire local complet. Aucune migration d'exécution n'est livrée par ce lot.

## Contrat de référence et périmètre

Le contrat normatif figure dans les spécifications Stream [FR, §5.10](../specifications/arachnea-stream-fr.md#510-directs--list_lives-et-get_live) et [EN, §5.10](../specifications/arachnea-stream-en.md#510-live-channels--list_lives-and-get_live). Le [plan validé](live-tv-guide-analysis.md#8-plan-dimplémentation) organise la suite : qualification au lot 2, backend au lot 3, YAML/fixtures au lot 4, chargement frontend au lot 5, présentation au lot 6.

Décisions figées : `programs` obligatoire et éventuellement vide ; `LiveProgram.title` et `start` obligatoires ; `end` absent s'il est inconnu ; instants entiers en secondes Unix ; fenêtre semi-ouverte avec bornes conjointes et sept jours maximum (604800 secondes). Le nom et l'identité de chaîne restent à la racine ; les métadonnées d'émission vont dans `programs[]`. `get_live` conserve `{source, channel}` et les programmes utilisent le `link` de leur chaîne. Le lot 1 n'ajoute ni commande, ni type Rust/Vue exécutable, ni fixture anticipant un comportement non livré.

## Sources existantes : 14 déclarations

Tous les chemins de cette table sont relatifs à `server/services/arachnea-stream/legal-stream/`. Chaque fichier a une fixture homonyme sous `server/crates/arachnea-stream/tests/fixtures/services/arachnea-stream/legal-stream/`. Le lot 4 doit adapter ces **14 YAML et 14 fixtures**, y compris les sources sans grille. Les observations portent sur les mappings locaux, sans nouvelle qualification distante.

| Fichier | Données de chaîne à préserver | Données d'émission et migration à préparer |
|---|---|---|
| `antennereunion-fr.yaml` | `idChannel` → `key/link`, `name` → `title/channel`, images issues des actions d'image de chaîne, tags | Pas de programme extrait ; ajouter `programs: []`. Ne pas transformer le nom de chaîne en émission. |
| `arte-fr.yaml` | `key/link: LIVE`, `channel: ARTE`, URL `/fr/direct/`, source | Le `title` formate actuellement le titre d'émission avec « ARTE en direct — ». Restaurer `title: ARTE` à la racine ; déplacer titre original, `/subtitle`, descriptions courte/longue et images de programme dans `programs[]`. Aucun début n'est extrait actuellement : qualifier une date fiable avant de créer une émission, sinon `[]`. |
| `bouke-be.yaml` | Nom Bouké, `key: bouke`, cible `/direct`, `channel`, `web-link` | `title/alt: Direct` est un libellé de chaîne, pas une émission. L'image OpenGraph de `/direct` n'est pas une preuve de programme : conserver sa présentation de chaîne tant que son sens n'est pas qualifié. Ajouter `programs: []`. |
| `canalzoom-be.yaml` | Nom Canal Zoom, `key: canalzoom`, cible et URL `/direct`, `channel` | Image OpenGraph de page live à conserver comme présentation de chaîne tant qu'elle n'est pas identifiée comme émission ; aucun créneau extrait, `programs: []`. |
| `francetv.yaml` | `/channel/label` ou `/partner/label` → `title/channel`, chemins → `key/web-link`, `si_id` → `link` | `/program/label` (repli `/title`) actuellement dans `title/alt` devient titre d'émission ; descriptions et images de programme suivent. Qualifier les replis `/description` et `/images` avant déplacement : leur nom seul ne suffit pas. Aucun horaire extrait dans cette query ; ajouter les débuts vérifiés ou conserver `[]`. Garder les partenaires uniquement avec une cible de lecture valide. |
| `ln24-be.yaml` | LN24, `key/link: ln24`, URL `/en-direct` | `.show-name-fallback` → titre d'émission ; image `.current-show` → imagette ; `.current-slot` → débuts/fins actuellement dans `release-date/expire`. Ces valeurs sont seulement des heures `h` : qualifier date, fuseau et passage à minuit avant conversion ; sans début fiable, `[]`. |
| `m6play-fr.yaml` | `/service_display/title` → titre de chaîne ; `code_url` → `key`, conversion `m6→M6`, `w9→W9`, `6ter→6T`, `gulli→gulli` → `link`, URL live | `/title` actuellement dans `title/alt`, `/description`, `/display_image` et horaires `diffusion_*` sont ceux de l'émission. Déplacer et convertir avec `Europe/Paris` ; ne pas réutiliser le texte sans offset de `actions_extract_release_date`. Qualifier séparément les logos de chaîne. |
| `rmcbfmplay-fr.yaml` | Ancre `live_entries` : `/id` → `key/channel` et URL BFF `link`, URL publique ; vérifier que `/titre` fournit le nom de chaîne | `/background_image/alt`, `/description`, `/background_image/url` peuvent décrire la carte ou l'émission : qualification sémantique nécessaire, pas de déplacement automatique. Aucun début extrait ; conserver la présentation de chaîne confirmée et `[]` en l'absence de programme exploitable. |
| `rtbf-auvio-be.yaml` | `/channelLabel` pour le nom de chaîne lorsqu'il est disponible ; `/path` normalisé reste la cible live, `/assetId` ou `/streamId` reste la clé existante | `/title`, `/subtitle`, illustrations et `scheduledFrom/scheduledTo` décrivent le contenu diffusé à qualifier ; déplacer les métadonnées d'émission et convertir les dates originales sans perdre l'offset. Distinguer chaîne linéaire et direct événementiel : ne pas inventer un nom/cible de chaîne et conserver l'accès aux événements hors liste. |
| `rtlplay-be.yaml` | Identité `channelSeoKey` normalisée, `channel-id`, URL live et six compléments statiques ; nom/logo de chaîne à qualifier depuis les teasers | Ancre `live_entries` : `/title`, `/name`, description, `editorialByline`, labels (année, durée, diffusion, saisons, genre), images teaser/hero/title-art sont mélangés. Qualifier chaque niveau ; ne pas supposer que `titleArtImageUrl` est un logo de chaîne. Convertir `startsAt/endsAt` originaux, pas les dates tronquées à la journée. Préserver les six entrées statiques avec `programs: []`. Ancre également utilisée par `load_home` : isoler le mapping de liste pour préserver ce contrat. |
| `telemb-be.yaml` | Nom Tele MB, `key: telemb`, cible/URL `/direct`, `channel`, libellé alternatif « Direct » | Image OpenGraph de page live : même réserve que Bouké ; aucun programme extrait, `programs: []`. |
| `telesambre-be.yaml` | Nom Télésambre, `key: telesambre`, cible/URL `/direct`, `channel`, libellé alternatif « Direct » | Image OpenGraph de page live : même réserve que Bouké ; aucun programme extrait, `programs: []`. |
| `tf1-fr.yaml` | `/live/liveChannel/label` → `title/channel`, `streamId` transformé par `actions_live_channel_id` → `key/link`, slug → URL live | `/live/title`, `liveDecoration/description`, `startAt/endAt` et images de décoration sont les données d'émission ; déplacer et convertir les instants originaux en secondes. Vérifier la nature du repli `/image` ; ne jamais remplacer la cible par l'UUID de programme. |
| `tv5mondeplus-fr.yaml` | Quatre entrées statiques : clés, noms, URLs HLS `link`, URLs publiques, descriptions éditoriales et images/logos de chaîne | Les descriptions actuelles décrivent bien les chaînes ; les conserver. Ajouter `programs: []` à chaque entrée, sans créer de fausse émission. |

`mewatch-sg.yaml` ne déclare pas `list_lives` ni `get_live` : son ajout reste différé après le repli du lot 4. Aucune fixture homonyme n’existe dans le dépôt actuel ; elle ne doit pas être annoncée comme disponible. Le lot 4 conserve l’absence de capacités live après le nouveau 403 de résolution vidéo. Les autres sources sans `list_lives` ne produisent aucune liste à migrer ; le défaut générique `programs: []` doit toutefois couvrir les futurs producteurs.

Points transversaux : conserver `source`, `link`, `web-link` et les logos vérifiés ; ne pas prendre un identifiant d'émission pour une identité de chaîne. Les sources sans début fiable peuvent déplacer des métadonnées seulement lorsqu'un programme exploitable est établi ; sinon elles gardent la chaîne avec un tableau vide. La qualification sémantique restante ne constitue pas un fournisseur déjà intégré.

## Producteurs, transports et consommateurs

Les chemins suivants constituent la liste des fichiers à migrer ou à vérifier, en plus des YAML/fixtures ci-dessus.

| Fichier ou groupe | État actuel et action prévue |
|---|---|
| `server/crates/arachnea-stream/src/stream_scraper.rs` | `ListLivesRequest {}` ; ajouter les bornes et leur validation au lot 3. `GetLiveRequest` conserve sa cible. |
| `server/crates/arachnea-stream/src/reloadable_stream_scraper.rs` | Le contrôleur ignore l'entrée de `list_lives` et appelle la façade sans fenêtre ; transmettre les bornes au lot 3. Enregistrement partagé REST/Tauri, pas de second endpoint spécifique au guide. |
| `server/crates/arachnea-stream/src/stream_scraper/catalog.rs` | Query agrégée, injection de `source`, `FullCache` et ETag ; transmettre la fenêtre résolue, préserver erreurs et validateurs au lot 3. Aucun façonnage propre à un diffuseur ici. |
| `front/public-app/src/services/rustify/live.ts` | Seul appel frontend direct à `list_lives`, avec `{}`, normalisé en `MediaItem[]` ; normaliser les types dédiés et la fenêtre au lot 5, garder `liveTargetMediaItem` pour les routes hors liste. |
| `front/public-app/src/services/rustify/index.ts` | Réexport du service : adapter si l'API interne de chargement évolue au lot 5. |
| `front/public-app/src/services/rustify/media.ts` | `normalizeMediaItem` lit les champs racine `title/alt`, images, description, `release-date/expire` ; conserver son contrat pour les autres catalogues, utiliser l'adaptateur live au lot 5. |
| `front/public-app/src/types/media.ts` | `MediaItem` et `LiveSelectionTarget` utilisés par le lecteur ; définir les types de guide sans modifier l'identité de lecture au lot 5. |
| `front/public-app/src/components/LiveEntryDetails.vue` | Seul appelant de `listLiveMediaItems`, chargement/liste/sélection et métadonnées du lecteur ; migrer vers guide aux lots 5–6, préserver protections contre réponses périmées et sélection. |
| `front/public-app/src/services/rustify/apiClient.ts` | Transport agrégé et cache conditionnel génériques ; vérifier que paramètres de fenêtre et contexte figurent dans les clés, conserver erreurs partielles aux lots 3/5. |
| `front/public-app/src/views/LivesView.vue`, `src/router/routePayloads.ts`, `src/services/mediaRouting.ts`, `src/App.vue` (même application) | Consommateurs indirects de la cible live et de sa présentation ; vérifier routes restaurées, événements et `{source, channel}` aux lots 5–7, sans réécriture de routage. |
| `front/public-app/src/components/entry-details/EntryDetailsCatalogSection.vue` | Présente actuellement les cartes de chaîne ; remplacer son utilisation dans la vue live au lot 6 sans refondre le catalogue générique. |

Les composants `LiveTvGuide.vue`, `LiveTvChannelRow.vue`, le composable `useLiveTvGuide.ts` et les traductions FR/EN sont les ajouts/adaptations prévus aux lots 5–6, pas des consommateurs existants oubliés. Aucun appel direct supplémentaire trouvé dans l'administration ou les applications hôtes ; celles-ci passent par le contrôleur partagé.

## Fixtures et contrôles existants

Les 14 fixtures homonymes déclarent chacune la capacité `list_lives` et un step `operation: list_lives`. Ce sont des scénarios de vérification des sources distantes, pas des captures JSON d'une grille. Les 14 scénarios existants déclarent désormais le type tableau de `programs`. Leur adaptateur commun vérifie aussi les champs temporels entiers, titres, ordre, identités et absence des anciennes représentations horaires. Les captures et appels manuels du lot 4 complètent ces assertions sans créer de scénarios supplémentaires.

| Fichier | Dépendance à migrer ou vérifier |
|---|---|
| `server/crates/arachnea-stream/tests/support/source_checks.rs` | Déclaration `Operation::ListLives`, schéma d'inputs et validation : la liste n'accepte aujourd'hui aucune entrée ; mettre en cohérence avec la fenêtre si les scénarios existants l'utilisent. |
| `server/crates/arachnea-stream/tests/support/source_checks/execution.rs` | Appel Rust direct `scraper.list_lives(context)` ; adapter à la signature du lot 3 en conservant la fenêtre par défaut. |
| `server/crates/arachnea-stream/tests/support/source_checks/schema.rs` | Scénarios existants : entrée vide acceptée et `query_url` rejeté pour `list_lives` ; conserver ces garanties et adapter les assertions affectées par le nouveau schéma. |
| `server/crates/arachnea-stream/tests/support/source_checks/runner.rs` | Traitement de la liste parmi les opérations de collection ; vérifier la cohérence des compteurs et contrôles du résultat enrichi. |
| `server/crates/arachnea-stream/tests/support/source_checks/report.rs` | Rapport générique, pas d'appel spécifique ; vérifier le rendu des erreurs/validations existantes si leur contenu évolue. |

Aucune fixture frontend dédiée à `list_lives` trouvée. Aucun instant ni créneau synthétique n'est ajouté dans ce lot.

## Documentation et vérification du lot

- `docs/specifications/arachnea-stream-fr.md` et `arachnea-stream-en.md` : §5.10 et paramètres des queries alignés sur le contrat cible avec statut d'exécution explicite.
- `docs/specifications/arachnea-stream-source-checks-fr.md` et `arachnea-stream-source-checks-en.md` : le tableau « aucune entrée » décrit encore le runner actuel ; ajouter un renvoi vers la migration, puis adapter avec le runner.
- `server/crates/arachnea-stream/README.md` et `front/public-app/README.md` : le parcours `list_lives`/`get_live` décrit l'exécution actuelle ; actualiser avec les lots livrant le guide, conserver les garanties sur routes/événements.
- `docs/dev-tracking/live-tv-guide-analysis.md`, `docs/TODO.md`, `CHANGELOG.md` : marquer le seul lot 1 terminé, laisser les lots 2–7 ouverts.

Inventaire obtenu par recherche de `list_lives`, `ListLivesRequest`, `ListLives`, `listLiveMediaItems` et des cibles live dans le dépôt, y compris les fichiers cachés hors Git/dépendances, puis lecture des 14 queries et de leurs ancres. Vérifier la bijection entre les 14 sources et les 14 fixtures ainsi que les liens locaux et `git diff --check`. Aucun test de code ni accès fournisseur n'est requis pour ce lot documentaire ; les vérifications d'exécution restent celles des lots suivants.
