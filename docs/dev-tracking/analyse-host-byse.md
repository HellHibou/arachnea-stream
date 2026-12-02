# Analyse du hoster Byse et migration du moteur JavaScript

**Mise à jour :** 2 décembre 2026.

**URL de l’analyse initiale :** https://lukefirst.lol/e/ztwuh0ypemxk

**Lien qualifié lors de l’ajout du résolveur :** https://kaydendown.lol/e/3k36rt11sl5l

Le résolveur actuel fournit un flux HLS natif ; la difficulté restante est son
temps de calcul dans Boa. Les métadonnées et noms de bundles relevés ci-dessous
sont des observations de l’analyse initiale, pas des constantes de configuration.

## Plateforme

- **Nom** : Byse Frontend
- **Type** : Site d'hébergement vidéo
- **Base URL** : https://lukefirst.lol
- **Type de page** : Embed (intégration)
- **Description** : SPA React (React 18.3.1) qui charge le contenu via API, en mode intégration vidéo

## Route

- **Pattern** : `/e/:code`
- **Code** : `ztwuh0ypemxk`

## Vidéo

| Champ | Valeur |
|-------|--------|
| ID | 59194374 |
| Code | ztwuh0ypemxk |
| Titre | Star Trek Strange New Worlds S04E05 MULTi 1080p WEB H264-SUPPLY-1 |
| Poster | https://img-place.com/ztwuh0ypemxk.jpg |
| Description | uploaded with File Uploader (z-o-o-m.eu) |
| Date de création | 2026-08-20T08:13:52Z |
| Propriétaire privé | false |
| URL frame embed | https://dismz4n3wp6xnr3.org/{prefix}/{code} (préfixe variable) |
| Cache | hit |

## Paramètres d'accès

- **Premium uniquement** : non
- **Téléchargement autorisé** : oui
- **Pays autorisés** : Tous
- **Pays bannis** : Aucun
- **Domaine embed autorisé** : (vide)
- **Sous-titres** : autoplay désactivé, langue "Select"
- **Audio autoplay** : non
- **Bouton de téléchargement** : non
- **Accès VPN désactivé** : non
- **Accès proxy résidentiel désactivé** : non
- **Mode publicités** : "0" (lecture et téléchargement)
- **Captcha requis** : oui
- **Cache** : hit

## Endpoints API

| Endpoint | Description |
|----------|-------------|
| `/api/videos/{code}/embed/details` | Métadonnées de la vidéo (public, sans auth) |
| `/api/videos/{code}/embed/settings` | Paramètres de lecture (public, sans auth) |
| `/api/videos/{code}/embed/playback` | Configuration de lecture (chiffrée) |
| `/api/videos/{code}/embed/captcha` | Démarrage captcha (proof-of-work) |
| `/api/videos/{code}/embed/captcha/verify` | Vérification du captcha |
| `/api/videos/{code}/embed/captcha/image` | Captcha par tuiles d'images |
| `/api/videos/access/challenge` | Obtention du nonce à signer (attestation) |
| `/api/videos/access/attest` | Attestation d'empreinte (signature ECDSA P-256) |
| `/api/videos/{code}/embed/view` | Compteur de vues (chiffré) |
| `/api/videos/{code}/embed/heartbeat` | Heartbeat de lecture |
| `/api/videos/{code}/embed/timeslider` | Miniatures de la timeline |
| `/api/videos/{code}/embed/downloads` | Options de téléchargement |
| `/api/videos/stream/{token}` | Flux vidéo direct (token du flux de téléchargement) |

## Notes de sécurité

- La lecture nécessite un captcha (preuve de travail) **et** une attestation d'empreinte
  navigateur avant d'obtenir la configuration de lecture.
- Les en-têtes `X-Embed-Origin`, `X-Embed-Referer` et `X-Embed-Parent` sont envoyés pour
  l'anti-leech ; leur nécessité dépend de la politique du domaine et de la vidéo.
- Les événements de vue sont chiffrés en AES-GCM avec un jeton d'attestation d'empreinte.
- La reCAPTCHA est activée pour les téléchargements (clé de site fournie par le serveur).
- Le téléchargement passe par un countdown + token : `di(code, { quality, countdownToken })`
  → `{ token }` → `window.open('/api/videos/stream/' + token)` (nécessite le contexte
  navigateur : attestation + captcha).

## Architecture SPA

La page embed est un shell React vide (`<div id="root">`, bootstrap `video-embed-mode`) qui
charge ensuite ses bundles :

| Asset | Rôle |
|-------|------|
| `/assets/index-DocunfmE.js` | Bundle principal (shell, routing `/e/:code`) |
| `assets/videoPagesBundle-Bgi0QmPo.js` | Page vidéo / player (`aa`, `us`) |
| `pow-DEJGtdh2.js` | Solveur PoW (hash personnalisé) — script **externe**, pas en inline |
| `/player/jw8_26/jwplayer.js` | Lecteur JW Player 8 (chargé à la demande) |

- **Player** : le composant `aa` reçoit `sources[]` en props React puis appelle
  `B.setup({ playlist: [{ image, sources, tracks }], hlshtml: true, androidhls: true })`.
- **Déchiffrement** : AES-GCM via WebCrypto (`crypto.subtle`) / noble-ciphers, directement
  dans le bundle (`/*! noble-ciphers - MIT */`).
- **Cache clearance** : `localStorage` sous `byse:captcha-clearance:*` ; viewer_id sous
  `byse_viewer_id`.
- **Frame CDN** : `embed_frame_url` pointe vers `https://dismz4n3wp6xnr3.org/{prefix}/{code}`
  qui sert la **même** application « Byse Frontend » avec le même niveau de protection
  (pas de raccourci exploitable).

## Attestation d'empreinte (détails)

L'attestation est un schéma de signature **ECDSA P-256** dont la validité est **vérifiée
côté serveur** (tests effectués) :

| Étape | Méthode / URL | Corps / sortie |
|-------|---------------|----------------|
| 1 | `POST /api/videos/access/challenge` | → `{ nonce }` |
| 2 | `POST /api/videos/access/attest` | `{ viewer_id, device_id, challenge_id, nonce, signature, public_key, client, storage, attributes }` |

- `signature` = `r‖s` (64 octets) en base64url, `r` et `s` extraits de la signature DER ;
  `public_key` = JWK ECDSA P-256.
