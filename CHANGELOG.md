# Changelog

Toutes les modifications notables de Ynov Desktop sont consignées dans ce fichier.

Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) et le projet respecte le [versionnage sémantique](https://semver.org/lang/fr/).

## [Unreleased]

## [2.0.0] - 2026-12-11

### Modifié

- **Nouveau logo** (direction artistique v2) partout : icône de l'application et de l'installeur, barre des tâches, menu Démarrer, zone de notification, barre de titre, favicon et logos de l'interface (versions claire et sombre) ; les petites tailles (16 à 32 px) utilisent une variante sans ombre, plus lisible.
- **Nouvelle direction artistique** (fondations) : couleurs, polices Outfit et Inter embarquées, coins arrondis, boutons en pilule avec halo, contrôles segmentés façon iOS, cartes sans bordure ; la couleur d'accent propose les sept couleurs du logo (bleu par défaut) et une couleur retirée devient la plus proche.
- **Barre latérale, en-têtes, recherche rapide et bannière de mise à jour** dans la nouvelle direction artistique : logo clair ou sombre selon le thème, chaque rubrique a sa pastille d'icône de couleur (Aujourd'hui orange, Cours vert, Devoirs turquoise, Calendrier violet, Notes rose, Extranet indigo, Messagerie, Teams et OneDrive bleu, une couleur fixe pour chaque site ajouté), rubrique active en carte, titres en Outfit ; l'accueil s'appelle désormais « Aujourd'hui » dans la barre latérale.
- **Paramètres** refaits dans la nouvelle direction artistique : cartes groupées aux coins arrondis, une pastille d'icône colorée devant chaque réglage, interrupteurs, listes et boutons en pilule, mêmes réglages et même comportement.
- **Accueil, écran de bienvenue et assistant de configuration** à la nouvelle direction artistique : grande salutation en Outfit avec le prénom au dégradé du logo, carte du prochain cours mise en avant par un halo, cartes de cours avec leur barre de couleur comme sur le site, barre au dégradé sous « Dernières notes » et « À rendre cette semaine » ; logo et signature « Ynov Desktop » sur l'écran de bienvenue et l'assistant, boutons en pilule, grandes cartes arrondies et progression au dégradé du logo.
- **Cours, Calendrier, Notes, Devoirs, Extranet et sites intégrés** dans la nouvelle direction artistique : cartes de cours et d'échéances avec leur barre de couleur, chaque matière et chaque cours gardant la même couleur du logo sur toutes les pages, notes et moyennes en puces, événements et abonnements iCal aux couleurs de la DA (les couleurs déjà choisies passent à la plus proche), barre d'outils des sites en pilule ; la vue semaine défile au lieu de s'écraser dans une fenêtre étroite.

## [1.1.1] - 2026-12-09

### Ajouté

- Crédit « Made with ❤ by Dyskolos_ » (lien vers dyskolos.fr) en bas de **Paramètres** et à côté du numéro de version, en bas de la barre latérale.

### Corrigé

- **Notes → Ouvrir Hyperplanning** : le bouton « Mes notes » est maintenant à gauche du titre et ne se superpose plus aux boutons de la barre d'outils ; l'en-tête des sites intégrés passe à la ligne au lieu de glisser sous les boutons quand la fenêtre est étroite.

## [1.1.0] - 2026-12-09

### Ajouté

