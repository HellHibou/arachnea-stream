<p align="center">
  <img src="server/crates/arachnea-stream/icons/icon.png" alt="Logo d’Arachnéa Stream" width="100" />
</p>

# Arachnéa Stream

**Vos plateformes vidéo, réunies dans une interface qui vous ressemble.**

Explorez films, séries, animés, documentaires et chaînes en direct depuis plusieurs sources. Recherchez parmi les services, composez vos propres accueils et gardez vos favoris à portée de main.

[English](README.md) · **Français**

[Télécharger](https://github.com/HellHibou/arachnea-stream/releases) · [Manuel utilisateur](docs/USER_GUIDE.fr.md) · [Premiers pas](#premiers-pas)

![Un accueil personnalisé dans Arachnéa Stream](docs/screenshots/fr/home.png)

## Découvrez davantage de contenus, au même endroit

Retrouvez l’accueil, les sélections et les catégories de chaque service dans une interface commune. Vous cherchez un titre précis ? Lancez une recherche parmi les services activés, puis affinez les résultats par source ou type de contenu.

![Recherche parmi plusieurs sources vidéo](docs/screenshots/fr/search.png)

## Enrichissez votre catalogue avec de nouvelles sources

Arachnéa peut accueillir de nouveaux services grâce à des fichiers de sources au format **YAML**, sans modifier le code de l’application. Ces fichiers décrivent comment retrouver les contenus d’un fournisseur pour les intégrer à l’interface : navigation, recherche et lecture, selon les possibilités de la source.

## Dépassez les restrictions géographiques

Le routage géographique intégré permet de contourner certaines restrictions de localisation en passant par des **proxys situés dans les pays acceptés par le fournisseur**. Pour les sources compatibles, Arachnéa peut sélectionner automatiquement un relais adapté afin d’accéder à des contenus normalement indisponibles depuis votre pays. Le résultat dépend de la disponibilité des relais et des contrôles du fournisseur.

## Composez un accueil à votre image

Un accueil pour les soirées cinéma, un autre pour les documentaires ou vos chaînes préférées : rassemblez des sections de plusieurs services, ajoutez des raccourcis vers des catégories, choisissez vos bannières et organisez le tout à votre convenance. Définissez votre accueil préféré comme page de démarrage.

Ajoutez des programmes à vos favoris et retrouvez votre progression enregistrée. Chaque profil dispose de son propre espace.

## Profitez du visionnage

Ouvrez la fiche d’un programme, choisissez une saison et sélectionnez un épisode. Le lecteur intégré rassemble les commandes de lecture, l’audio et les sous-titres, avec le plein écran, un lecteur étendu et l’image dans l’image lorsque ces modes sont pris en charge.

Selon la vidéo, vous pouvez aussi choisir la qualité, adapter la vitesse, parcourir les chapitres, enchaîner les épisodes ou télécharger les fichiers proposés par le lecteur. Personnalisez l’apparence des sous-titres et vos langues préférées ; leur traduction est disponible avec un service de traduction compatible configuré.

![Fiche d’un programme et lecteur intégré](docs/screenshots/fr/entry.png)

## Retrouvez les programmes en direct

Parcourez les chaînes et leur programme TV. Changez de date dans le guide, revenez à **Maintenant** et ouvrez le direct d’une chaîne. La couverture du guide dépend des informations fournies par chaque service.

![Chaînes en direct et programme TV](docs/screenshots/fr/live.png)

## Un espace personnel pour chacun

Choisissez votre profil, votre avatar, la langue de l’interface et votre thème de couleur. Vos accueils, favoris et progressions enregistrées vous suivent lorsque vous utilisez le même profil sur la même instance d’Arachnéa depuis un autre appareil. Certains choix de lecture et d’affichage restent propres à l’appareil.

![Profils personnels](docs/screenshots/fr/profiles.png)

## Sur votre ordinateur ou dans votre navigateur

| Votre utilisation | Ce qu’il vous faut |
| --- | --- |
| Application de bureau | Une version pour Windows, macOS ou Linux |
| Navigateur web, y compris sur mobile | L’adresse d’une instance Arachnéa en fonctionnement et un compte sur celle-ci |

L’interface web s’adapte aux petits écrans. Arachnéa a besoin d’une connexion internet pour accéder aux fournisseurs et d’une connexion à son instance pour enregistrer les données personnelles.

<p align="center">
  <img src="docs/screenshots/fr/mobile.png" alt="La liste des sources vidéo dans un navigateur sur petit écran" width="240" />
</p>

## Premiers pas

1. [Téléchargez une version](https://github.com/HellHibou/arachnea-stream/releases) pour votre ordinateur, ou ouvrez l’adresse communiquée par la personne qui héberge votre instance.
2. Connectez-vous avec un compte utilisateur Arachnéa. Pour une première installation, ouvrez **Administration** depuis l’écran de connexion et créez un compte dans **Utilisateurs**.
3. Remplacez le mot de passe temporaire si cela vous est demandé, puis créez votre premier profil.
4. Choisissez un service vidéo, recherchez un programme et commencez à explorer.

Le [manuel utilisateur](docs/USER_GUIDE.fr.md) vous accompagne dans la première configuration, le visionnage et la personnalisation de vos accueils.

## À propos des sources

Arachnéa Stream rassemble des sources tierces : il n’héberge pas leurs médias et ne remplace pas leurs abonnements. Les catalogues et les options du lecteur dépendent des services activés, de votre pays, des conditions d’accès des fournisseurs et du contenu. Une source peut devenir temporairement indisponible lorsque son fournisseur évolue.

Utilisez les sources et contenus auxquels vous êtes autorisé à accéder, conformément à la législation et aux conditions des fournisseurs.

## Le projet et sa communauté

- [Contribuer](CONTRIBUTING.md)
- [Compilation et développement](docs/BUILDING.md)
- [Hébergement avec Docker](arachnea-docker/README.md)
- [Spécifications du format des sources](docs/specifications/)
- [Historique des changements](CHANGELOG.md)
- [Signaler une vulnérabilité](SECURITY.md)

### Skills du projet

- #build-yaml-source - Créer ou mettre à jour une source YAML Arachnéa à partir des adresses du fournisseur et des spécifications maintenues.
- #update-readme - Maintenir les README Arachnéa, les commandes de compilation, les présentations des crates et la liste des skills du projet.

## Licence

Arachnéa Stream est disponible sous [licence MIT](LICENSE-MIT) ou [Apache License 2.0](LICENSE-APACHE), au choix. Sauf indication contraire explicite, les contributions sont proposées sous ces deux licences, sans conditions supplémentaires.