- Réponse : `{ token, viewer_id, device_id, confidence, expires_at }` (confidence ≈ 0,82).
- Résultats des tests de rejet :
  - empreinte non signée → `400 signature required` ;
  - clé publique absente → `400 public key required` ;
  - challenge inconnu/absent → `400 challenge not found` ;
  - captcha **et** playback exigent un fingerprint attesté, sinon `400 invalid request body`.
- Réutilisé ensuite dans les corps d'appels : `fingerprint: { token, viewer_id, device_id, confidence }`.

## Récupération du flux vidéo (liste des appels et données échangées)

Le flux est obtenu en mode embed via `/api/videos/{code}/embed/...`. Tous les appels
envoient `credentials: include` (cookies de session). En mode embed, le frontend ajoute
les en-têtes `X-Embed-Origin`, `X-Embed-Referer`, `X-Embed-Parent` (origine de la page
parente, pour l'anti-leech). Leur nécessité dépend de la politique du domaine
et de la vidéo ; leur absence ne doit pas être supposée acceptable partout.

### Appel 1 — Métadonnées de la vidéo

| Élément | Valeur |
|---------|--------|
| Méthode | `GET` |
| URL | `https://lukefirst.lol/api/videos/ztwuh0ypemxk/embed/details` |

**Champs récupérés :** `id`, `code`, `title`, `poster_url`, `description`, `created_at`,
`owner_private`, `embed_frame_url`. À garder pour l'affichage (poster, titre).

### Appel 2 — Paramètres de lecture

| Élément | Valeur |
|---------|--------|
| Méthode | `GET` |
| URL | `https://lukefirst.lol/api/videos/ztwuh0ypemxk/embed/settings` |

**Champs récupérés :** `code`, `premium_only`, `download_allowed`, `allowed_countries`,
`banned_countries`, `embed_domain_allowed`, `subtitle`, `audio_autoplay`,
`download_button`, `vpn_access_disabled`, `residential_proxy_access_disabled`,
`ads_mode`, `captcha_required` (ici `true`).

**Décision :** si `captcha_required` est `true`, il faut passer par l'étape 3 avant
l'appel de lecture.

### Appel 3 — Attestation d'empreinte + résolution du captcha (proof-of-work)

**3a. Attestation d'empreinte (fingerprint) :**

| Élément | Valeur |
|---------|--------|
| Méthode | `POST` |
| URL | `https://lukefirst.lol/api/videos/access/challenge` puis `.../access/attest` |
| Corps | `{ viewer_id, device_id, challenge_id, nonce, signature, public_key, client, storage, attributes }` |

**Champs récupérés :** `viewer_id`, `device_id`, `token`, `confidence`, `expires_at`.
Le `token` et les IDs sont réutilisés dans les corps des appels suivants (champ
`fingerprint: { token, viewer_id, device_id, confidence }`).

**3b. Démarrer le défi PoW :**

| Élément | Valeur |
|---------|--------|
| Méthode | `POST` |
| URL | `https://lukefirst.lol/api/videos/ztwuh0ypemxk/embed/captcha` |
| Corps | `{ "fingerprint": { token, viewer_id, device_id } }` |

**Champs récupérés :** `pow_nonce`, `pow_difficulty`, `pow_token`, `expires_in`.
Conserver `pow_token` et `expires_in` (le PoW doit être résolu dans ce délai).

**3c. Résoudre le PoW :** le client calcule une chaîne `solution` telle que le hachage
de `pow_nonce + ":" + solution` possède `pow_difficulty` bits de tête à zéro (hash
personnalisé SHA-256-like implémenté dans `pow-DEJGtdh2.js`). Délai max de calcul :
`min(20000, max(4000, (expires_in - 3) * 1000))` ms.

**3d. Vérifier le PoW :**

| Élément | Valeur |
|---------|--------|
| Méthode | `POST` |
| URL | `https://lukefirst.lol/api/videos/ztwuh0ypemxk/embed/captcha/verify` |
| Corps | `{ "pow_token": "<pow_token>", "solution": "<solution>", "fingerprint": { token, viewer_id, device_id } }` |

**Champs récupérés :** `status` (`"ok"` si succès), `token`, `expires_in`.
Si `status === "ok"`, récupérer `token` : c'est le jeton de clearance à passer à
l'appel de lecture. (Le site le met en cache dans `localStorage` sous
`byse:captcha-clearance:embed` pour éviter de le refaire pendant `expires_in` secondes.)

### Appel 4 — Configuration de lecture (obtention des sources)

| Élément | Valeur |
|---------|--------|
| Méthode | `POST` (si fingerprint fourni) ou `GET` |
| URL | `https://lukefirst.lol/api/videos/ztwuh0ypemxk/embed/playback` |
| En-tête | `X-Captcha-Token: <token du captcha>` (si captcha requis) |
| Corps (si POST) | `{ "fingerprint": { token, viewer_id, device_id, confidence } }` |

**Réponse brute (champ `playback`) :** un objet chiffré AES-GCM contenant :
- `version` : numéro de version utilisé pour sélectionner les fragments de clé
- `iv` : IV encodé en base64url
- `key_parts` : liste de fragments de clé (base64url)
- `payload` : le payload chiffré (base64url)
- `skip_intro` : objet éventuel avec `{ start, end }`

### Appel 5 — Déchiffrement de la configuration

Algorithme (relevé dans le bundle) :
1. Sélectionner les fragments de clé : selon `version` (plage 1-20), retenir les
   indices de `key_parts` calculés par une table fixe `[n, 31-n]` (indices 1-based).
   Si l'indice est hors bornes, on garde tous les fragments.
2. Décoder chaque fragment en base64url et les concaténer → clé AES brute.
3. Déchiffrer `payload` en AES-GCM avec l'`iv` et cette clé.
4. Le JSON déchiffré contient :
   - `sources` : tableau de flux, chaque élément ayant `{ quality, label, mime_type,
     url, bitrate_kbps, height, size_bytes }`. **C'est `sources[].url` qui est le flux
     vidéo** (HLS/DASH/MP4 selon `mime_type`).
   - `tracks` : sous-titres `{ language, title, url, kind }`.
   - `poster_url` : poster éventuel.

### Chemin résumé (flux réel du site)