- **Notes Hyperplanning dans l'application** : la page Notes affiche vos notes Hyperplanning (matière, intitulé, date, note avec son barème, « Abs », « Disp »…, coefficient, moyenne, plus basse et plus haute note de la classe, moyennes par matière et moyenne générale quand Hyperplanning les donne), par matière ou les plus récentes d'abord ; les notes Moodle restent dans le second onglet et la page Hyperplanning à un clic (« Ouvrir Hyperplanning »). Les notes sont lues dans la page Hyperplanning déjà connectée (même session, connexion YNOV automatique), sans autre identifiant ni rien envoyer à Hyperplanning, et gardées pour être consultables hors ligne. États clairs : adresse à renseigner, connexion à refaire (bouton pour ouvrir Hyperplanning), notes introuvables.
- **Notes Hyperplanning de la rubrique « Résultats »** : c'est cette rubrique qu'ouvre la lecture des notes, et ce qu'elle affiche qui est gardé.
- **Notes Moodle de l'année en cours seulement** : l'onglet Moodle de la page Notes et la carte « Dernières notes » de l'accueil n'affichent plus que les notes de l'année scolaire (depuis le 1er septembre) ; une note sans date compte selon la date de début de son cours, et le nombre de notes sans date écartées est indiqué.
- **Accueil** : la carte « Dernières notes » montre les notes Hyperplanning (celles de Moodle tant qu'Hyperplanning n'est pas renseigné ou n'a pas encore de note).
- **Nouvelle note Hyperplanning** : une notification Windows « Nouvelle note en <matière> : <note> » sous l'interrupteur « Nouvelles notes » de **Paramètres → Notifications** ; la page Hyperplanning est relue masquée à l'intervalle de synchronisation (30 minutes par défaut), le premier passage ne signale rien et plusieurs notes à la fois sont regroupées.
- **Assistant de configuration** au premier lancement : en quelques étapes animées (Bienvenue, Compte YNOV, Moodle, Hyperplanning, Emploi du temps, Préférences, récapitulatif), tout se règle sans passer par Paramètres, avec une marche à suivre pour trouver les liens Hyperplanning et iCal et un bouton « Coller » ; les étapes facultatives peuvent être passées. Il ne s'affiche pas pour qui avait déjà une session Moodle ou un compte YNOV enregistré, et se relance depuis **Paramètres → Assistant de configuration**.
- **Nouvelles notes** : une notification Windows « Nouvelle note en <cours> : <élément> » (avec la note) quand une note Moodle apparaît ou change, vérifiée toutes les 10 minutes ; plusieurs notes à la fois sont regroupées en une seule notification. Les notes déjà présentes ne sont pas signalées.
- **Paramètres → Notifications** : l'interrupteur général des notifications Windows, puis un interrupteur par type (rappel avant les cours, devoirs à rendre, nouvelles notes, notifications Moodle), le délai du rappel de cours (5, 10, 15 ou 30 minutes) et l'horizon des rappels de devoirs (24 h, 48 h ou une semaine) ; « Tester » affiche une notification d'exemple. Par défaut, tout reste comme avant : tout activé, 15 minutes et 24 heures.
- **Accueil « Aujourd'hui »** : le prochain cours en tête de page (salle et compte à rebours : « dans 25 min », « en cours, fin à 11 h 30 », sinon le premier cours de demain), les devoirs Moodle à rendre cette semaine (retards signalés, un clic ouvre le devoir) et les 5 dernières notes, au-dessus de la frise du jour et des notifications.
- Messagerie, Teams et OneDrive se connectent tout seuls avec le compte YNOV enregistré dans **Paramètres → Compte YNOV** (le même que pour l'extranet) : la connexion Microsoft choisit ce compte dans la liste des comptes, saisit l'adresse e-mail puis le mot de passe et répond « Oui » à « Rester connecté ? ». Une seule tentative par étape (un mot de passe refusé n'est jamais renvoyé) ; la validation en deux étapes (Microsoft Authenticator, code) reste à faire soi-même.
- **Messages non lus** de Messagerie et Teams en un coup d'œil : une pastille sur leur rubrique de la barre latérale (« 99+ » au-delà de 99) et sur l'icône de la barre des tâches (total, « 9+ » au-delà de 9 ; nombre exact dans l'infobulle de la zone de notification), mises à jour en moins d'une minute même site fermé. Avec un compte YNOV enregistré, les deux sites se chargent masqués au lancement (environ 0,5 à 1 Go de mémoire ; masquer leur rubrique dans **Paramètres → Barre latérale** l'évite). Seul le nombre est lu, jamais le contenu des messages.

### Supprimé

- Rubrique **Support** : elle disparaît de la barre latérale, de **Paramètres → Sites**, de **Paramètres → Barre latérale** et de la recherche rapide (Ctrl+K). Sa place, son masquage et son adresse enregistrés sont oubliés ; si elle était la page de démarrage, l'application s'ouvre sur l'accueil.

### Modifié

- Interface plus soignée : gris plus calmes en couches discrètes, ombres douces, échelle typographique et chiffres alignés, champs et anneau de focus à la couleur d'accent, cartes de cours qui se soulèvent au survol, états vides et erreurs avec une pastille colorée, chargement avec reflet (immobile si les animations sont réduites) ; Cours, Devoirs, Notes et Calendrier mieux hiérarchisés (types d'activités colorés, urgence des devoirs, notes colorées). Contraste WCAG AA vérifié en clair et en sombre avec chaque accent ; le bouton « Supprimer » est lisible en sombre et les événements du calendrier gardent leur couleur (un indigo ne vire plus au rose).

### Corrigé

- **Notes Hyperplanning sur l'Hyperplanning YNOV** : la page Notes n'affichait que « Les notes n'ont pas été trouvées dans la page Hyperplanning ». La lecture ouvre maintenant « Résultats › Dernières notes » du premier coup et comprend le format de l'Hyperplanning YNOV : chaque note retrouve sa matière, avec les moyennes par matière, la moyenne générale et la période affichée (« Annuel »).

## [1.0.0] - 2026-12-08

### Modifié

- L'application s'appelle désormais Ynov Desktop.
- Nouveau logo : icônes de l'application et de l'installateur, barre des tâches, zone de notification, favicon, barre latérale et écran de bienvenue.

### Ajouté

- **Paramètres → Raccourci clavier** : un raccourci global (Ctrl+Alt+Y par défaut) affiche Ynov Desktop depuis n'importe quelle application, même réduit dans la zone de notification, ou le masque s'il est déjà au premier plan ; la combinaison se change (saisie « appuyez sur les touches »), se réinitialise ou se désactive sans redémarrer, et Paramètres signale « Non enregistré » si une autre application l'utilise déjà.
- Rubriques **Messagerie** (Outlook), **Teams** et **OneDrive** : chaque site s'affiche dans la fenêtre de l'application comme l'extranet, avec la même connexion Microsoft gardée d'un lancement à l'autre ; leur adresse se change dans **Paramètres → Sites** (« Réinitialiser » rend celle par défaut).
- Rubrique **Support** : tant que son adresse n'est pas renseignée, la page propose de la coller ; le site s'affiche ensuite dans la fenêtre.
- **Sites ajoutés** : le bouton « + » de la barre latérale ou **Paramètres → Sites** ajoute n'importe quel site `https://` (nom, adresse, icône parmi une vingtaine, 20 sites au plus), affiché dans la fenêtre avec sa propre rubrique ; il se modifie ou se supprime dans **Paramètres → Sites**.
- Les nouveaux sites et les sites ajoutés prennent place dans **Paramètres → Barre latérale** (ordre, rubriques masquées, page de démarrage, raccourcis Ctrl+1…9) et dans la recherche rapide (Ctrl+K) ; la connexion YNOV automatique (`sso.ynov.com`) fonctionne sur tous les sites.

## [0.2.0] - 2026-12-08

### Ajouté

- Rubrique **Extranet** : l'extranet YNOV s'affiche tel quel dans la fenêtre de l'application (webview intégrée), avec une barre d'outils « Retour à l'accueil du site », « Recharger » et « Ouvrir dans le navigateur ».
- Rubrique **Notes (Hyperplanning)** : la page Hyperplanning des notes s'affiche dans la fenêtre ; tant que son adresse n'est pas renseignée, la page propose de la coller. Les notes Moodle restent consultables dans le second onglet.
- Réglage « Hyperplanning (notes) » (`hyperplanningUrl`) dans Paramètres → Adresses des services.
- Section **Paramètres → Compte YNOV** : l'adresse e-mail et le mot de passe YNOV, rangés dans le Gestionnaire d'identification Windows, remplissent automatiquement la connexion `sso.ynov.com` de l'extranet et d'Hyperplanning (une seule tentative par connexion, aucun autre site).
- La connexion à l'extranet et à Hyperplanning (compte Microsoft) est gardée d'un lancement à l'autre ; une connexion faite avec l'ancienne fenêtre de l'extranet est reprise.
- **Paramètres → Apparence** : couleur d'accent au choix parmi huit (violet par défaut, bleu, cyan, vert, orange, rose, rouge, ardoise), lisible en mode clair comme en mode sombre.
- **Paramètres → Apparence** : taille du texte Petit / Normal / Grand, qui met toute l'interface à l'échelle.
- **Paramètres → Apparence** : densité Confortable / Compact, qui resserre les marges des pages, des cartes, des listes et de la barre latérale.
- **Paramètres → Barre latérale** : ordre des rubriques (Monter / Descendre), rubriques masquées (Paramètres reste toujours affiché), page ouverte au lancement et bouton « Réinitialiser » ; les raccourcis Ctrl+1…N suivent l'ordre des rubriques affichées.

### Modifié

- Les liens des sites intégrés qui demandent une nouvelle fenêtre s'ouvrent dans le site ou dans le navigateur par défaut, sans fenêtre supplémentaire.
- Les fenêtres modales (dont la recherche Ctrl+K) masquent le site intégré pendant qu'elles sont ouvertes ; les notifications s'affichent au-dessus de la barre latérale quand un site est à l'écran.
- L'accueil n'affiche plus la carte « Dernières notes » ; l'écran de bienvenue ne propose plus que la connexion à Moodle.

### Supprimé

- Lecture de l'extranet par l'application (profil, notes, absences, emploi du temps) et commandes `extranet_profile`, `extranet_grades`, `extranet_absences`, `extranet_schedule`, `extranet_login`, `extranet_logout` ; l'emploi du temps de l'extranet ne fait plus partie du calendrier. Les anciens cookies de l'extranet sont effacés du coffre de secrets au démarrage.

## [0.1.0] - 2026-12-03

### Ajouté

- Ossature de l'application de bureau Windows (Tauri 2, SvelteKit 3, Svelte 5) : fenêtre principale, navigation, thème système / clair / sombre.
- Réglages persistants, base locale SQLite et coffre de secrets (Gestionnaire d'identification Windows).
- Zone de notification, lancement au démarrage de Windows, instance unique et mémorisation de la taille de la fenêtre.
- Mises à jour automatiques signées (tauri-plugin-updater, publication via GitHub Releases).
- Contrat IPC complet pour Moodle, l'extranet YNOV et le calendrier (les fonctionnalités renvoient encore `notImplemented`).
- Intégration continue GitHub Actions et publication automatisée des versions.
