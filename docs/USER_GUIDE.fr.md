# Manuel utilisateur d’Arachnéa Stream

[English](USER_GUIDE.md) · **Français** · [Présentation du projet](../README.fr.md)

Ce manuel accompagne l’utilisation quotidienne d’Arachnéa Stream, depuis la première connexion jusqu’à la création d’accueils personnalisés. Les captures montrent l’interface web ; l’application de bureau partage les mêmes fonctions principales. Les programmes visibles et les commandes disponibles varient selon les services activés.

La [partie Administration](#10-administration) décrit la gestion de l’instance, de ses comptes, de ses sources et de ses réglages communs.

## Sommaire

- [1. Premiers pas](#1-premiers-pas)
- [2. Se repérer](#2-se-repérer)
- [3. Trouver un programme](#3-trouver-un-programme)
- [4. Regarder une vidéo](#4-regarder-une-vidéo)
- [5. Choisir l’audio et les sous-titres](#5-choisir-laudio-et-les-sous-titres)
- [6. Retrouver ses favoris et sa progression](#6-retrouver-ses-favoris-et-sa-progression)
- [7. Composer ses accueils](#7-composer-ses-accueils)
- [8. Regarder les directs](#8-regarder-les-directs)
- [9. Gérer ses profils et préférences](#9-gérer-ses-profils-et-préférences)
- [10. Administration](#10-administration)
- [11. Résoudre les problèmes courants](#11-résoudre-les-problèmes-courants)

## 1. Premiers pas

### Ouvrir Arachnéa

**Sur ordinateur :** récupérez le paquet adapté à Windows, macOS ou Linux depuis les [versions publiées](https://github.com/HellHibou/arachnea-stream/releases), installez-le avec votre système puis lancez Arachnéa. Pour une archive portable, extrayez le dossier complet avant de lancer l’exécutable et conservez les fichiers qui l’accompagnent.

| Système | Installation habituelle |
| --- | --- |
| Windows | Ouvrez l’installateur `.exe` ou `.msi` et suivez l’assistant. Pour la version portable, extrayez le `.zip` puis lancez `arachnea.exe`. |
| macOS | Ouvrez le `.dmg`, copiez l’application dans Applications puis ouvrez-la. |
| Linux | Installez le `.deb` ou `.rpm` avec le gestionnaire de paquets, ou autorisez l’exécution de l’`.AppImage` dans ses propriétés puis ouvrez-le. |

**Dans un navigateur :** ouvrez l’adresse de l’instance donnée par la personne qui l’héberge. Sur mobile, utilisez également cette adresse dans votre navigateur. L’instance doit rester en fonctionnement et être accessible depuis votre appareil.

Si vous venez d’installer Arachnéa et n’avez aucun compte, passez à [la première configuration](#10-administration).

### Se connecter

1. Saisissez votre identifiant et votre mot de passe **Arachnéa**.
2. Cliquez sur **Se connecter**.
3. Si un changement de mot de passe est demandé, renseignez le mot de passe actuel, le nouveau et sa confirmation, puis validez.
4. Lors de la première utilisation, choisissez un nom de profil, un avatar, une langue et un thème.
5. Terminez le guide avec **Commencer à regarder**. Si des profils existent déjà, sélectionnez celui que vous souhaitez utiliser.

Votre compte Arachnéa, l’accès administrateur et les comptes de vos fournisseurs vidéo sont distincts. Un mot de passe fournisseur ne permet pas de se connecter à Arachnéa.

## 2. Se repérer

![Liste des services vidéo et navigation](screenshots/fr/sources.png)

| Élément | Utilisation |
| --- | --- |
| **Accueil** dans la navigation | Revenir à la liste des sources |
| Accueils personnalisés | Ouvrir les pages que vous avez composées |
| **Services Vidéo** | Choisir le catalogue d’un fournisseur |
| Loupe | Afficher la recherche |
| **Directes** dans la navigation | Ouvrir les chaînes et le programme TV |
| Avatar du profil | Changer ou gérer les profils, ouvrir les paramètres et se déconnecter |
| Logo Arachnéa | Revenir à votre page de démarrage configurée |

Sur un écran étroit, le bouton d’ouverture de la navigation affiche le menu latéral. Refermez-le pour retrouver toute la largeur du contenu.

## 3. Trouver un programme

### Parcourir un service

1. Ouvrez la liste des sources ou développez **Services Vidéo**.
2. Sélectionnez un service.
3. Parcourez les bannières, les catégories et les sections proposées.
4. Ouvrez la fiche d’un programme qui vous intéresse.

Sur ordinateur, laissez le pointeur sur une vignette pour afficher son aperçu lorsqu’il est disponible. Les rangées défilent horizontalement ; le chevron près d’un titre de section permet de passer à plusieurs lignes lorsque cette présentation est proposée.

Pour retrouver une section en tête de l’accueil d’un service, affichez les boutons d’édition dans les paramètres, puis utilisez **Épingler le groupe**. Les flèches permettent de réorganiser les groupes épinglés ; **Retirer le groupe des épingles** annule l’épinglage. Ces choix sont propres à votre profil et au service concerné.

### Effectuer une recherche

1. Cliquez sur la loupe.
2. Saisissez un titre ou des mots-clés, puis lancez la recherche.
3. Utilisez les filtres de service ou de type de contenu pour affiner les résultats.
4. Sélectionnez une vignette pour ouvrir sa fiche ou sa catégorie.

Sans restriction de service, la recherche interroge les sources activées qui la prennent en charge. Le catalogue et les filtres disponibles peuvent différer d’un service à l’autre.

![Recherche et filtres](screenshots/fr/search.png)

## 4. Regarder une vidéo

### Ouvrir un film ou un épisode

1. Ouvrez la fiche du programme et consultez sa description.
2. Pour une série, choisissez une saison puis cliquez sur l’épisode souhaité.
3. Démarrez la lecture avec le bouton du lecteur.
4. Si plusieurs lecteurs sont proposés, utilisez **Serveurs** pour en choisir un autre si nécessaire.

Un lien vers la **Fiche source** permet de consulter le programme chez son fournisseur. Une bande-annonce ou des recommandations peuvent également être proposées.

![Fiche de programme et lecteur](screenshots/fr/entry.png)

### Utiliser les commandes

Déplacez le pointeur ou touchez la vidéo pour afficher les commandes. Dans un lecteur compact, ouvrez **Plus de contrôles** pour accéder aux outils regroupés.

| Commande | Fonction |
| --- | --- |
| Lecture / pause et barre de progression | Démarrer, suspendre ou se déplacer dans la vidéo |
| Volume | Régler le son ou le couper |
| Plein écran | Occuper tout l’écran ; utilisez Échap pour en sortir sur ordinateur |
| Lecteur étendu | Agrandir le lecteur dans la page |
| Image dans l’image | Ouvrir une petite fenêtre vidéo lorsque le navigateur le permet |
| Qualité | Choisir une qualité proposée ou le mode automatique |
| Vitesse de lecture | Adapter la vitesse de lecture |
| Chapitres | Aller à un passage identifié par le fournisseur |
| Options de lecture automatique | Activer l’enchaînement des épisodes et les sauts de passages proposés |
| Serveurs | Choisir un autre lecteur disponible |
| Téléchargements | Enregistrer les fichiers proposés ou une image de la vidéo lorsque c’est autorisé par le lecteur |

Les commandes n’apparaissent que si elles sont prises en charge. Les sauts d’introduction ou de générique nécessitent les repères correspondants. Le téléchargement vidéo requiert un fichier proposé par la source : il n’est pas disponible pour chaque flux. La capture d’image est indisponible pendant une lecture protégée.

Un lecteur externe intégré peut avoir ses propres commandes et des possibilités différentes du lecteur Arachnéa. En mode de sécurité **Confirmation**, il peut demander de cliquer sur **Charger le lecteur** avant de s’ouvrir.

### Enregistrer un fichier ou une image

Ouvrez **Téléchargements** et sélectionnez l’élément souhaité : fichier vidéo, sous-titres, chapitres ou aperçus de navigation (« storyboard »), selon ce qui est proposé. Les sous-titres générés par traduction peuvent également être disponibles après leur génération. Suivez ensuite le téléchargement dans votre navigateur.

Pour conserver l’image affichée, choisissez **Prendre une capture d’écran** dans ce même menu. Cette commande enregistre l’image vidéo, sans l’interface de l’application. Elle peut être absente ou échouer selon la protection et l’accès à la vidéo.

### Utiliser plusieurs onglets sur ordinateur

Dans l’application de bureau, vous pouvez ouvrir plusieurs onglets lorsque ce mode de navigation est actif. Un onglet masqué peut continuer sa lecture : mettez-le en pause si vous ne souhaitez plus l’entendre. Fermer un onglet arrête sa page. Dans un navigateur, utilisez les onglets habituels du navigateur.

## 5. Choisir l’audio et les sous-titres

### Pour la vidéo en cours

1. Ouvrez **Piste audio** pour choisir parmi les pistes disponibles.
2. Ouvrez **Sous-titres**, puis choisissez une langue ou désactivez-les.
3. Dans les paramètres des sous-titres, ajustez leur apparence et, si nécessaire, leur **Décalage (s)** : une valeur positive les retarde, une valeur négative les avance.

Le fournisseur doit proposer les pistes correspondantes. Ces réglages ne peuvent pas retirer des sous-titres incrustés dans l’image.

### Mémoriser ses préférences

1. Ouvrez **Paramètres** depuis l’avatar ou la navigation.
2. Dans **Langues audio préférées** et **Sous-titres**, définissez vos langues préférées, leur ordre de priorité et l’audiodescription si vous la souhaitez.
3. Ajustez l’apparence des sous-titres : police, taille, couleurs, fond et contour.
4. Cliquez sur **Enregistrer**.

La traduction intégrée nécessite une piste source exploitable et un service de traduction compatible activé par l’administrateur. L’option **Générer par traduction** autorise la génération lorsqu’une langue préférée manque ; elle n’ajoute pas de piste audio doublée.

Vous pouvez aussi activer **Autoriser la traduction des sous-titres par le navigateur**, sélectionner une piste puis lancer la traduction de page du navigateur. Le résultat dépend de celui-ci ; cette option ne traduit pas les sous-titres incrustés, les lecteurs externes ni l’affichage vidéo natif en image dans l’image.

## 6. Retrouver ses favoris et sa progression

1. Sur la fiche d’un programme, utilisez **Ajouter un signet**.
2. Retrouvez-le dans **Favoris** sur l’accueil concerné. Dans un accueil personnalisé, activez **Afficher les signets** si nécessaire.
3. Rouvrez le programme pour retrouver la progression enregistrée lorsque sa reprise est disponible.
4. Pour le retirer, utilisez **Supprimer le signet**.

Les accueils des services affichent leurs propres favoris. Les favoris et leur progression appartiennent au profil sélectionné : vérifiez votre profil si vous ne les retrouvez pas.

La progression est enregistrée régulièrement et lors des interruptions de lecture. Avant de fermer l’application, laissez les sauvegardes en attente se terminer. Une fermeture brutale ou une perte de connexion peut faire perdre les dernières secondes non enregistrées. Les modifications personnelles ne disposent pas d’un mode d’enregistrement hors connexion.

## 7. Composer ses accueils

![Un accueil personnalisé](screenshots/fr/home.png)

### Créer un accueil

1. Si les commandes d’édition sont masquées, ouvrez **Paramètres → Affichage → Boutons d’édition** et rendez-les visibles, puis enregistrez.
2. Utilisez la commande de gestion à côté du groupe **Accueil** dans la navigation.
3. Cliquez sur **Ajouter accueil**, puis donnez-lui un nom distinct.
4. Utilisez **Ajouter du contenu depuis un service…** et sélectionnez les éléments souhaités : bannières, catégories ou sections.
5. Vérifiez le brouillon puis cliquez sur **Enregistrer**.

Vous pouvez également commencer depuis un service avec **Créer depuis l’accueil de ce service**, ou utiliser le bouton d’ajout à un accueil près d’une catégorie ou d’une section. Choisissez alors un accueil existant ou créez-en un, puis préparez et enregistrez le brouillon.

### Choisir ce qu’une catégorie apporte

| Choix | Résultat |
| --- | --- |
| **Raccourci** | Un accès à la catégorie sur votre accueil |
| **Contenu de la catégorie** | Les sections de la catégorie directement dans votre accueil, lorsque le service le permet |
| Une section précise | Seulement la section sélectionnée |

Dans l’éditeur, seuls les éléments explicitement ajoutés sont retenus. Les catalogues évoluent chez leurs fournisseurs : un élément ajouté est une référence à leur contenu, pas une copie vidéo conservée dans Arachnéa.

![Éditeur d’accueil personnalisé](screenshots/fr/home-editor.png)

### Organiser et choisir l’accueil par défaut

Utilisez **Monter** et **Descendre** pour réorganiser les éléments. Vous pouvez personnaliser les titres et les options d’affichage, retirer des contributions, afficher les favoris ou fusionner les sections par titre. Enregistrez pour appliquer les changements ; **Annuler** abandonne le brouillon.

Dans la gestion des accueils, cochez l’accueil qui doit s’ouvrir au démarrage et lorsque vous cliquez sur le logo. Décochez-le pour revenir à **Tout**, c’est-à-dire la liste des sources. Le lien **Accueil** de la navigation reste un accès à cette liste.

Supprimer un accueil supprime sa composition. Retirer une catégorie ou une section de cet accueil ne supprime pas le contenu chez son fournisseur. Si une référence devient introuvable, ouvrez l’éditeur pour la remplacer ou la retirer.

## 8. Regarder les directs

1. Choisissez **Directes** dans la navigation.
2. Cliquez sur le nom ou le logo d’une chaîne pour ouvrir son flux actuel.
3. Parcourez le **Programme TV** et changez de jour avec les flèches ou le champ de date.
4. Utilisez **Maintenant** pour revenir au jour et à l’heure actuels, ou **Actualiser** pour recharger le guide.

![Directs et programme TV](screenshots/fr/live.png)

Le guide peut défiler horizontalement et verticalement. Sur ordinateur, laissez le pointeur sur un programme pour consulter les détails disponibles. Les horaires sont affichés dans votre heure locale.

Seuls les programmes identifiés comme actuellement diffusés et dont les bornes horaires sont connues peuvent être sélectionnés pour ouvrir le direct. Les programmes passés ou futurs ne déclenchent pas un replay ni un enregistrement. Le nom ou le logo de la chaîne permet toujours de demander son direct, même lorsque vous consultez un autre jour.

Certaines chaînes n’ont pas de grille, ou seulement quelques créneaux. **Fin non communiquée** indique une information manquante. Si le rechargement échoue, le dernier guide peut rester affiché avec un avertissement : il peut être périmé.

## 9. Gérer ses profils et préférences

### Changer ou modifier un profil

1. Cliquez sur votre avatar.
2. Choisissez **Changer de profil** pour passer à un autre espace, ou **Gérer les profils** pour les administrer.
3. Dans la gestion, créez un profil ou utilisez **Modifier** pour changer son nom et son avatar.
4. Enregistrez vos modifications.

![Gestion des profils](screenshots/fr/profiles-management.png)

La limite par défaut est de trois profils par compte ; l’administrateur peut la modifier. Chaque profil possède ses accueils, favoris, progression et préférences. Les profils ne sont pas des comptes séparés avec des mots de passe individuels.

La suppression d’un profil efface ses données personnelles et nécessite une confirmation. Vérifiez le nom avant de confirmer.

### Régler l’interface

Ouvrez **Paramètres** depuis l’avatar ou la navigation. Les rubriques permettent de modifier la langue, le thème, les vignettes, les présentations, les fonds et les préférences du lecteur. Sur grand écran, la liste à gauche permet de rejoindre une rubrique.

![Paramètres de l’interface et du lecteur](screenshots/fr/settings.png)

Cliquez sur **Enregistrer** pour appliquer le brouillon ou sur **Annuler** pour l’abandonner. Si un autre appareil a modifié les mêmes réglages, vérifiez les valeurs proposées avant de réappliquer vos changements.

| Vous retrouvez avec le même profil sur la même instance | Restent propres à l’appareil ou au navigateur |
| --- | --- |
| Identité, langue et thème du profil | Volume et son coupé |
| Accueils, sections épinglées, favoris et progression enregistrée | Qualité choisie, lecture automatique et sauts automatiques |
| Préférences audio et de sous-titres du profil | Lecteur étendu par défaut, autorisation de traduction par le navigateur et état de navigation |

Pour modifier votre mot de passe Arachnéa, ouvrez **Gérer les profils**, puis remplissez **Modifier le mot de passe** avec votre mot de passe actuel, le nouveau et sa confirmation. Validez avec **Enregistrer le mot de passe**. Ce changement concerne le compte, donc tous ses profils.

Pour vous déconnecter, ouvrez l’avatar puis **Se déconnecter**. En cas d’oubli du mot de passe Arachnéa, demandez une réinitialisation à l’administrateur : elle ferme les sessions du compte et impose un nouveau changement de mot de passe.

## 10. Administration

Cette partie s’adresse à la personne qui installe ou gère l’instance Arachnéa. Les réglages administrateur concernent l’ensemble de l’instance et ses utilisateurs. Les réglages personnels de lecture, de thème et d’accueil restent dans l’interface publique.

### 10.1. Ouvrir la console et se connecter

Depuis l’écran de connexion public, cliquez sur **Administration**. Dans l’application de bureau, vous pouvez également utiliser **Paramètres → Administration → Ouvrir l’administration** pour ouvrir la fenêtre dédiée.

Dans un navigateur, la console se trouve sous `admin/` à l’adresse de votre instance : par exemple `http://localhost:8080/admin/`, ou `http://localhost:8080/arachnea/admin/` si une racine `arachnea` est configurée.

| Mode d’utilisation | Accès administrateur |
| --- | --- |
| Application de bureau, fenêtre d’administration native | Pas de connexion administrateur supplémentaire |
| Navigateur connecté à une instance en mode serveur | Connexion avec le mot de passe administrateur |

Le mot de passe administrateur est distinct des mots de passe des comptes Arachnéa et des fournisseurs vidéo. Au premier lancement du serveur sans mot de passe permanent, un mot de passe temporaire est indiqué dans sa sortie de démarrage.

Pour définir ou changer le mot de passe permanent en mode serveur :

1. Ouvrez **Paramètres → Changer le mot de passe admin**.
2. Saisissez le mot de passe actuel si un mot de passe permanent existe déjà.
3. Choisissez un nouveau mot de passe d’au moins huit caractères et confirmez-le.
4. Cliquez sur **Changer le mot de passe**.

Utilisez **Déconnexion** pour fermer la session administrateur dans le navigateur. Les cartes de configuration du serveur web et du mot de passe administrateur ne sont pas proposées dans la fenêtre native de bureau ; ses paramètres se concentrent sur l’application et les profils.

### 10.2. Lire le tableau de bord

La console s’ouvre sur **Tableau de bord**. Chaque carte indique le nombre de services activés par rapport au total du groupe. Cliquez sur une carte pour ouvrir ce groupe, ou utilisez la navigation latérale. **Actualiser** recharge les indicateurs.

| Groupe | Rôle |
| --- | --- |
| **Services de streaming** | Catalogues, recherches, fiches et directs des fournisseurs vidéo |
| **Hébergeurs de streaming** | Résolution des lecteurs utilisés par certaines sources |
| **Proxys** | Fournisseurs de listes de relais pour le routage géographique |
| **Pays IP** | Détection du pays d’une adresse IP et du pays de connexion |
| **Services de traduction** | Fournisseurs utilisés pour traduire les sous-titres |

Le tableau de bord signale aussi l’absence de compte utilisateur ou de mot de passe administrateur permanent. Les compteurs décrivent l’activation des services : ils ne constituent pas une vérification de lecture de chaque programme.

Le sélecteur de langue et le bouton clair/sombre de la barre supérieure règlent la présentation de la console, indépendamment du profil public.

### 10.3. Gérer les comptes utilisateur

**Créer le premier compte ou un compte supplémentaire :**

1. Ouvrez **Utilisateurs**, puis cliquez sur **Ajouter**.
2. Renseignez l’**Identifiant** et le **Mot de passe temporaire**.
3. Choisissez si **L’utilisateur doit changer son mot de passe à la prochaine connexion**. Cette option est activée par défaut à la création.
4. Cliquez sur **Créer un compte** et attendez la confirmation.
5. Communiquez les identifiants à l’utilisateur. Celui-ci se connecte dans l’interface publique et crée son premier profil.

**Réinitialiser un mot de passe oublié :** sur la ligne du compte, utilisez l’action **Réinitialiser le mot de passe**, saisissez le nouveau mot de passe temporaire et validez. Cette opération révoque les sessions du compte et impose un changement de mot de passe à sa prochaine connexion.

La colonne **Changement requis** permet aussi de demander un changement à la prochaine connexion sans choisir un autre mot de passe à la place de l’utilisateur.

**Supprimer un compte :** utilisez l’action de suppression sur sa ligne, vérifiez l’identifiant dans la confirmation puis validez. La suppression efface le compte, ses sessions, tous ses profils et leurs données personnelles. Elle est irréversible.

**Actualiser** recharge la liste. Si une création ou une suppression n’a pas reçu de confirmation, actualisez avant de recommencer. Une liste actualisée ne permet pas de confirmer quel mot de passe a été enregistré après une réinitialisation interrompue.

### 10.4. Régler la limite de profils

1. Ouvrez **Paramètres → Profils utilisateurs**.
2. Renseignez le **Nombre maximal de profils par compte** avec un entier positif.
3. Cliquez sur **Enregistrer le plafond**, le bouton propre à cette carte.

La limite par défaut est de trois profils. Une baisse conserve les profils existants et empêche les nouvelles créations tant que le plafond est atteint. Cette limite s’applique à chaque compte ; elle ne définit pas le nombre de comptes de l’instance.

### 10.5. Activer les sources, leurs identifiants et leurs options

**Choisir les sources :**

1. Ouvrez le groupe voulu, par exemple **Services de streaming**.
2. Utilisez **Rechercher un service** et les filtres disponibles, comme **Langues**, **Pays** ou **Contenu**, pour retrouver une source.
3. Activez ou désactivez son interrupteur.
4. Si l’interface indique qu’un rechargement est nécessaire, cliquez sur **Recharger la configuration** et vérifiez le résultat.
5. Revenez dans l’interface publique et rechargez la page pour vérifier le catalogue concerné.

L’interrupteur collectif agit uniquement sur les services affichés par les filtres. En cas d’échec pendant une opération collective, vérifiez l’état de chaque source : certaines modifications peuvent déjà avoir été enregistrées.

L’action **Réinitialiser** de l’activation rétablit le choix par défaut prévu pour cette source ; elle ne supprime pas ses identifiants et ne réinitialise pas les profils utilisateur.

**Renseigner les identifiants d’un fournisseur :** ouvrez **Identifiants** sur la source, saisissez son login et son mot de passe puis cliquez sur **Enregistrer**. Si un compte fournisseur est nécessaire, le lien **Créer un compte** ouvre son site. Utilisez un compte avec identifiant ou adresse e-mail et mot de passe : la connexion via Google ou un autre fournisseur OAuth n’est pas prise en charge par ce formulaire.

Lorsqu’une activation demande des identifiants absents, choisissez **Ajouter des identifiants et activer**, ou **Activer sans identifiants** si vous souhaitez poursuivre ainsi. L’activation seule ne fournit ni compte ni abonnement. **Effacer** retire les identifiants conservés par Arachnéa sans supprimer le compte chez le fournisseur.

**Modifier une option de source :** ouvrez **Options** lorsque cette commande est proposée, modifiez les champs puis enregistrez. **Rétablir les valeurs par défaut** prépare un brouillon qu’il faut encore enregistrer ; **Annuler** l’abandonne. Rechargez ensuite la configuration lorsque cela est demandé. Les options disponibles dépendent de la source, par exemple une adresse de site ou une édition nationale.

La console gère les sources déjà installées. L’ajout d’une nouvelle source YAML et son enregistrement dans les fichiers de services relèvent de l’installation ; voir le [guide des sources](specifications/arachnea-stream-fr.md) et les [indications de contribution](../CONTRIBUTING.md).

### 10.6. Préparer la géolocalisation et la traduction

**Pour le routage géographique :** activez les fournisseurs utiles dans **Proxys** et **Pays IP**, puis rechargez la configuration si nécessaire. Les sources compatibles peuvent alors demander des relais dans les pays acceptés par leurs fournisseurs. Les listes de proxys sont chargées à la demande ; un rechargement de configuration ne garantit pas qu’un relais sera immédiatement disponible.

Dans **Paramètres → Application → Pays courant**, laissez le champ vide pour la détection automatique, ou renseignez votre pays réel avec deux lettres majuscules, par exemple `FR`, `BE` ou `LU`, pour remplacer cette détection. Ce champ indique le pays de départ à Arachnéa : y saisir `FR` ne transforme pas votre connexion en connexion française et ne choisit pas à lui seul un proxy français.

L’accès à une vidéo géorestreinte dépend des relais disponibles et des contrôles du fournisseur. Si aucun relais approprié n’est trouvé, une connexion directe peut être tentée et rester refusée par le fournisseur.

**Pour la traduction des sous-titres :** ouvrez **Services de traduction**, activez un fournisseur compatible et renseignez ses identifiants ou options lorsqu’ils sont proposés. Appliquez le rechargement demandé. Les utilisateurs peuvent ensuite autoriser **Générer par traduction** dans leurs préférences de sous-titres. La traduction nécessite une piste source exploitable et une langue prise en charge ; elle ne crée pas une piste audio doublée.

### 10.7. Configurer l’application et le serveur web

Ouvrez **Paramètres**. Les réglages affichés peuvent varier entre la console web et la fenêtre native, ainsi que selon les options imposées au lancement.

| Réglage | Utilisation |
| --- | --- |
| **Port du serveur** | Port utilisé pour joindre l’interface web, par exemple `8080` |
| **Mode réseau : Local** | Accès depuis la machine qui exécute Arachnéa uniquement |
| **Mode réseau : Privé** | Accès depuis cette machine et ses réseaux locaux |
| **Mode réseau : Public** | Accepte aussi les clients provenant d’autres réseaux |
| **Racine d’entrée** | Préfixe de l’adresse web, par exemple `arachnea` pour une interface sous `/arachnea/` |
| **Pays courant** | Détection automatique ou correction du pays de départ décrit ci-dessus |
| Tailles du cache disque et mémoire | Espace maximal réservé au cache ; choisissez l’unité `K`, `M` ou `G` dans le formulaire |
| Taille de bloc du cache | Réglage de stockage dont la valeur doit respecter les contraintes affichées, notamment un multiple de `4 K` et une taille inférieure ou égale aux limites disque et mémoire |
| **Exécutable Chrome** | Navigateur utilisé par les sources qui nécessitent le navigateur intégré au traitement des requêtes |

En mode serveur, le passage au mode **Local** depuis la console exige une connexion depuis la machine elle-même et un processus Arachnéa lancé avec des privilèges élevés. Ce choix peut être indisponible dans votre session. Le mode **Public** ne configure pas à lui seul le routeur, le pare-feu ou HTTPS ; pour une publication distante, suivez le [guide d’hébergement](../arachnea-docker/README.md).

Cliquez sur **Enregistrer** pour soumettre les réglages généraux. Le message indique s’ils ont été appliqués immédiatement ou nécessitent un redémarrage. Si le port ou la racine change, la console peut vous rediriger vers la nouvelle adresse ; mettez également à jour les adresses utilisées sur les autres appareils.

Une valeur imposée par la **Ligne de commande** peut être non modifiable dans la console. Modifiez alors les options de lancement de l’instance. Les changements de chemin Chrome s’appliquent aux prochaines sessions du navigateur ; une session déjà ouverte peut nécessiter un rechargement de configuration ou un redémarrage.

### 10.8. Proposer le proxy Arachnéa à un autre logiciel

La carte **Paramètres → Arachnéa Proxy**, disponible dans la console web complète, concerne l’utilisation du proxy par d’autres logiciels. Elle est distincte du groupe **Proxys**, qui fournit les listes de relais pour les sources Arachnéa.

1. Activez **Activer le mode proxy local**.
2. Choisissez le port et le mode réseau souhaités, puis enregistrez les paramètres généraux.
3. Vérifiez le **Port effectif** et le mode réseau affichés après application.
4. Dans **Clés API**, renseignez un **Nom de la clé**, puis cliquez sur **Créer une clé API**.
5. Copiez immédiatement la clé : sa valeur n’est affichée qu’une fois.
6. Configurez l’autre logiciel avec l’adresse et le port du proxy. Le mot de passe est la clé API ; le nom d’utilisateur peut être vide ou `default`. Des options peuvent aussi être passées dans ce nom, par exemple `countries=BE,FR`.

Pour retirer cet accès, utilisez **Révoquer** sur la clé et confirmez. Les nouvelles authentifications sont refusées ; les tunnels déjà établis peuvent continuer pendant trente secondes au maximum.

Quand l’accès utilisateur au proxy est désactivé, les clés enregistrées sont conservées mais refusées ; l’accès interne d’Arachnéa reste local avec un port automatique. L’authentification du proxy utilise une connexion HTTP non chiffrée : prévoyez un transport sécurisé pour un accès distant.

### 10.9. Recharger, vérifier et sauvegarder

**Recharger la configuration** applique les modifications de services sans devoir systématiquement redémarrer toute l’application. Consultez le résultat de chaque groupe : une erreur sur l’un d’eux ne permet pas de conclure que tous les autres ont échoué ou réussi. Le rechargement peut interrompre les opérations qui utilisaient le navigateur interne ; réessayez le chargement concerné après l’opération.

Après une modification, vérifiez le résultat dans l’interface publique : source visible, recherche ou fiche accessible, puis lecture si nécessaire. En cas de problème, relevez le groupe, la source et le message affiché dans **Détails techniques**, sans transmettre de mot de passe ni de clé API.

Pour sauvegarder ou déplacer une instance, arrêtez-la et conservez l’ensemble de ses données et de sa configuration selon la [procédure de sauvegarde et restauration](../server/crates/arachnea-stream/README.md#profile-backup-and-restore). Les emplacements dépendent du type d’installation. Deux installations indépendantes ne partagent pas automatiquement leurs comptes, profils ou accueils.

## 11. Résoudre les problèmes courants

| Problème | Action à essayer |
| --- | --- |
| Aucun compte disponible | Demandez un compte à l’administrateur ou suivez la première configuration. |
| Connexion refusée | Utilisez les identifiants Arachnéa ; vérifiez si un changement de mot de passe est demandé. |
| Aucun service visible | Faites vérifier les sources activées par l’administrateur, puis rechargez. |
| Recherche vide | Essayez un autre titre et retirez les filtres ; certaines sources ne proposent pas la recherche. |
| Catalogue ou section indisponible | Utilisez **Réessayer**. Si le problème persiste, signalez le service et la page concernés. |
| Vidéo inaccessible | Essayez un autre serveur proposé et vérifiez l’accès sur le site source : pays, abonnement, connexion fournisseur ou retrait du contenu peuvent intervenir. |
| Commande absente du lecteur | Ouvrez **Plus de contrôles** ; si elle reste absente, elle n’est peut-être pas disponible pour ce flux ou ce navigateur. |
| Sous-titres absents | Vérifiez les pistes disponibles. Une traduction exige une piste exploitable et un service compatible configuré. |
| Guide TV incomplet | Certaines sources fournissent peu ou pas de programmes. Essayez **Actualiser** ; le direct reste accessible par la chaîne. |
| Favoris ou accueils manquants | Vérifiez le compte, le profil et l’adresse de l’instance. Les anciennes données locales du navigateur ne sont pas importées automatiquement. |
| Modifications non enregistrées | Rétablissez la connexion, vérifiez les sauvegardes en attente et rechargez les données concernées avant de réappliquer un brouillon en conflit. |
| Accueil personnel partiellement vide | Vérifiez la disponibilité des sources, puis remplacez ou retirez les références introuvables dans l’éditeur. |

Pour signaler un problème, indiquez la version d’Arachnéa, votre système ou navigateur, la source, le programme et les étapes suivies. Joignez le message d’erreur utile et une capture dépourvue d’informations personnelles. Ne transmettez pas de mot de passe.