```
GET  /api/videos/{code}/embed/details          → id, code, title, poster_url
GET  /api/videos/{code}/embed/settings         → captcha_required
POST /api/videos/access/challenge              → { nonce }
POST /api/videos/access/attest                 → fingerprint { token, viewer_id, device_id }
POST /api/videos/{code}/embed/captcha          → { pow_nonce, pow_difficulty, pow_token, expires_in }
     (calcul local du PoW)
POST /api/videos/{code}/embed/captcha/verify   → { status, token, expires_in }  ← clearance token
POST /api/videos/{code}/embed/playback         (header X-Captcha-Token: <token>)
     → playback chiffré → décryptage AES-GCM → sources[].url = flux vidéo
```

### Chemin alternatif — captcha par tuiles d'images

Si le PoW échoue (3 essais max), le site bascule sur un captcha d'images :
- `POST /api/videos/{code}/embed/captcha/image` (corps `{ fingerprint }`) →
  `{ challenge_id, target, tiles, columns, expires_in, remaining, image_base }`.
- `POST /api/videos/{code}/embed/captcha/image/{challenge_id}/verify` (corps
  `{ selection, fingerprint }`) → `{ status, token, expires_in, remaining }`.
- Si `status === "ok"`, récupérer `token` et l'utiliser comme clearance token.

### Notes

- L'endpoint `/api/videos/stream/{token}` existe (flux de téléchargement) mais le flux
  réel de lecture passe par `sources[].url` obtenu après déchiffrement de la réponse de
  `playback`.
- Le compteur de vues (`/embed/view`) et le heartbeat (`/embed/heartbeat`) sont envoyés
  pendant la lecture ; ils ne sont pas nécessaires pour obtenir le flux.

## Le problème de la récupération du m3u8

### Pourquoi le m3u8 n'est jamais disponible en clair

1. **L'API ne renvoie jamais l'URL en clair.** `POST /embed/playback` retourne un payload
   chiffré AES-GCM (`key_parts` + `iv` + `payload`). Le m3u8 n'existe côté client qu'après
   déchiffrement — contrairement à DoodStream qui renvoie directement une URL CDN.
2. **Le déchiffrement se fait dans le JS de la page, en mémoire.** Le résultat
   (`sources[]`) est passé en props React au composant player `aa`, qui le donne à
   JW Player 8 via `B.setup({ playlist: [{ image, sources, tracks }] })`.
3. **Chrome + hls.js → `video.src = blob:`.** Avec `hlshtml: true` et `androidhls: true`,
   JW8 utilise hls.js dans Chrome et pose une URL `blob:` sur l'élément `<video>`. Le m3u8
   **n'apparaît donc jamais dans le DOM** (ni attribut, ni `<video src>`, ni lien de
   téléchargement sur la page embed — `download_button: false`).
4. **L'état JW reste en mémoire JS.** L'instance du player est tenue dans un ref React
   (`Z.current`) ; le global `window.__jw8` n'est posé que conditionnellement
   (`Ce && (window.__jw8 = B)`), pas garanti.

### État actuel du format YAML (`exec_js` / `boa_engine`)

Le moteur utilise `boa_engine` 0.21. L'action `exec_js` crée un contexte isolé
avec un objet `window` minimal et un objet `document` fournissant `write` et
`writeln`. Elle expose les variables numériques globales sous forme `Name=Value`
et les chaînes écrites sous forme `document_write=<contenu>`. Il est donc possible
de récupérer un JSON déchiffré ou une URL dans le pipeline YAML.

Le contexte actuel ne fournit ni `fetch`, ni Web Crypto (`crypto.subtle`), ni
les API d'un navigateur complet. Le résolveur contourne cette limite avec des
helpers JavaScript pour l'attestation P-256, le PoW et AES-GCM ; l'orchestration
HTTP reste dans les sous-requêtes YAML. L'absence d'action crypto dédiée ne rend
pas ces opérations inexprimables dans ce format.

`inject_html_scripts` récupère seulement les scripts inline, sans télécharger
les fichiers externes. Le code Byse est actuellement adapté dans `scripts` ;
sa récupération dynamique demanderait de découvrir les bundles et leurs dépendances.

Le champ `timeout_ms` est converti en budget de boucles, pas en délai mural :
`max(timeout_ms × 20 000, 10 000 000)`. Le résolveur accorde 60 000 à ce paramètre
pour le PoW ; cela ne borne pas le calcul à 60 secondes réelles. La lenteur du
PoW dans Boa est le motif de la migration étudiée ci-dessous.

### Modes navigateur du moteur (`page_navigate` / `page_click` / `page_fetch`)

Les modes `page_navigate` et `page_click` exécutent le JavaScript de la page
et renvoient son HTML rendu ; `page_fetch` renvoie la réponse d'un `fetch` dans
la page. Le lecteur peut néanmoins garder son URL HLS en mémoire et une URL
`blob:` dans le DOM. Ces modes ne garantissent donc pas l'extraction du flux.

**Conclusion actualisée :** le [résolveur de production](../../server/services/arachnea-stream-hoster/byse.yaml)
déroule déjà le protocole et émet `streams[].url`, `streams[].type` et la qualité,
avec les en-têtes média attendus. Le lien Kaydendown a produit un HLS 1080p,
avec vérification du manifeste et d'un segment. Le délai de plusieurs minutes
rend souhaitable un moteur de calcul plus rapide ou une voie navigateur mieux
instrumentée ; un repli iframe n'est pas l'unique solution.

## Solutions pour récupérer le m3u8 (voie navigateur)

Exigence minimale : **évaluer du JS dans la page vivante**, **intercepter le réseau**,
ou **hooker WebCrypto**. Librairies Rust candidates :

| Librairie | Mécanisme | Usage pour Byse |
|-----------|-----------|-----------------|
| `chromiumoxide` | CDP (Chromium headless) | `Runtime.evaluate` (lire l'état JW), `Fetch.enable` (intercepter `/embed/playback`), `Page.addScriptToEvaluateOnNewDocument` (hook `crypto.subtle.decrypt` avant chargement) |
| `playwright` (bindings Rust) | Pilotage Playwright | `page.evaluate(js)`, `page.on("request")`, `page.add_init_script()` — le plus simple |
| `thirtyfour` / `fantoccini` | WebDriver (Selenium) | `execute()` de JS dans la page ; plus lourds |

Déchiffrement hors-ligne du payload intercepté : crate **`aes-gcm`** en Rust (clé =
concaténation des `key_parts` sélectionnés par la table `[n, 31-n]` 1-based, iv 12 octets,
pas d'AAD) — même logique que `fetch_stream.py`.

Stratégies d'extraction :
1. **Lire l'état du player** : attendre `.jwplayer video` ou `window.__jw8`, puis
   `window.__jw8.getPlaylist()[0].sources[0].file` (fragile : `__jw8` conditionnel).
2. **Intercepter `/embed/playback`** : capturer la réponse (payload chiffré), la
   décrypter en Rust avec `aes-gcm`.
3. **Hooker `crypto.subtle.decrypt`** : injecter un wrapper au tout début de la page pour
   enregistrer le texte clair (équivalent d'un devtools Snippet).

Un moteur JS embarqué ne recrée pas à lui seul le contexte de page. Il peut
cependant exécuter les blocs autonomes du protocole avec les API hôtes nécessaires ;
les appels HTTP et les jetons peuvent rester orchestrés par le YAML. Les options
avec Web Crypto et/ou JIT sont comparées dans la section suivante.


## Migration du moteur JavaScript — étude du 2 décembre 2026

### Objectif et état de la décision

Réduire le temps de résolution de Byse tout en conservant la reconnaissance, les
appels HTTP et la mise en forme des résultats dans le YAML. Le moteur de calcul
relève de `arachnea-scrapyfy` ; les sessions navigateur relèvent de
`arachnea-http`. Cette analyse prépare une migration : aucun nouveau moteur,
paramètre YAML ou backend de navigateur n'est implémenté par cette mise à jour.
Le choix final doit suivre une comparaison du PoW réel et une qualification des
plateformes de livraison.

La préférence initiale était de ne pas modifier Rust. La solution Boa respecte
cette préférence, mais son délai de plusieurs minutes justifie d'étudier une
extension générique Rust. Une migration effective du moteur est un changement
notable qui devra faire l'objet d'une validation avant implémentation.

### Deux besoins distincts : Web Crypto et performances du JavaScript

- **Web Crypto** fournit notamment la génération de clés et la signature
  ECDSA P-256, ainsi que le déchiffrement authentifié AES-GCM. Il peut remplacer
  les réimplémentations cryptographiques présentes dans le YAML.
- **Le PoW de Byse reste du JavaScript personnalisé.** L'implémentation observée
  effectue des mélanges de mots de 32 bits et des accès mémoire ; elle n'appelle
  pas simplement `crypto.subtle.digest`. Ajouter Web Crypto ne suffit donc pas
  à accélérer cette étape. Le libellé d'algorithme renvoyé par l'API ne permet pas
  de substituer un SHA-256 standard au calcul effectivement attendu.
- **Un moteur JS et un navigateur ont des périmètres différents.** Un moteur
  avec Web Crypto peut exécuter les blocs autonomes du protocole ; il ne fournit
  pas automatiquement React, le DOM, IndexedDB, les iframes ou JW Player.

Le délai de 6,12 minutes signalé par l'utilisateur est une observation d'usage,
pas un benchmark contrôlé. La difficulté, le nonce et le processeur influencent
le nombre de candidats et la durée. Aucun facteur d'accélération des moteurs
ci-dessous n'a encore été mesuré dans Arachnea.

### Possibilités à comparer

| Possibilité | Web Crypto / environnement | Intérêt pour Byse | Compromis et points à vérifier |
|-------------|---------------------------|------------------|-------------------------------|
| Conserver Boa et exposer des primitives Rust | API crypto à ajouter ou actions natives ciblées | Préserve le moteur actuel ; accélère la signature et AES-GCM | Le PoW reste interprété, sauf ajout d'une primitive native pour ce calcul ; cette dernière impose de maintenir l'algorithme du site |
| V8 via `deno_core` et `deno_crypto` | Web Crypto par extension ; promesses et boucle d'événements à intégrer | Candidat prioritaire pour les longues boucles grâce au JIT et pour réutiliser les blocs JS du site | Dépendances natives, compilation et distribution plus complexes ; sélectionner explicitement les extensions nécessaires ; aucune page navigateur complète |
| QuickJS / QuickJS-NG via `rquickjs`, avec modules crypto LLRT compatibles | `rquickjs` seul ne fournit pas les API Web ; modules supplémentaires requis | Candidat plus compact à mesurer pour l'embarqué | Vérifier les versions compatibles et les algorithmes crypto requis ; le QuickJS classique reste sans JIT, aucun gain suffisant sur le PoW n'est garanti |
| `quickjs-jit` et `quickjs-jit-stdlib` | La bibliothèque standard propose `crypto` / `crypto.subtle` ; le JIT demande son runtime dédié | Combine moteur embarqué, compilation JIT et crypto native | Qualification séparée de l'interpréteur et du JIT ; versions des crates à aligner strictement ; couverture CPU/OS et chaînes de compilation à valider |
| Chrome via `chaser-cf` | API navigateur, Web Crypto et moteur JS de Chrome | Laisse le site effectuer le protocole et conserve son contexte de page | Processus navigateur, coût mémoire/démarrage ; ajouter une capacité de récupération du résultat ou de capture réseau, actuellement absente du contrat YAML |
| Processus externe Node.js ou Deno | Runtime JS avec Web Crypto ; moteur V8 | Référence de mesure et prototype sans embarquer immédiatement V8 dans le binaire Rust | Exécutable supplémentaire à distribuer, IPC, arrêt du processus, limites de ressources et gestion des mises à jour ; ce n'est pas une solution sans intégration Rust |

Le projet LLRT indique lui-même que son absence de JIT pénalise les calculs
comportant des centaines de milliers ou des millions d'itérations. Sa crypto
native est pertinente, mais ne suffit pas à en faire le choix de performance
pour le PoW. Les appréciations de poids et de complexité du tableau sont des
critères d'évaluation ; elles doivent être confirmées sur nos artefacts.

`rusty_v8` seul demanderait de construire les API hôtes nécessaires ; l'association
`deno_core` / `deno_crypto` évite une partie de ce travail. `web-sys` est une couche
de bindings pour du Rust/Wasm exécuté dans un navigateur : elle ne fournit ni
Web Crypto au backend natif, ni un moteur de remplacement à Boa.

### Récupérer et exécuter le JavaScript original du site

Cette voie peut réduire la duplication du code Byse dans le YAML, indépendamment
du choix du moteur :

1. Découvrir les bundles depuis le HTML et leurs imports ; ne pas figer les noms
   versionnés `index-*.js`, `videoPagesBundle-*.js` et `pow-*.js`.
2. Récupérer les scripts via le client HTTP partagé, avec son routage proxy,
   ses règles DNS, ses cookies et ses limites de réponse.
3. Extraire un bloc autonome et ses dépendances, ou charger un module dont les
   imports sont explicitement pris en charge. Une expression régulière liée à
   des noms de fonctions minifiés sera fragile lors d'un redéploiement.
4. Fournir les seules API nécessaires : Web Crypto, conversions de texte et
   base64, promesses et temporisateurs pour les blocs qui les utilisent.
5. Attendre la fin du calcul et récupérer une valeur sérialisable pour le pipeline
   YAML, sans dépendre de l'état React ou d'une URL `blob:` du DOM.

Exécuter le module complet implique beaucoup plus que le PoW : dépendances React,
stockage navigateur et appels réseau. Le prototype doit commencer par le bloc
PoW réellement servi et les opérations crypto, puis mesurer le coût de leur
adaptation. Une extraction exécutée dans Boa conserve le coût du calcul dans Boa.

### Contrat de migration proposé pour `exec_js`

La migration doit rester générique et conserver les YAML existants. L'actuel
contrat fournit des sources `scripts`, l'injection optionnelle des scripts HTML
inline, les valeurs courantes exécutées comme JavaScript, les sorties numériques
`Name=Value` et la chaîne `document_write=...`. Ces comportements, leur ordre
et les erreurs contextualisées doivent rester compatibles.

Les extensions suivantes sont à concevoir et à valider, et ne sont pas des
options YAML déjà disponibles :

- **Sélection du moteur** : backend compilé/configuré explicitement ; erreur
  contextualisée s'il est indisponible. Garder Boa comme référence pendant la
  qualification et éviter un repli silencieux qui relancerait un PoW coûteux.
- **Asynchronisme** : attente bornée des promesses et pilotage de la boucle
  d'événements ; définir le résultat d'une promesse rejetée ou non terminée.
- **Résultats** : préserver `document.write` pour les sources existantes ; décider
  séparément si une sortie JSON structurée supplémentaire est nécessaire.
- **Temps et annulation** : distinguer le budget d'instructions historique d'un
  vrai délai mural. Un timeout Tokio autour d'un calcul synchrone ne garantit
  pas son interruption ; prévoir les mécanismes d'arrêt du moteur, y compris
  pour une opération crypto native, et limiter la concurrence des calculs CPU.
- **Isolation** : contextes séparés par exécution, limites mémoire et taille de
  sortie, aucun accès implicite au disque ou aux commandes système. Si `fetch`
  est exposé, il doit passer par `arachnea-http` et respecter les routes et
  délais de la requête ; les secrets de session ne doivent pas apparaître dans
  les journaux d'exécution des scripts.

Les changements doivent rester dans les crates partagés concernés et ne pas
introduire de dépendance de `arachnea-scrapyfy` vers l'application
`arachnea-stream`. Les ajustements d'actions, de configuration ou de sémantique
seront à reporter dans les deux spécifications `arachnea-scrapyfy-*.md` lors de
l'implémentation effective.

### Plan de qualification et de migration

1. **Établir la référence** : exécuter en mode release les mêmes nonces et
   difficultés avec Boa, V8/Deno et QuickJS ; comparer le JS original et le JS
   adapté actuel, puis mesurer le JIT QuickJS s'il est disponible. Vérifier
   l'égalité des solutions, sans changer de défi entre moteurs.
2. **Mesurer séparément** : démarrage à froid, réutilisation d'un runtime,
   signature P-256, PoW, déchiffrement AES-GCM, appels HTTP et résolution complète.
   Relever médiane et valeurs hautes, CPU, mémoire maximale, compilation et taille
   des binaires. Définir un objectif de latence avant le choix final.
3. **Vérifier Web Crypto et l'arrêt** : génération/signature P-256, formats JWK
   et `r‖s`, AES-GCM avec vérification du tag, base64url, aléatoire du runtime,
   promesses, limite mémoire, dépassement du délai et annulation d'une boucle.
   La réussite d'AES-GCM seule ne valide pas le protocole ni le PoW.
4. **Qualifier les livraisons** : Linux, macOS et Windows, chacun en x86_64 et
   ARM64 selon les cibles du projet ; vérifier le moteur, ses modules crypto,
   le JIT, les dépendances natives et les builds croisés séparément. La présence
   de bindings pour une cible ne prouve pas que le JIT y fonctionne.
5. **Comparer à Chrome** : réaliser le même parcours avec le navigateur partagé
   de `chaser-cf`, en incluant son démarrage et l'extraction effective du résultat.
   Une simple navigation retournant du HTML ne valide pas la récupération HLS.
6. **Proposer le choix** : retenir un moteur sur les mesures et la compatibilité,
   puis faire valider l'analyse de changement avant de modifier le moteur Rust.
7. **Migrer progressivement** : intégrer l'abstraction générique, vérifier les
   scénarios existants d'`exec_js`, migrer Byse puis vérifier les autres YAML
   consommateurs. Les nouveaux tests ne seront ajoutés que sur demande explicite.
   Conserver une possibilité de retour au backend précédent pendant le déploiement.

La réutilisation des attestations et clearances est une optimisation distincte.
Elle doit respecter les expirations et être séparée par origine, identité de
session et route proxy ; une erreur de cache ne doit pas partager des jetons
entre contextes. Elle ne remplace pas l'évaluation du coût d'une résolution froide.

### Orientation proposée et travail restant

Comparer en priorité **V8/Deno** et **QuickJS avec JIT** sur le PoW réel, avec
QuickJS classique comme point de comparaison plus léger. Conserver **Chrome via
`chaser-cf`** comme option lorsque le protocole dépend réellement d'une page
vivante. Les primitives Rust ciblées restent une alternative si les contraintes
de distribution empêchent de retenir un nouveau moteur.

Le remplacement de Boa, l'ajout de Web Crypto, la récupération dynamique des
bundles, la capture dans Chrome et le cache de sessions restent à réaliser et
ne sont pas déclarés livrés dans cette analyse. Aucun résultat de performance
n'est extrapolé à partir des benchmarks publiés par les projets tiers.

### Sources techniques

Sources consultées le 2 décembre 2026 ; vérifier les versions compatibles au
moment du prototype plutôt que reprendre des versions de crates isolément.

- [deno_core : runtime V8 et boucle d'événements](https://docs.rs/deno_core/latest/deno_core/).
- [deno_crypto : implémentation Web Cryptography](https://docs.rs/crate/deno_crypto/latest).
- [rquickjs : moteur embarqué, asynchronisme et API hôtes à fournir](https://docs.rs/crate/rquickjs/latest).
- [LLRT : absence de JIT et limites des calculs intensifs](https://github.com/awslabs/llrt#limitations).
- [quickjs-jit : runtime JIT, bibliothèque standard et alignement des versions](https://github.com/longbridge/quickjs-jit).
- [web-sys : bindings Web pour wasm-bindgen](https://wasm-bindgen.github.io/wasm-bindgen/web-sys/index.html).
- [Contrat local `exec_js`](../specifications/arachnea-scrapyfy-en.md#exec_js)
  et [sessions navigateur locales](../../server/crates/arachnea-http/README.md).


## Implémentation de référence (`fetch_stream.py`)

Script Python complet qui déroule le flux de bout en bout (attestation ECDSA P-256,
résolution du PoW — C compilé à la volée avec fallback Python pur —, captcha verify,
playback et déchiffrement AES-GCM). Dépends de `requests` et de la librairie
`cryptography`. Il constitue la référence comportementale que le résolveur YAML et
une future implémentation Rust devraient reproduire.

```python
#!/usr/bin/env python3
"""Récupère et affiche les informations du flux vidéo depuis lukefirst.lol (mode embed).

Flux des appels :
  GET  /api/videos/{code}/embed/details     -> métadonnées vidéo
  GET  /api/videos/{code}/embed/settings    -> paramètres d'accès (captcha_required)
  POST /api/videos/access/challenge         -> nonce à signer (attestation)
  POST /api/videos/access/attest            -> fingerprint {token, viewer_id, device_id}
  POST /api/videos/{code}/embed/captcha     -> défi PoW {pow_nonce, pow_difficulty, pow_token}
       (résolution locale du PoW : hash à `difficulty` bits de tête à zéro)
  POST /api/videos/{code}/embed/captcha/verify -> clearance token (header X-Captcha-Token)
  POST /api/videos/{code}/embed/playback    -> payload chiffré AES-GCM
       (déchiffrement AES-GCM -> sources[], tracks[], poster_url)
"""

import base64
import json
import os
import subprocess
import sys
import tempfile

import requests
from cryptography.hazmat.primitives import hashes
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.hazmat.primitives.asymmetric.utils import decode_dss_signature
from cryptography.hazmat.primitives.ciphers.aead import AESGCM

# ---------------------------------------------------------------------------
# Constantes
# ---------------------------------------------------------------------------

VIDEO_CODE = "ztwuh0ypemxk"
BASE_URL = "https://lukefirst.lol"

# ---------------------------------------------------------------------------
# Solveur PoW
# ---------------------------------------------------------------------------

_POW_C_SOURCE = r"""
#include <stdint.h>
#include <string.h>
#include <stdio.h>
#include <stdlib.h>

static inline uint32_t rotl32(uint32_t t, uint32_t e) {
    return (t << e) | (t >> (32 - e));
}

static inline void ye(uint32_t *t) {
    t[0] = t[0] + t[1];
    t[3] = rotl32(t[3] ^ t[0], 16);
    t[2] = t[2] + t[3];
    t[1] = rotl32(t[1] ^ t[2], 12);
    t[0] = t[0] + t[1];
    t[3] = rotl32(t[3] ^ t[0], 8);
    t[2] = t[2] + t[3];
    t[1] = rotl32(t[1] ^ t[2], 7);
}

static void gr(const uint8_t *seq, size_t len, uint32_t *out) {
    uint32_t e[4] = {1779033703u, 3144134277u, 1013904242u, 2773480762u};
    for (size_t i = 0; i < len; i++) {
        e[0] = e[0] + seq[i];
        e[0] = rotl32(e[0], 7);
        ye(e);
    }
    for (int i = 0; i < 8; i++) ye(e);
    enum { BE = 512, DR = 2 };
    const uint32_t LT = BE - 1;
    const uint32_t LR = 2654435761u;
    const uint32_t HR = 2246822519u;
    uint32_t r[BE];
    for (int i = 0; i < BE; i++) {
        ye(e);
        r[i] = e[0] ^ e[2];
    }
    for (int i = 0; i < DR; i++)
        for (int s = 0; s < BE; s++) {
            uint32_t a = r[s] & LT;
            uint32_t c = r[s] + r[a];
            c = rotl32(c, 13);
            c = c ^ (r[(s + 1) & LT] * LR);
            r[s] = c;
            e[0] = e[0] ^ c;
            ye(e);
        }
    for (int i = 0; i < 8; i++) {
        ye(e);
        uint32_t s = e[0];
        size_t a = (size_t)i * (BE / 8);
        for (int c = 0; c < BE / 8; c++) {
            uint32_t d = r[a + c];
            s = s + d;
            s = rotl32(s, 5);
            s = s ^ (d * HR);
        }
        out[i] = s ^ e[2];
    }
}

static int leading_zero_bits(const uint32_t *words) {
    int total = 0;
    for (int i = 0; i < 8; i++) {
        uint32_t w = words[i];
        if (w == 0) { total += 32; continue; }
        total += __builtin_clz(w);
        break;
    }
    return total;
}

int main(int argc, char **argv) {
    if (argc < 3) return 2;
    const char *nonce = argv[1];
    int difficulty = atoi(argv[2]);
    if (difficulty <= 0) { printf("0\n"); return 0; }
    size_t nonce_len = strlen(nonce);
    char buf[128];
    memcpy(buf, nonce, nonce_len);
    buf[nonce_len] = ':';
    uint64_t s = 0;
    for (;;) {
        int n = snprintf(buf + nonce_len + 1, sizeof(buf) - nonce_len - 1, "%llu", (unsigned long long)s);
        if (n < 0) return 3;
        uint32_t out[8];
        gr((uint8_t *)buf, nonce_len + 1 + (size_t)n, out);
        if (leading_zero_bits(out) >= difficulty) {
            printf("%llu\n", (unsigned long long)s);
            return 0;
        }
        s++;
    }
}
"""

_MASK32 = 0xFFFFFFFF


def _rotl32(t, e):
    return ((t << e) | (t >> (32 - e))) & _MASK32


def _ye(t):
    t[0] = (t[0] + t[1]) & _MASK32
    t[3] = _rotl32(t[3] ^ t[0], 16)
    t[2] = (t[2] + t[3]) & _MASK32
    t[1] = _rotl32(t[1] ^ t[2], 12)
    t[0] = (t[0] + t[1]) & _MASK32
    t[3] = _rotl32(t[3] ^ t[0], 8)
    t[2] = (t[2] + t[3]) & _MASK32
    t[1] = _rotl32(t[1] ^ t[2], 7)


def _gr(data):
    e = [1779033703, 3144134277, 1013904242, 2773480762]
    for b in data:
        e[0] = (e[0] + b) & _MASK32
        e[0] = _rotl32(e[0], 7)
        _ye(e)
    for _ in range(8):
        _ye(e)
    be, lt, dr = 512, 511, 2
    lr, hr = 2654435761, 2246822519
    r = [0] * be
    for i in range(be):
        _ye(e)
        r[i] = (e[0] ^ e[2]) & _MASK32
    for _ in range(dr):
        for s in range(be):
            a = r[s] & lt
            c = (r[s] + r[a]) & _MASK32
            c = _rotl32(c, 13)
            c = (c ^ ((r[(s + 1) & lt] * lr) & _MASK32)) & _MASK32
            r[s] = c
            e[0] = (e[0] ^ c) & _MASK32
            _ye(e)
    out = []
    for i in range(8):
        _ye(e)
        s = e[0]
        for c in range(64):
            d = r[i * 64 + c]
            s = (s + d) & _MASK32
            s = _rotl32(s, 5)
            s = (s ^ ((d * hr) & _MASK32)) & _MASK32
        out.append((s ^ e[2]) & _MASK32)
    return out


def _leading_zero_bits(words):
    total = 0
    for w in words:
        if w == 0:
            total += 32
            continue
        total += 32 - w.bit_length()
        break
    return total


def _solve_pow_python(nonce, difficulty):
    if difficulty <= 0:
        return "0"
    prefix = nonce + ":"
    s = 0
    while True:
        h = _gr([ord(c) & 255 for c in prefix + str(s)])
        if _leading_zero_bits(h) >= difficulty:
            return str(s)
        s += 1


def _build_pow_solver():
    """Compile le solveur C si gcc est disponible, sinon fallback Python pur."""
    try:
        d = tempfile.mkdtemp(prefix="byse_pow_")
        src = os.path.join(d, "pow_solve.c")
        with open(src, "w") as f:
            f.write(_POW_C_SOURCE)
        exe = os.path.join(d, "pow_solve")
        result = subprocess.run(
            ["gcc", "-O2", "-o", exe, src],
            capture_output=True, timeout=30,
        )
        if result.returncode != 0:
            raise RuntimeError("gcc failed")
        return exe
    except Exception:
        return None


_POW_EXE = _build_pow_solver()


def solve_pow(nonce, difficulty):
    """Résout le défi : retourne `s` tel que hash(nonce:s) ait `difficulty` bits de zéro."""
    if _POW_EXE is not None:
        out = subprocess.run(
            [_POW_EXE, nonce, str(difficulty)],
            capture_output=True, timeout=120,
        )
        return out.stdout.decode().strip()
    return _solve_pow_python(nonce, difficulty)


# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------


def b64url_encode(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def b64url_decode(data: str) -> bytes:
    pad = "=" * (-len(data) % 4)
    return base64.urlsafe_b64decode(data + pad)


def _client_fingerprint():
    return {
        "user_agent": (
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
            "(KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36"
        ),
        "brand_full_versions": [{"brand": "Chromium", "version": "120.0.0.0"}],
        "platform": "Windows",
        "platform_version": "10.0",
        "architecture": "x86",
        "bitness": "64",
        "pixel_ratio": 1.0,
        "screen_width": 1920,
        "screen_height": 1080,
        "color_depth": 24,
        "languages": ["en-US"],
        "timezone": "Europe/Paris",
        "hardware_concurrency": 8,
        "device_memory": 8,
        "touch_points": 0,
        "webgl_vendor": "Google Inc. (NVIDIA)",
        "webgl_renderer": "ANGLE (NVIDIA, NVIDIA GeForce RTX 3060 Direct3D11 vs_5_0 ps_5_0)",
        "pointer_type": "fine",
        "extra": {"vendor": "Google Inc.", "appVersion": "5.0 (Windows NT 10.0; Win64; x64)"},
    }


def attest_fingerprint(session):
    """Atteste l'empreinte navigateur (ECDSA P-256 sur le nonce) et retourne le fingerprint."""
    challenge = session.post(f"{BASE_URL}/api/videos/access/challenge").json()
    private_key = ec.generate_private_key(ec.SECP256R1())
    public_key = private_key.public_key()
    nums = public_key.public_numbers()
    jwk = {
        "kty": "EC",
        "crv": "P-256",
        "x": b64url_encode(nums.x.to_bytes(32, "big")),
        "y": b64url_encode(nums.y.to_bytes(32, "big")),
    }
    der_sig = private_key.sign(challenge["nonce"].encode(), ec.ECDSA(hashes.SHA256()))
    r_int, s_int = decode_dss_signature(der_sig)
    signature = b64url_encode(r_int.to_bytes(32, "big") + s_int.to_bytes(32, "big"))
    response = session.post(f"{BASE_URL}/api/videos/access/attest", json={
        "viewer_id": "",
        "device_id": "",
        "challenge_id": challenge["challenge_id"],
        "nonce": challenge["nonce"],
        "signature": signature,
        "public_key": jwk,
        "client": _client_fingerprint(),
        "storage": {},
        "attributes": {"entropy": "high"},
    })
    response.raise_for_status()
    data = response.json()
    return {
        "token": data["token"],
        "viewer_id": data["viewer_id"],
        "device_id": data["device_id"],
        "confidence": data["confidence"],
    }


def solve_captcha(session, code, fingerprint):
    """Démarre le défi PoW, le résout et retourne le clearance token."""
    response = session.post(
        f"{BASE_URL}/api/videos/{code}/embed/captcha",
        json={"fingerprint": fingerprint},
    )
    response.raise_for_status()
    challenge = response.json()

    solution = solve_pow(challenge["pow_nonce"], challenge["pow_difficulty"])
    if not solution:
        raise RuntimeError("Échec de la résolution du proof-of-work")

    response = session.post(
        f"{BASE_URL}/api/videos/{code}/embed/captcha/verify",
        json={
            "pow_token": challenge["pow_token"],
            "solution": solution,
            "fingerprint": fingerprint,
        },
    )
    response.raise_for_status()
    verification = response.json()
    if verification.get("status") != "ok":
        raise RuntimeError(f"Vérification du captcha refusée : {verification.get('reason')}")
    return verification["token"]


def fetch_playback(session, code, fingerprint, clearance_token):
    """Récupère la configuration de lecture chiffrée."""
    response = session.post(
        f"{BASE_URL}/api/videos/{code}/embed/playback",
        json={"fingerprint": fingerprint},
        headers={"X-Captcha-Token": clearance_token},
    )
    response.raise_for_status()
    return response.json()


def select_key_parts(playback):
    """Sélectionne les fragments de clé selon la version (table [n, 31-n], indices 1-based)."""
    version = int(playback.get("version", ""))
    parts = playback.get("key_parts", [])
    indices = []
    if 1 <= version <= 20:
        a, b = version, 31 - version
        if 1 <= a <= len(parts):
            indices.append(a - 1)
        if 1 <= b <= len(parts):
            indices.append(b - 1)
    if not indices:
        indices = list(range(len(parts)))
    return [parts[i] for i in indices]


def decrypt_playback(playback):
    """Déchiffre le payload AES-GCM et retourne le JSON des sources."""
    key = b"".join(b64url_decode(p) for p in select_key_parts(playback))
    iv = b64url_decode(playback["iv"])
    payload = b64url_decode(playback["payload"])
    plaintext = AESGCM(key).decrypt(iv, payload, None)
    return json.loads(plaintext.decode("utf-8"))


def main():
    session = requests.Session()

    print(f"=== Vidéo {VIDEO_CODE} sur {BASE_URL} ===\n")

    details = session.get(f"{BASE_URL}/api/videos/{VIDEO_CODE}/embed/details").json()
    print("Titre      :", details["title"])
    print("Poster     :", details.get("poster_url"))
    if details.get("description"):
        print("Description:", details["description"])
    print("Créée le   :", details.get("created_at"))
    print("Cache      :", details.get("cache_status"))
    print()

    settings = session.get(f"{BASE_URL}/api/videos/{VIDEO_CODE}/embed/settings").json()
    print(f"Captcha requis        : {'oui' if settings.get('captcha_required') else 'non'}")
    print(f"Premium uniquement    : {'oui' if settings.get('premium_only') else 'non'}")
    print(f"Téléchargement autorisé: {'oui' if settings.get('download_allowed') else 'non'}")
    print()

    print("Attestation d'empreinte (ECDSA P-256)...")
    fingerprint = attest_fingerprint(session)
    print(f"  viewer_id = {fingerprint['viewer_id']}")
    print(f"  device_id = {fingerprint['device_id']}")
    print(f"  confidence = {fingerprint['confidence']:.3f}")
    print()

    print("Résolution du captcha (proof-of-work)...")
    clearance_token = solve_captcha(session, VIDEO_CODE, fingerprint)
    print("  Clearance token obtenu.")
    print()

    print("Récupération de la configuration de lecture...")
    raw = fetch_playback(session, VIDEO_CODE, fingerprint, clearance_token)
    playback = raw["playback"]
    print(f"  Version de chiffrement : {playback.get('version')}")
    print(f"  Fragments de clé       : {len(playback.get('key_parts', []))}")
    print()

    config = decrypt_playback(playback)
    print("=== Flux vidéo (sources) ===")
    sources = config.get("sources", [])
    if not sources:
        print("Aucune source retournée.")
    for i, src in enumerate(sources):
        print(f"\nSource #{i + 1}")
        print(f"  Qualité  : {src.get('label')} (hauteur {src.get('height')})")
        print(f"  MIME     : {src.get('mime_type')}")
        print(f"  Débit    : {src.get('bitrate_kbps')} kbps")
        print(f"  Taille   : {src.get('size_bytes')} octets ({src.get('size_bytes', 0) / 1024 / 1024:.1f} Mo)")
        print(f"  URL      : {src.get('url')}")
    if config.get("tracks"):
        print("\n=== Sous-titres ===")
        for track in config["tracks"]:
            print(f"  {track.get('language')} - {track.get('title')}: {track.get('url')}")
    if config.get("poster_url"):
        print("\nPoster :", config["poster_url"])
    print("\nExpire le :", config.get("expires_at"))


if __name__ == "__main__":
    try:
        main()
    except requests.HTTPError as e:
        print(f"Erreur HTTP : {e}", file=sys.stderr)
        try:
            print(e.response.text[:500], file=sys.stderr)
        except Exception:
            pass
        sys.exit(1)
    except Exception as e:
        print(f"Erreur : {e}", file=sys.stderr)
        sys.exit(1)
```

## Résolveur YAML de production (`byse.yaml`)

La source de référence est le [fichier de production](../../server/services/arachnea-stream-hoster/byse.yaml),
enregistré dans [le manifeste des hébergeurs](../../server/services/arachnea-stream-hoster/services.json).
Il reconnaît Kaydendown par URL et les miroirs par la signature Byse Frontend,
suit l'origine de l'iframe puis réalise l'attestation, le PoW, la vérification du
captcha et le déchiffrement. Il expose les flux et les pistes de sous-titres,
puis supprime les champs temporaires de session.

L'ancien exemple de ce document, limité aux métadonnées et au repli iframe,
a été retiré : il reposait sur une description obsolète d'`exec_js` et ne doit
pas remplacer le résolveur actuel. La migration du moteur doit préserver les
contrats `streams`, `subtitles` et les en-têtes du proxy média.
