# *rangée*

Votre propre logiciel photo pour importer, trier, partager, sauvegarder. Il tourne sur votre ordinateur seulement.

![La mascotte de rangée](../../bowerbird.svg)

## Sommaire

- [À quoi sert *rangée*](#à-quoi-sert-rangée)
- [Les mots employés ici](#les-mots-employés-ici)
- [Premiers pas](#premiers-pas)
- [Un déroulement type](#un-déroulement-type)
- [Vos photothèques](#vos-photothèques)
- [Copies d’une photothèque](#copies-dune-photothèque)
- [Rapporter chez soi les photos d’un voyage](#rapporter-chez-soi-les-photos-dun-voyage)
- [Comptes](#comptes)
- [Sauvegarder en ligne](#sauvegarder-en-ligne)
- [Importer](#importer)
- [Les tâches, et quitter pendant qu’elles
  tournent](#les-tâches-et-quitter-pendant-quelles-tournent)
- [Messages](#messages)
- [Souvenirs](#souvenirs)
- [Parcourir](#parcourir)
- [Trier les photos](#trier-les-photos)
- [Ce que *rangée* calcule à partir des
  photos](#ce-que-rangée-calcule-à-partir-des-photos)
- [Personnes](#personnes)
- [Les lieux et la carte](#les-lieux-et-la-carte)
- [Appareils](#appareils)
- [Rechercher](#rechercher)
- [Autres logiciels](#autres-logiciels)
- [Scripts](#scripts)
- [Laisser entrer un assistant IA](#laisser-entrer-un-assistant-ia)
- [Partager sur Immich](#partager-sur-immich)
- [Partager sur Pixelfed](#partager-sur-pixelfed)
- [Partager un album en page web](#partager-un-album-en-page-web)
- [Licence, texte et filigrane sur les photos partagées](#licence-texte-et-filigrane-sur-les-photos-partagées)
- [Vérifier, et la santé des disques](#vérifier-et-la-santé-des-disques)
- [Comment les photos sont rangées dans la
  photothèque](#comment-les-photos-sont-rangées-dans-la-photothèque)
- [La vie privée et le réseau](#la-vie-privée-et-le-réseau)
- [Paramètres](#paramètres)
- [Clavier](#clavier)
- [Ce qui fonctionne, et où](#ce-qui-fonctionne-et-où)
- [Pas encore là](#pas-encore-là)
- [Noms et marques](#noms-et-marques)

## À quoi sert *rangée*

![rangée : d’où viennent les photos, où elles sont gardées et avec quoi il travaille](overview.svg)

*rangée* est fait pour remplacer les services de photos en ligne par quelque chose qui vous
appartient : un seul programme qui importe, trie, partage et sauvegarde, et
qui tourne sur votre propre ordinateur, sans compte ni abonnement.

![Un nuage des fonctions de rangée](features.svg)

*rangée* n’est pas un service en ligne (SaaS), et il n’y a aucun serveur à
installer, absolument aucun. Installez-le sur votre ordinateur : c’est tout.
Seulement si vous voulez une sauvegarde en ligne, ou partager un album en page
web, donnez-lui les clés de **votre** bucket S3, ou les identifiants de
**votre** serveur FTP. Vous les louez à l’entreprise de votre choix, ou les
hébergez vous-même. Aucun serveur de *rangée* ne contient vos photos.

La sauvegarde chiffrée va sur votre propre stockage compatible S3, que vous
louez ou hébergez vous-même, ou sur votre serveur par SFTP, FTPS ou FTP, comme
celui de votre site web. Un album peut être partagé en page web aux mêmes
endroits. Avec votre photothèque, une copie synchronisée sur un second disque ou
un NAS, et cette sauvegarde ailleurs, vos photos suivent la [règle
3-2-1](https://en.wikipedia.org/wiki/Backup#3-2-1_backup_rule) : trois copies,
sur deux sortes de supports, dont une hors de chez vous.

*rangée* sort les photos d’une carte mémoire, d’un téléphone ou d’un appareil
photo, les met dans une photothèque qui vous appartient, prouve que chaque
copie est identique à son original, puis vous aide à les retrouver, à les trier
et à les partager. Un téléphone ou un appareil photo qui apparaît comme un
disque ordinaire est lu comme une carte mémoire. Sinon, il est lu par
[PTP](https://en.wikipedia.org/wiki/Picture_Transfer_Protocol).

Il repose sur quelques choix :

- **Vos photos restent les vôtres, et restent lisibles.** Ce sont des fichiers
  ordinaires dans des dossiers ordinaires, nommés par date et par album. Rien
  n’a besoin de *rangée* pour être ouvert, déplacé ou contrôlé.
- **Une copie ne compte qu’une fois prouvée.** Chaque fichier est relu depuis
  la photothèque et comparé à son original avant que *rangée* le dise importé,
  et avant que quoi que ce soit soit supprimé de la carte.
- **La photothèque se suffit à elle-même.** Tout ce que *rangée* sait de vos
  photos est conservé dans la photothèque, à côté d’elles. L’ordinateur ne
  garde que des préférences et, pour la page d’accueil, quelques petites images
  et les chiffres de vos photothèques. Branchez son disque sur un autre
  ordinateur et tout y est.
- **Les originaux ne sont jamais modifiés.** Ce que vous dites d’une photo va
  dans un petit fichier standard à côté d’elle.
- **Il marche sans internet.** Dans un train, dans un avion ou au milieu de
  nulle part, *rangée* importe, vérifie, parcourt, cherche, trie, trouve les
  visages, écrit les légendes et copie sur un autre disque, sans aucune
  connexion. Seuls la sauvegarde en ligne et le partage en ligne en demandent
  une, bien sûr. Même la carte du monde et les noms des villes sont fournis avec
  *rangée*. Un LLM se télécharge une fois, puis marche hors ligne.
- **Rien ne quitte l’ordinateur sans que vous le demandiez.** Les visages,
  la qualité et les descriptions sont calculés sur votre ordinateur. Les
  exceptions sont nommées dans [La vie privée et le
  réseau](#la-vie-privée-et-le-réseau).
- **Rien n’est supprimé dans votre dos.** Les photos vont dans une corbeille
  d’où vous pouvez les reprendre ; la vider est la seule façon dont *rangée*
  supprime une photo.

*rangée* en est à ses débuts : version 0.1.0, développée et testée sous Linux.

### Pourquoi il est important que tout soit local

- **Vos données restent à vous, et à vous seulement.** Vos photos, les
  visages de votre famille et de vos amis et les endroits où vous allez sont
  sur vos propres disques. Aucune entreprise ne les lit, ne les vend ni
  n’entraîne une IA avec.
- **Pas de fuite de données chez *rangée*.** *rangée* n’a ni compte, ni serveur
  qui garde vos photos : il n’y a rien à y voler. Le peu qui passe par le
  réseau est dit dans [La vie privée et le
  réseau](#la-vie-privée-et-le-réseau).
- **Vous avez quand même des sauvegardes.** Local ne veut pas dire une seule
  copie : avec la règle 3-2-1, une copie est hors de chez vous. La
  sauvegarde en ligne est chiffrée avant de partir, et qui la stocke ne peut
  pas la lire.
- **De petits modèles d’IA, pas d’énormes.** Ceux qui trouvent les visages
  et lisent le texte pèsent environ 70 Mo. Un LLM, si vous en voulez un,
  pèse quelques gigaoctets. Ils tournent sur votre ordinateur, pas dans un
  centre de données, marchent sans réseau, et rien n’est payé par photo.
- **Peu d’électricité.** Sur l’ordinateur portable que nous avons mesuré,
  toutes les analyses de 1 000 photos consomment environ 80 Wh : 6 pour la
  qualité, les photos semblables et les visages, 15 pour la lecture du
  texte, et environ 61 pour le LLM qui les décrit. C’est une ampoule de 10 W
  allumée pendant 8 heures. [Comment cela a été mesuré, en
  anglais](https://github.com/benjaminbellamy/rangee/blob/main/docs/benchmark.md#all-the-analyses-of-1000-photos)

### Votre liberté

*rangée* est un logiciel libre, sous licence GNU GPL, version 3 ou ultérieure.
Vous avez le droit de :

- **l’utiliser**, gratuitement, autant que vous voulez et pour tout usage ;
- **l’étudier** : tout son code source est public ;
- **le modifier** comme vous voulez ;
- **le distribuer**, ainsi que vos versions modifiées, à condition de donner
  le code source et de respecter la GPL. Ceux qui le reçoivent ont alors les
  mêmes droits que vous.

## Les mots employés ici

- **Photothèque** : le dossier qui contient vos photos. Il peut être sur votre
  ordinateur, sur un disque externe ou sur le réseau.
- **Photothèque ouverte** : une photothèque dont vous voyez et modifiez les
  albums. Plusieurs peuvent être ouvertes à la fois.
- **Photothèque d’importation** : la photothèque ouverte où vont vos nouvelles
  photos. Il n’y en a qu’une.
- **Copie synchronisée** : une photothèque qui contient les albums d’une autre.
  **Synchronisation** la met à jour.
- **Source** : d’où viennent les photos : une carte mémoire, un téléphone ou
  un appareil photo branché en USB, ou n’importe quel dossier.
- **Album** : un groupe de photos qui porte un nom, et qui est un dossier dans
  la photothèque. Les photos sans album sont rangées par jour.
- **Photo** : une image avec tous ses fichiers. Un fichier brut et le JPEG du
  même nom sont une seule photo.
- **Somme de contrôle** : une empreinte du contenu d’un fichier. Deux fichiers
  qui ont la même somme de contrôle sont identiques.
- **Corbeille** : un dossier caché où les photos retirées attendent que vous
  le vidiez.
- **Tâches** : le panneau, en bas de la fenêtre, qui montre ce que *rangée*
  fait, a fait, et ce qui attend.

### Les copies et les sauvegardes prennent des albums, le partage prend des photos

![Où sont vos albums : photothèques, copies, sauvegardes et photos partagées](places.svg)

- **Une copie dans une autre photothèque prend des albums.** Toutes les photos
  d’un album y vont, ou aucune.
- **Une sauvegarde en ligne prend des albums.** Toutes les photos d’un album y
  vont, ou aucune.
- **Le partage prend les photos que vous voulez.** Une photo, plusieurs, ou un
  album entier.

Vous choisissez album par album. Il n’existe pas de groupe d’albums à copier
ou à sauvegarder d’un bloc : chaque album a son propre choix, pour chaque copie
et chaque sauvegarde. Pour tenir une photo à l’écart d’une copie ou d’une
sauvegarde, déplacez-la dans un autre album.

Un nom, c’est un seul album sur l’ensemble de vos photothèques. *rangée* refuse
de créer un album qui porte le nom d’un autre, même si sa photothèque n’est pas
connectée : il dit quelle photothèque le contient. Quand deux photothèques qui
ne se sont jamais rencontrées ont chacune un album du même nom, avec d’autres
photos, un message vous demande d’en renommer un.

## Premiers pas

À sa première ouverture, *rangée* montre **Premiers pas** : neuf étapes qui vous
aident à commencer. Vous pouvez en sauter, partir à tout moment, et les rouvrir
depuis le menu en haut à droite ou depuis la page d’accueil.

Les étapes, dans l’ordre :

1. **Bienvenue** : ce que fait *rangée*.
2. **Ollama** : il ne sert qu’à écrire à votre place des titres, des légendes,
   des mots-clés, des publications et des scripts. L’étape dit s’il est là, et
   peut l’installer. Voir [Installer Ollama](ai.md#installer-ollama).
3. **Un modèle** : huit au choix, avec leur taille et ce que chacun fait bien.
   Un seul suffit.
4. **La carte détaillée** : une carte simple est déjà là. La détaillée ne sert
   que si vos photos contiennent leur position. Voir [Les lieux et la
   carte](#les-lieux-et-la-carte).
5. **La musique** des diaporamas.
6. **Votre photothèque** : commencez-en une, puis importez vos premières photos.
7. **Ce que *rangée* fait ensuite de lui-même** : qualité, photos semblables,
   visages.
8. **Copies et sauvegarde**, pour ne jamais perdre une photo.
9. **Le partage**, si vous le voulez.

Rien n’est téléchargé tant que vous n’appuyez pas sur un bouton. Un
téléchargement continue pendant que vous lisez les étapes suivantes : il est
montré dans le panneau Tâches, où vous pouvez l’arrêter. Seule l’installation
d’Ollama ne peut pas être arrêtée.

## Un déroulement type

![Un déroulement type](workflow.svg)

1. Branchez la carte mémoire, et le disque de la photothèque d’importation.
2. Sur la page Importer, cochez les jours à importer et donnez un nom d’album
   à ceux qui vont ensemble.
3. Appuyez sur Importer. Chaque fichier est copié et vérifié ; puis, si vous
   l’avez demandé, la carte est vidée de ce qui a été vérifié.
4. *rangée* calcule la qualité des photos, regroupe celles qui se ressemblent,
   trouve les visages, et peut écrire des légendes, selon ce qui est coché sur
   la page Importer.
5. Ouvrez l’album. Les photos semblables sont ensemble dans un cadre :
   cliquez sur son étiquette pour les sélectionner, comparez-les côte à
   côte, et marquez les mauvaises pour la corbeille.
6. Donnez des étoiles, des étiquettes de couleur, un titre, une légende et des
   mots-clés. Nommez les personnes.
7. Développez les fichiers bruts dans darktable ou un autre programme ; *rangée*
   affiche la copie retouchée.
8. Partagez les photos choisies sur votre serveur Immich, sur Pixelfed, ou
   en page web.
9. De temps en temps, vérifiez les photothèques : chaque fichier est relu et
   comparé à sa somme de contrôle.

## Vos photothèques

La page d’accueil liste les photothèques que *rangée* connaît, les sources
branchées, et le lieu de partage une fois qu’il est réglé.

- **Ouvrir une photothèque…** demande un dossier. Si c’est une photothèque de
  *rangée*, elle est ouverte. Sinon, *rangée* demande s’il faut y garder vos
  nouvelles photos : il y crée alors un dossier caché `.rangee`, ne change rien
  d’autre à ce qui s’y trouve déjà, et cette photothèque devient la photothèque
  d’importation.
- La carte d’une photothèque dit d’abord ce qu’elle est : **Cet ordinateur**,
  **Disque externe** ou **NAS** ; puis son état : photothèque d’importation,
  photothèque ouverte, copie synchronisée, connectée mais pas ouverte, non
  branchée, non connectée ; et si elle est verrouillée. Elle le dit aussi quand
  la photothèque est absente, avec ce qu’il faut faire pour voir ses photos.
  **Connecté, sans photos de *rangée*** veut dire que le disque est là, mais ne
  contient pas de photothèque.
- L’interrupteur de la carte d’une photothèque l’ouvre, à côté de celles qui le
  sont déjà : vous voyez alors ensemble les albums, les dates, les lieux et les
  personnes de toutes. L’éteindre ferme la photothèque. Cela n’y change rien et
  n’éjecte pas son disque.
- **Importer ici**, sur la carte d’une photothèque ouverte, y envoie désormais
  vos nouvelles photos. Si vous fermez la photothèque d’importation ou
  débranchez son disque, aucune autre ne prend sa place : *rangée* ne choisit
  jamais pour vous.
- La carte d’une photothèque montre la taille et la place libre de son disque,
  ses dernières photos et sa santé. En bas, **Ouvrir**, **Importer** ou
  **Importer ici** font les choses habituelles. **Plus** contient le reste :
  ses rapports de santé, **Fermer cette photothèque**, ou la retirer de la
  liste (rien n’est supprimé dans la photothèque). Les photos restent sur la
  carte, en gris, quand la photothèque n’est pas connectée.
- Un dossier réseau doit d’abord être connecté dans le gestionnaire de
  fichiers ; *rangée* peut ensuite le reconnecter d’un clic. Il est plus lent,
  et ses bases de données peuvent être endommagées si la connexion tombe
  pendant que *rangée* écrit.
- Pendant que *rangée* travaille dans une photothèque, il y laisse une marque
  qui nomme l’ordinateur. Une photothèque marquée par un autre ordinateur n’est
  pas ouverte d’office : *rangée* dit quel ordinateur et depuis quand, et
  demande avant de l’utiliser quand même. Cela empêche deux ordinateurs de
  travailler en même temps dans le même dossier réseau.

### Ce que chaque photothèque permet

- **Photothèque d’importation** : vous voyez, modifiez, partagez et sauvegardez
  ses albums, et vos nouvelles photos y vont.
- **Photothèque ouverte** : la même chose, sans les nouvelles photos.
- **Copie synchronisée** : **Synchronisation** la remplit. Vous pouvez
  l’ouvrir à la place de son original.
- **Une photothèque non connectée** : ses albums restent dans la liste, en
  gris. Une recherche dit quelle photothèque les contient.
- **Une photothèque que vous avez verrouillée** : vous voyez, partagez et
  sauvegardez ses albums, mais rien n’y change. Voir [Verrouiller une
  photothèque](#verrouiller-une-photothèque).

Une sauvegarde en ligne n’est pas une photothèque : on ne l’ouvre jamais, on
peut seulement la [parcourir](#parcourir-la-sauvegarde) et la
[restaurer](#restaurer-les-photos), en entier ou en partie.

Les souvenirs et votre assistant IA ne regardent que la photothèque
d’importation.

Chaque photothèque porte aussi la liste des albums de vos autres photothèques,
avec quatre petites images de chacun, mais jamais vos clés ni vos mots de
passe. Sur un nouvel ordinateur, ouvrez la dernière photothèque utilisée :
*rangée* les connaît alors toutes.

### Commencer une nouvelle photothèque

Quand votre disque est presque plein, appuyez sur **Commencer une nouvelle
photothèque…** sur la page d’accueil et choisissez un dossier vide sur le
nouveau. Vos nouvelles photos y vont désormais. L’ancienne photothèque reste
ouverte et rien n’est copié : ses albums restent où ils sont.

Le dossier doit être vide. Ce peut être un disque dur entier : ce que le système
y met de lui-même, comme sa corbeille ou `lost+found`, ne compte pas.

Un album est dans une seule photothèque. Pour en continuer un ancien, donnez un
autre nom au nouveau, comme « Famille 2027 » après « Famille 2026 ».

### Déplacer des photos dans une autre photothèque

Quand les deux photothèques sont ouvertes, sélectionnez les photos, appuyez sur
**Déplacer** et choisissez un album de l’autre photothèque. Les photos y sont
copiées et vérifiées. Les premières vont ensuite à la corbeille de l’album
qu’elles quittent.

### Verrouiller une photothèque

Vous pouvez verrouiller une photothèque pour la protéger : elle se regarde alors
seulement, et aucune erreur ne peut la modifier. *rangée* n’en verrouille jamais
une de lui-même. Verrouillez une ancienne photothèque qui est pleine, ou une que
vous prêtez : cochez **Verrouiller cette photothèque** dans le menu **Plus** de
sa carte, sur la page d’accueil ; décochez-le pour la déverrouiller.
Entre-temps, la carte dit **Verrouillée par vous**.

- Rien ne peut être ajouté, déplacé, renommé, marqué, mis à la corbeille ni
  supprimé. Les cœurs, les légendes, les mots-clés, les personnes et les lieux
  restent tels quels. *rangée* dit que la photothèque est verrouillée quand
  vous essayez.
- Vous pouvez toujours regarder les photos, chercher, vérifier les fichiers,
  sauvegarder et partager. D’une photo partagée, seul son lien est écrit dans
  la photothèque.
- La synchronisation est refusée quand l’une des deux photothèques est
  verrouillée.
- Les photos à analyser attendent que la photothèque soit déverrouillée.
- Le verrou est gardé dans la photothèque : il vaut sur tout ordinateur. Il
  n’arrête ni les autres logiciels, ni le gestionnaire de fichiers.

### Les chiffres de la page d’accueil

Les tuiles en haut de la page d’accueil disent où en sont vos photos.
Appuyez sur l’une d’elles pour en savoir plus.

- **3 copies, 2 sortes de disques, 1 ailleurs** sont les trois parties de la
  règle 3-2-1. Vert : toutes vos photos la suivent. Rouge : aucune ne la suit.
  Jaune : certaines la suivent, et *rangée* dit combien d’albums la suivent en
  entier, comme **1 album sur 3** ; ou combien de photos ne la suivent pas,
  quand elles ne sont dans aucun album ou pas dans les photothèques ouvertes.
  Deux dossiers du même disque comptent pour une seule copie, et un lieu de
  partage n’en est pas une.
- La sauvegarde chiffrée en ligne compte pour une copie gardée ailleurs, sur
  une sorte de disque à part. Des photos pas encore envoyées font passer la
  règle au jaune.
- *rangée* ne peut pas savoir où un disque est gardé. Pour le dire, cochez
  **Gardée ailleurs** dans le menu **Plus** de sa carte.
- **Photos** compte les photos des photothèques ouvertes ; puis celles qui sont
  accessibles maintenant, dans toutes les photothèques connectées ; puis toutes
  celles que *rangée* connaît, y compris dans les photothèques absentes. Chaque
  photo compte une seule fois, quel que soit son nombre de copies.
- **Libres** est la place qui reste sur tous vos disques, avec ce que
  prennent vos photos et les autres fichiers.
- **stockage en ligne** est ce que coûtent vraiment vos stockages chez OVH,
  ce mois-ci jusqu’à présent et le mois précédent. La tuile n’est là qu’une
  fois que *rangée* a pu le lire : voir [Ce que cela coûte
  vraiment](#ce-que-cela-coûte-vraiment).
- Les albums, appareils, objectifs, pays, visages et mots-clés sont ceux des
  photothèques ouvertes.
- Appuyer sur la tuile 3-2-1 dit à combien de photos il manque une copie, et
  sur **Libres** donne la place en détail. **Photos** ouvre la Chronologie,
  les visages ouvrent la page des personnes, et les autres montrent leur
  partie du panneau de gauche.
- Une carte **Corbeille**, à côté de la première photothèque, montre quatre des
  photos des photothèques ouvertes, marquées pour la corbeille ou déjà dans la
  corbeille de leur album. Elle dit combien il y en a, combien d’albums ont des
  photos dans la corbeille, et la place qu’elles prennent, ou que la corbeille
  est vide. Son bouton est l’étape suivante : **Tout mettre à la corbeille**,
  puis **Vider la corbeille…**, qui demande d’abord. **Tout démarquer** et
  **Tout restaurer** sont sous **Plus**. Un clic sur la carte montre toutes les
  photos de la corbeille.
- Un clic sur une photothèque ouverte ouvre le dernier album que vous y avez
  regardé.
- Une carte **Albums partagés** représente chaque compte d’où vous partagez
  des albums en page web. Elle montre quatre de leurs photos, et dit combien
  d’albums et de photos s’y trouvent. Un clic dessus en donne la liste.
- Un endroit qui ne contient rien le dit. Un point d’interrogation signifie
  que *rangée* ne connaît pas ses photos, et la carte dit pourquoi.

Pour les photothèques qui ne sont pas connectées, les chiffres sont ceux de la
dernière fois qu’elles l’étaient. *rangée* les garde sur votre ordinateur, et
les supprime quand vous retirez la photothèque de la liste.

## Copies d’une photothèque

Une copie est une seconde photothèque, ou un dossier sur un NAS, qui contient
les mêmes albums que l’une de vos photothèques, son original : les mêmes
dossiers, lisibles sans *rangée* comme les premiers. Rien ne passe de l’un à
l’autre tout seul : vous demandez chaque synchronisation.

- **Faire une copie synchronisée…**, sur la page d’accueil, demande un dossier
  vide. Si plusieurs photothèques sont ouvertes, *rangée* demande d’abord
  laquelle copier : une copie est celle d’une seule photothèque. **Tout
  copier** copie aussitôt tous les albums et, à chaque synchronisation, ceux
  que vous ferez plus tard. **Choisir les albums** ne copie encore rien : vous
  dites d’abord lesquels.
- La carte d’une copie porte la mention **Copie synchronisée**. Elle dit ce
  qu’une synchronisation ferait : fichiers à apporter, fichiers à mettre à la
  corbeille, choses dites des photos à reporter ; ou qu’elle est identique à
  son original.
- **Synchronisation**, sur cette carte, lance une synchronisation. Elle tourne
  comme une tâche, montre son avancement et peut être arrêtée ; le reste est
  fait la fois suivante. **Tout sauvegarder maintenant**, sous **Plus** sur la
  carte de la première photothèque, synchronise l’une après l’autre toutes les
  copies connectées, puis envoie les sauvegardes en ligne.
- **Vérifier**, sous **Plus** sur cette carte, relit chaque photo de la
  copie et la compare à sa somme de contrôle. Les fichiers abîmés ou
  manquants sont listés dans le Journal. Cela peut prendre des heures et
  peut être arrêté ; la vérification suivante repart alors du début.
- Pour ouvrir une copie à la place de son original, activez l’interrupteur de
  sa carte, ou choisissez **Ouvrir cette copie** sous **Plus**. Quand les deux
  sont identiques, c’est fait aussitôt. Sinon, *rangée* vous demande, en disant
  ce qui manque à chacune : **Synchroniser, puis changer**, **Changer
  maintenant** ou **Annuler**. Une synchronisation arrêtée ou qui échoue laisse
  la photothèque ouverte telle quelle.
- Quand la photothèque que vous quittez est absente, les deux ne peuvent pas
  être comparées : le changement est fait, et la carte le dit. La carte d’une
  copie dit quand elle a été synchronisée pour la dernière fois.
- Une copie qui ne contient que certains albums peut être ouverte aussi : sa
  carte dit combien elle en contient. Ce que vous y importez va, à la prochaine
  synchronisation, dans une photothèque qui garde tous les albums.

Ce que fait une synchronisation :

- Elle apporte à chaque copie les fichiers que l’autre a en plus. Chaque
  fichier est relu et comparé à sa somme de contrôle.
- Une photo jetée sur une copie va dans la corbeille de l’autre, d’où elle
  peut être reprise.
- Ce qui est dit d’une photo passe à l’autre copie : étoiles, étiquette,
  textes et mots-clés ; sa marque ; sa position ; les noms des visages. Quand
  les deux copies ont changé la même sorte de chose, la plus récente reste ;
  deux sortes différentes sont gardées toutes les deux.
- Ce qui a été calculé (qualité, visages, légendes) et les endroits où les
  photos ont été partagées sont reportés aussi.
- Une copie marquée comme utilisée par un autre ordinateur n’est pas
  synchronisée.

### Choisir les albums d’une copie

Une copie peut ne contenir que certains albums, pour un disque plus petit ou
un NAS. **Un album est copié en entier ou pas du tout**, jamais seulement
quelques-unes de ses photos.

Aucune photothèque n’est au-dessus des autres : chacune contient tous les
albums, ou seulement certains. Dans les paramètres, sous Général, **Chaque
synchronisation apporte aussi les albums manquants à** a un interrupteur pour
chaque photothèque ouverte. Activez celui de la photothèque qui doit tout
contenir, comme celle de votre grand disque : chaque synchronisation y copie les
albums que seules ses copies contiennent. C’est activé au départ. Une fois
désactivé, la photothèque garde les albums qu’elle contient, et ne reçoit que
ceux que vous choisissez.

Chaque album a un état pour chaque copie, comme pour chaque sauvegarde en
ligne :

- **Par défaut** : il fait ce que dit la copie. **Copier tous les albums par
  défaut**, dans les paramètres de la copie, est oui ou non, et vaut aussi
  pour les albums que vous ferez plus tard.
- **Copier** : il y va, quel que soit le choix par défaut.
- **Ne pas copier** : il n’y est pas gardé, quel que soit le choix par
  défaut.

L’état se choisit aux mêmes endroits que celui de la sauvegarde en ligne : sur
la page des albums ; dans le menu de l’album, sous **Copies locales** ; dans le
panneau de droite, quand l’album est ouvert et qu’aucune photo n’est
sélectionnée ; et sur la page Importer, pour un nouvel album. Il peut se
choisir depuis n’importe laquelle de vos photothèques. Rien n’est copié ni
supprimé avant la prochaine synchronisation.

**« Ne pas copier » supprime l’album de la copie.** La sauvegarde en ligne
est différente : un album que vous ne sauvegardez plus y reste.

- Une question vous est d’abord posée. À la prochaine synchronisation, l’album
  est synchronisé, puis chaque photo est relue dans la photothèque d’origine et
  comparée. Une photo qui y manque ou y est abîmée reste sur la copie, et
  *rangée* vous dit laquelle.
- Un album reste entier sur la copie, et *rangée* vous dit pourquoi, quand sa
  corbeille y contient encore des photos, ou quand il contient des fichiers que
  la photothèque d’origine n’a pas, comme ceux de darktable.
- Quand vous désactivez **Copier tous les albums par défaut**, *rangée*
  demande si les albums déjà sur la copie sont gardés ou supprimés.
- Un album fait sur la copie va dans la photothèque d’origine si celle-ci garde
  tous les albums, et reste sur la copie.
- Un album qui doit quitter les deux photothèques reste dans l’une d’elles.

**Paramètres**, sous **Plus** sur la carte d’une copie, ouvre une fenêtre
avec son dossier, sa place, ce que fera la prochaine synchronisation, et si
tous les albums y vont par défaut. Une synchronisation ne commence pas s’il
n’y a pas assez de place. **Retirer de cette liste**, sous **Plus** aussi,
ôte une copie de la page d’accueil, et ce qu’elle contient reste sur son
disque. Quand une copie est absente, les albums montrent ce qui y a été vu en
dernier, avec la date, et rien ne peut être choisi pour elle.

Pas encore reporté : le contenu de la corbeille, les fichiers que d’autres
logiciels écrivent à côté des photos, et les copies retouchées.

## Rapporter chez soi les photos d’un voyage

En voyage, vous pouvez travailler dans une photothèque du portable, puis
rapporter ses photos dans la photothèque que vous utilisez chez vous. Les deux
sont séparées, ce ne sont pas des copies l’une de l’autre.

1. Connectez la photothèque de la maison. Si ce n’est pas la photothèque
   d’importation, appuyez sur **Importer ici** sur sa carte.
2. Sur la carte de la photothèque du portable, ouvrez **Plus**, puis
   **Rapporter ses photos dans la photothèque d’importation…**.
3. Cochez les albums à rapporter. Chacun dit combien de ses photos sont
   nouvelles.
4. Suivez l’avancement dans **Tâches**. On peut arrêter ; refaites la même
   chose pour rapporter le reste.
5. À la fin, choisissez de laisser les photos sur le portable ou de les
   mettre dans sa corbeille.

Ce qui est rapporté, et comment :

- Une photo est reconnue à son contenu. Celle que la photothèque de la maison
  contient déjà, même dans un autre album ou sous un autre nom, n’est pas
  copiée de nouveau. Celle qui est dans sa corbeille est laissée de côté.
- Chaque fichier est relu et comparé. Un fichier abîmé sur le portable n’est
  pas copié, et le **Journal** le nomme.
- Quand les deux photothèques ont un album du même nom, avec d’autres photos,
  une fenêtre vous demande : **Renommer** celui du portable, ou **Fusionner**
  les deux. La fusion copie les photos du portable dans l’album de la maison.
  Vous choisissez ensuite ce qui se passe sur le portable : ne rien changer,
  mettre ses photos dans sa corbeille, ou y copier celles qui lui manquent.
- Une photo différente qui porte le même nom reçoit un numéro, avec son
  fichier raw.
- Ce qui est dit d’une photo et ce qui a été calculé viennent avec elle. Quand
  les deux photothèques disent la même sorte de chose, la plus récente reste.
- Les retouches de darktable et les copies exportées viennent aussi. Quand
  elles diffèrent d’une photothèque à l’autre, celles de la photothèque de la
  maison restent telles quelles.
- Rien ne change sur le portable pendant la copie. Seules les photos qui sont
  dans la photothèque de la maison avec tout ce qui les accompagne peuvent
  aller dans la corbeille du portable, d’où elles peuvent être remises en
  place.

### Vider le portable pour le prochain voyage

Une fois les photos dans la photothèque de la maison et dans la corbeille du
portable, le portable peut être vidé d’un coup. La photothèque de la maison
doit être connectée et être la photothèque d’importation : les photos y sont
d’abord vérifiées.

- Sur la carte de la photothèque du portable, ouvrez **Plus**, puis **Vider
  cette photothèque pour le prochain voyage…**. Une fenêtre dit combien de
  photos partiraient et quelle place cela libère, et demande d’abord.
- Seules les photos de la corbeille sont supprimées, et seulement après que
  chaque fichier de leur copie dans la photothèque de la maison a été relu et
  trouvé identique. Celle dont la copie manque ou est abîmée reste, comme celle
  qui a été modifiée depuis sur le portable. Le **Journal** les nomme.
- Les photos que vous avez jetées en voyage ne sont jamais allées dans la
  photothèque de la maison. Une case, non cochée au départ, les supprime aussi.
- Un album qui n’a plus de photo va dans la corbeille de la photothèque.
- Le portable se souvient des photos supprimées ainsi. Si elles sont encore
  sur la carte au prochain voyage, la page Importer les montre comme déjà
  importées.

La carte de la photothèque du portable dit combien de ses photos ne sont pas
dans la photothèque d’importation.

## Comptes

Un compte est un endroit en ligne que *rangée* peut atteindre. Vous ajoutez vos
comptes dans les paramètres, sous **Comptes**. La liste est vide au départ :
*rangée* n’en a pas besoin pour importer, trier et annoter vos photos.

Les albums à sauvegarder se choisissent sur chaque album. Ce qui accompagne
les photos que vous partagez se règle sous **Partage**.

- **Votre S3** : votre propre stockage, que vous louez chez OVH ou ailleurs, ou
  hébergez vous-même. Pour la sauvegarde, et pour les albums partagés en page
  web.
- **SFTP** : des fichiers sur un serveur, chiffrés en chemin, par SSH. Pour
  les deux aussi.
- **FTPS** : des fichiers sur un serveur, par FTP avec chiffrement. Pour les
  deux aussi.
- **FTP** : des fichiers sur un serveur, sans chiffrement. Pour les deux
  aussi.
- **Immich** : votre propre serveur de photos. Pour le partage.
- **Pixelfed** : un réseau social de photos. Pour le partage.
- **Wikimedia Commons** : des photos libres, pour Wikipédia. Pour le partage,
  pas encore terminé.
- **OVH API** : la clé qui lit ce que coûtent vraiment vos stockages chez
  OVH. Ni pour la sauvegarde, ni pour le partage. Voir [Ce que cela coûte
  vraiment](#ce-que-cela-coûte-vraiment).

Vous pouvez avoir plusieurs comptes de chaque sorte, et un même compte peut
servir à la fois pour la sauvegarde et pour les albums partagés.

### Ajouter un compte

Appuyez sur **Ajouter un compte**, choisissez la sorte, puis remplissez ce
qu’elle demande. *rangée* essaie le compte avant de l’ajouter, et dit pourquoi
quand cela ne marche pas. Vous pouvez corriger ce que vous avez tapé, ou
appuyer sur **Garder quand même** pour le corriger plus tard. Quelle que soit
la sorte, vous pouvez donner au compte le nom de votre choix.
**Tester** essaie le compte à tout moment, tel qu’il est saisi, et
n’enregistre rien. Pour un serveur avec une adresse web, il envoie aussi une
toute petite page, la regarde comme n’importe qui le ferait, puis l’enlève.

- **Votre S3** : l’endpoint, c’est-à-dire l’adresse que l’entreprise donne pour
  le stockage ; le nom du conteneur, que d’autres appellent bucket ; et les deux
  clés. Pour OVH, la fenêtre dit quoi y faire, étape par étape.
- **SFTP** : le serveur, l’utilisateur, et un mot de passe ou une clé SSH.
  Pour une clé, choisissez le fichier de la clé privée, celui dont le nom ne
  finit pas par `.pub`. *rangée* retient où est ce fichier et ne le copie
  jamais. Le serveur montre d’abord sa propre clé, et aucun mot de passe
  n’est envoyé avant que vous l’acceptiez.
- **FTPS** et **FTP** : le serveur, l’utilisateur et le mot de passe.
  L’entreprise qui héberge votre site web donne les trois, souvent sous
  « Accès FTP ». **Avec FTP, d’autres, en chemin, peuvent lire votre mot de
  passe et vos fichiers.** Préférez SFTP ou FTPS quand le serveur propose
  l’un des deux.
- **Le port**, pour SFTP, FTPS et FTP : laissez-le vide pour le port
  habituel, 22 pour SFTP, 21 pour FTPS et FTP. Tapez-en un autre si
  l’entreprise le donne. Un serveur qui n’accepte FTPS que sur le port 990 ne
  fonctionne pas avec *rangée*.
- **L’adresse web et les deux dossiers**, pour SFTP, FTPS et FTP : un
  serveur a souvent une adresse pour envoyer les fichiers et une autre pour
  les voir dans un navigateur. Tapez les deux, chacune avec son dossier. Les
  deux dossiers sont le même endroit : souvent, le dossier `www/photos` de
  `ftp.example.org` se voit à `https://www.example.org/photos`. Seuls les
  albums partagés en page web en ont besoin : une sauvegarde s’en passe.
- **Immich** : voir [La mise en place](#la-mise-en-place).
- **Pixelfed** : voir [Connecter votre compte](#connecter-votre-compte).

Les mots de passe et les clés sont gardés dans le trousseau de l’ordinateur,
jamais dans la photothèque.

### Modifier ou retirer un compte

La liste dit de chaque compte ce qui l’utilise, avec un lien pour y aller.
**Modifier** change son adresse, ses clés ou son mot de passe. **Retirer**
vous dit d’abord ce qui utilise le compte, et demande confirmation. Ce qu’il
contient en ligne y reste.

### Emporter vos comptes sur un autre ordinateur

Les ajouter à la main sur un nouvel ordinateur portable est long. Dans
**Paramètres**, **Comptes** :

- **Exporter les comptes…** fait un seul fichier avec tous : leurs clés, leurs
  mots de passe, et vos sauvegardes avec leurs phrases secrètes. Vous
  choisissez un mot de passe maître, qui chiffre le fichier.
- **Importer des comptes…**, sur l’autre ordinateur, demande ce fichier et son
  mot de passe. Les comptes qui n’y sont pas encore sont ajoutés.
- **Quand un compte est des deux côtés mais diffère**, *rangée* dit ce qui
  diffère et demande lequel garder : celui de votre ordinateur, ou celui du
  fichier.

Si vous oubliez le mot de passe maître, personne ne peut ouvrir le fichier. Qui
a les deux peut utiliser vos comptes : gardez-les séparés, et supprimez le
fichier une fois importé. Les fichiers de vos clés SSH n’y sont pas :
copiez-les vous-même. Wikimedia Commons peut vous demander de vous connecter de
nouveau.

## Sauvegarder en ligne

*rangée* peut envoyer une copie des albums que vous choisissez, et de ce que
vous dites de leurs photos, sur votre propre stockage S3, ou sur votre serveur
par SFTP, FTPS ou FTP. Tout est chiffré sur votre ordinateur avant de partir.
L’entreprise qui le garde ne voit ni vos photos ni leurs noms ; elle voit
combien il y a de fichiers, leur taille et quand ils arrivent.

La sauvegarde et la restauration ont toutes deux été essayées chez OVH, sur le
stockage S3 de l’auteur, avec un seul album de 20 photos, mais pas encore avec
une grande photothèque. La sauvegarde par SFTP, FTPS et FTP n’a pas encore été
essayée avec un vrai hébergeur. D’ici là, n’en faites pas votre seule copie.

### Configurer la sauvegarde

Dans les paramètres, sous Comptes, [ajoutez le compte](#ajouter-un-compte)
s’il n’y est pas. Appuyez ensuite sur **Modifier** à côté de lui, puis sur
**Sauvegarder sur ce compte…**. Une fenêtre demande :

1. Pour un serveur, le dossier où va la sauvegarde. Le mieux est un dossier
   qu’aucun site web ne montre. *rangée* le crée s’il n’existe pas.
2. La phrase secrète, de 12 caractères ou plus, tapée deux fois. Ou appuyez
   sur **Générer** : *rangée* tire six mots anglais au hasard et les montre. Si
   le compte contient déjà une sauvegarde de ces photos, tapez la phrase
   secrète de celle-là.

Appuyez sur **Ajouter cette sauvegarde**. La fenêtre du compte s’ouvre à
nouveau, avec sa sauvegarde : choisissez-y [quels
albums](#choisir-les-albums) y vont. Aucune photo n’est encore envoyée : pour
cela, appuyez sur **Sauvegarder**.

Un conteneur, ou un dossier d’un serveur, contient la sauvegarde de toutes vos
photothèques, avec une seule phrase secrète. Ce que deux photothèques
contiennent toutes les deux n’est envoyé qu’une fois.

Écrivez la phrase secrète sur papier et gardez-la loin de l’ordinateur.
Personne ne peut ouvrir la sauvegarde sans elle, pas même vous, et rien ne
peut la remplacer.

**Copier** et **Enregistrer en texte…** emportent la phrase secrète
ailleurs : dans un gestionnaire de mots de passe, à l’imprimante, sur une clé
USB. Ils sont à côté d’elle dans cette fenêtre et dans celle du compte, tant
que le trousseau la garde. N’importe qui peut lire le fichier texte : ne le
laissez pas sur l’ordinateur.

La phrase secrète est gardée dans le trousseau de l’ordinateur, jamais dans la
photothèque. **Oublier** l’en retire. La sauvegarde reste en ligne, mais
*rangée* ne peut plus s’en servir tant que vous n’avez pas tapé la phrase
secrète à nouveau.

Un serveur ne vérifie pas ce qu’il reçoit. *rangée* relit donc chaque fichier
après l’avoir envoyé par SFTP, FTPS ou FTP : c’est plus lent que votre stockage
S3.

### Plusieurs sauvegardes

Chaque sauvegarde en ligne a sa carte sur la page d’accueil, à côté de celles
de vos copies : elle dit de quelle sorte de stockage il s’agit, combien
d’albums elle contient et où elle en est.

**Tout sauvegarder maintenant**, sous **Plus** sur la carte de la première
photothèque, les lance toutes : d’abord les copies connectées, puis les
sauvegardes en ligne, l’une après l’autre. Un stockage qui coûte peu peut tout
contenir, et un plus rapide quelques albums seulement : chacun a sa propre
phrase secrète et ses propres albums.

**Paramètres**, sous **Plus** sur la carte, ouvre la fenêtre du compte, où tout
peut être changé : la phrase secrète, si tous les albums y vont par défaut et,
sur votre S3, la sorte de stockage et son prix. **Retirer**, à la fin de cette
fenêtre, arrête cette sauvegarde et oublie sa phrase secrète. Ce qu’elle
contient reste en ligne, et son compte reste sous Comptes. Dans la règle 3-2-1,
les photos envoyées à chaque sauvegarde en ligne comptent.

### Choisir les albums

**Un album est sauvegardé en entier ou pas du tout.** Toutes ses photos et
ses vidéos partent, avec ce que vous en dites. Il est impossible de
sauvegarder seulement une partie des photos d’un album : pour en laisser de
côté, déplacez-les dans un autre album.

Chaque album a un statut pour chaque stockage. Un stockage rempli par un
autre conteneur n’est pas montré avec les albums : il contient ce que l’autre
lui envoie.

- **Par défaut** : il fait comme le stockage le dit. **Sauvegarder tous les
  albums par défaut**, dans la fenêtre de son compte, est oui ou non, et vaut
  aussi pour les albums que vous créerez plus tard. C’est non au départ.
- **Sauvegarder** : il y va, quel que soit le choix par défaut.
- **Ne pas sauvegarder** : il n’y va pas, quel que soit le choix par défaut.

Le statut se règle à trois endroits : sur la page des albums, qu’un clic sur
**Albums** dans le panneau de gauche ouvre et qui dit de chaque album où en
est sa sauvegarde ; dans le menu de l’album, sous **Sauvegarde en ligne** ;
et dans le panneau de droite, quand l’album est ouvert et qu’aucune photo
n’est sélectionnée.

Quand des photos sont importées dans un nouvel album, la page Importer le
demande aussi, sous le nom de l’album, pour chaque copie et chaque stockage.

**Sauvegarder cet album maintenant**, dans le même menu, envoie cet album
sans les autres. S’il ne devait pas y être sauvegardé, son statut devient
**Sauvegarder**.

Un album que vous ne sauvegardez plus n’est plus envoyé. Ce qui en a été
envoyé reste en ligne, et est restauré avec le reste. Quand une sauvegarde
est arrêtée au milieu d’un album, la suivante envoie ce qu’il en reste.

### La sorte de stockage

La page d’une sauvegarde sur votre S3 en offre trois, pour les photos envoyées à
partir de là. **Standard** n’a pas de condition. **Infrequent Access** et
**Active Archive** sont faits pour ce qu’on lit rarement : OVH fait payer la
récupération des photos, et au moins 30 ou 90 jours. Toutes les régions ne les
ont pas. Comparez d’abord les prix. La sorte la plus lente, Cold Archive, n’est
pas offerte : il faut demander ses photos, puis les attendre.

### Envoyer les photos

Appuyez sur **Sauvegarder**, sur la page d’accueil ou dans les paramètres.
Seul ce que la sauvegarde n’a pas encore est envoyé. Les Tâches montrent
combien de fichiers et quelle quantité sont envoyés, et le temps restant.
Vous pouvez arrêter à tout moment : la sauvegarde suivante reprend de là. Un
fichier qui n’a pas pu être envoyé est nommé dans le Journal, et envoyé la
fois suivante.

La page d’accueil a une carte **Sauvegarde en ligne** pour chaque stockage.
Elle dit combien de photos restent à envoyer, quand la dernière sauvegarde a
été faite et ce que le stockage coûte par mois. *rangée* ne sauvegarde jamais
de lui-même : appuyez sur le bouton après chaque import. La carte montre
quatre des photos que contient le stockage, à partir des petites images
gardées sur votre ordinateur.

Une sauvegarde envoie les albums de toutes les photothèques ouvertes, une
photothèque après l’autre. Une photothèque qui n’est pas connectée est nommée à
la fin : ses albums restent en ligne tels qu’ils ont été envoyés la dernière
fois. Si plusieurs photothèques sont ouvertes, la date sur la carte est celle
de la photothèque sauvegardée depuis le plus longtemps.

Si vous avez modifié un album sur une copie d’une photothèque et l’avez
sauvegardé depuis cette copie, *rangée* vous demande de synchroniser d’abord
les deux. Sinon, les titres et les cœurs plus anciens de cette photothèque
remplaceraient en ligne les plus récents.

Une icône montre où en est chaque sauvegarde : sauvegardé, attend la
prochaine sauvegarde, en cours d’envoi, interrompue, échec, pas sauvegardé,
ou plus sauvegardé mais encore en ligne. Le pointeur posé dessus le dit.

### Parcourir la sauvegarde

Pour retrouver une photo, pas besoin de restaurer un album. Dans le menu
**Plus** de la carte de la sauvegarde, appuyez sur **Parcourir…**. Une
fenêtre montre les albums qui sont en ligne, avec leurs petites images et
leurs textes.

- **Quelle sauvegarde** revient à un jour plus ancien, pour retrouver une
  photo ou un album supprimés depuis.
- Un double-clic ouvre une photo en taille réelle. Gauche et Droite passent à
  la précédente et à la suivante, Échap revient à la liste.
- Pour récupérer des photos, cochez-les et appuyez sur **Ramener**. Elles sont
  copiées dans leur album, dans la photothèque d’où elles viennent si elle est
  ouverte, sinon dans la photothèque d’importation. Leurs fichiers bruts, vos
  textes et vos cœurs viennent aussi, et chaque fichier est vérifié. Un album
  disparu est recréé.

Une photo qui est encore dans la photothèque n’est pas copiée deux fois, et une
photo qui est dans la corbeille de son album en sort. Quand une autre photo de
l’album porte le même nom, rien n’est remplacé, et le **Journal** le dit. Un
fichier qui est dans la photothèque mais abîmé n’est pas réparé : restaurez
plutôt son album dans un dossier vide.

Les petites images et les textes sont gardés sur votre ordinateur, pour que
l’album s’ouvre tout de suite la fois suivante, même sans réseau. **Supprimer
les petites images** les efface. Les photos vues en taille réelle sont
supprimées à la fermeture de la fenêtre. La sauvegarde elle-même ne change
jamais.

Chez OVH, avec **Infrequent Access** et **Active Archive**, ouvrir une photo
ou la ramener est facturé. Regarder les albums et les petites images ne l’est
pas. Cette fenêtre n’a été essayée que sur un stockage de test, pas encore
chez OVH.

### Restaurer les photos

Appuyez sur **Restaurer…** sur la carte de la sauvegarde, sur la page
d’accueil. Une fenêtre demande :

- **Quelle photothèque**, quand le stockage contient la sauvegarde de
  plusieurs : une restauration ramène les albums de l’une d’elles. Pour une
  autre, restaurez encore, dans un autre dossier.
- **Quelle sauvegarde** : la dernière, ou une plus ancienne, par sa date.
- **Quels albums** : tous, ou ceux que vous cochez. Chacun montre son nombre
  de photos et sa taille.
- **Vers quel endroit** : un dossier vide, ou un disque vide.

La fenêtre dit combien il y a à restaurer et combien de place est libre. Rien
ne commence si la place manque. Les photos sont téléchargées, déchiffrées et
comparées à leur somme de contrôle une par une. Rien ne change dans vos
photothèques, ni en ligne.

Les Tâches montrent l’avancement, et vous pouvez arrêter. Pour continuer,
restaurez de nouveau les mêmes albums dans le même dossier : ce qui y est
déjà n’est pas téléchargé deux fois. À la fin, *rangée* dit combien de photos
sont revenues, et nomme chaque fichier qui n’est pas revenu, avec la raison.

Le dossier est alors une photothèque de *rangée* comme une autre : appuyez sur
**Ouvrir cette photothèque** pour voir ses albums. Si vous n’avez restauré que
certains albums, c’est une copie qui ne contient que ceux-là. Elle peut être
synchronisée et sauvegardée en ligne comme les autres.

L’entreprise peut facturer le retour des photos, surtout depuis les sortes
de stockage prévues pour ce qui est rarement lu.

### Comment marche votre stockage S3, et ce qui est facturé

![Comment marche votre stockage S3, et ce qui est facturé](s3.svg)

S3 est une façon de garder des fichiers sur les ordinateurs d’une entreprise,
et de payer ce que l’on utilise. Amazon l’a fait en premier ; beaucoup
d’autres entreprises proposent aujourd’hui un stockage qui marche de la même
façon, dont OVH. Vos fichiers sont dans un **conteneur**, aussi appelé «
bucket ». Il n’y a pas de taille à choisir : il grandit avec ce que vous y
mettez. Deux clés l’ouvrent, et son endpoint dit où il se trouve.

Il n’y a pas un prix unique. La facture additionne plusieurs choses, et chaque
entreprise a ses propres prix :

- **Stockage** : ce que vous gardez, aussi longtemps que vous le gardez. Le
  prix est celui de 1 Go pendant un mois : 100 Go gardés un demi-mois coûtent
  autant que 50 Go gardés un mois entier. Si le **Versioning** est activé, les
  anciennes versions que garde un conteneur comptent aussi.
- **Envoi**, aussi appelé « ingress » ou trafic entrant : ce que vous envoyez.
  La plupart des entreprises ne le font pas payer.
- **Téléchargement**, aussi appelé « egress » ou trafic sortant : tout ce qui
  quitte le conteneur vers internet. C’est ce que vous lisez quand vous
  parcourez ou restaurez une sauvegarde, et aussi chaque photo vue par ceux
  qui ouvrent un album que vous partagez en page web. Certaines entreprises
  font payer chaque Go, et cela peut coûter plus que de garder ce Go pendant
  un mois. C’est la surprise habituelle d’une facture.
- **Requêtes** : chaque fichier envoyé, lu ou listé est une requête. Certaines
  entreprises les font payer, par milliers.
- **Stockage froid** : les sortes de stockage prévues pour ce qui est rarement
  lu coûtent moins cher à garder. Mais chaque Go relu a un prix, en plus du
  téléchargement, et un fichier supprimé trop tôt est facturé comme s’il était
  resté un certain nombre de jours.

Chez OVH, avec la sorte **Standard**, seul le stockage se paie : l’envoi, le
téléchargement et les requêtes sont gratuits. **Infrequent Access** et
**Active Archive** ajoutent le prix de la relecture, et au moins 30 ou 90
jours. C’est ce que disait [la page
d’OVH](https://www.ovhcloud.com/en-ie/public-cloud/object-storage/classes/) en
décembre 2026. Amazon, par exemple, fait aussi payer [le téléchargement et les
requêtes](https://aws.amazon.com/s3/pricing/). Regardez les prix de votre
entreprise avant de choisir.

Un exemple, avec des prix inventés : à 0,01 € pour 1 Go par mois, une
sauvegarde de 500 Go coûte 5 € chaque mois. Si le téléchargement coûte 0,05 €
pour 1 Go, la restaurer en entier coûte 25 €, une fois. Là où le
téléchargement est gratuit, cela ne coûte rien de plus.

### Ce que cela coûte

*rangée* estime ce que chaque stockage coûte par mois : pour chaque album sur
la page des albums et dans le panneau de droite, et pour chaque stockage sur
la page d’accueil. Pour un album qui ne va pas vers un stockage, la page dit
ce qu’il y coûterait.

L’estimation compte tout ce qui doit s’y trouver une fois la sauvegarde
complète. Pour OVH, *rangée* utilise ses prix publics de décembre 2026, hors
taxes. Pour une autre entreprise, tapez le prix de 1 Gio pendant un mois dans
la fenêtre de son compte ; ce que vous y tapez remplace aussi le prix d’OVH.
Rien n’est estimé pour un serveur par SFTP, FTPS ou FTP.

Récupérer des photos, les anciennes versions qu’un conteneur garde et la
durée minimale facturée par OVH ne sont pas comptés. C’est la facture de
l’entreprise qui fait foi.

### Ce que cela coûte vraiment

L’estimation n’est qu’un calcul. Si vos stockages sont chez OVH, *rangée* peut
aussi lire ce qu’OVH compte vraiment pour eux. Il ne connaît pas encore
d’autre entreprise.

Les clés d’un stockage ne peuvent pas lire ce qu’il coûte : OVH demande une
autre clé. Quand vous ajoutez votre stockage S3 chez OVH, *rangée* propose
d’ajouter aussi cette clé. Vous pouvez aussi le faire plus tard :

1. Dans **Paramètres**, **Comptes**, appuyez sur **Ajouter un compte** et
   choisissez **OVH API**.
2. Appuyez sur **Ouvrir la page d’OVH**, et connectez-vous avec le compte
   qui contient vos conteneurs.
3. Donnez un nom à la clé, et choisissez sa durée de validité. Laissez
   telles quelles les deux lignes qui commencent par GET : avec elles, la
   clé ne peut que lire vos projets et leur utilisation. Elle ne peut rien
   commander, ni modifier, ni supprimer.
4. Si l’adresse Internet de votre domicile ne change jamais, vous pouvez
   n’autoriser que cette adresse. La clé ne sert alors à personne ailleurs,
   mais *rangée* ne peut pas non plus lire les coûts en voyage.
5. Appuyez sur **Create keys** chez OVH, et copiez les trois codes dans
   *rangée*. OVH ne les montre qu’une fois. Ils sont gardés dans le trousseau
   de votre ordinateur.

Une tuile de la page d’accueil montre ensuite le total de ce mois-ci jusqu’à
présent, et celui du mois précédent. Appuyez dessus pour voir chaque
conteneur, mois par mois. Seuls les conteneurs que *rangée* utilise sont
comptés, pas les autres que vous pouvez avoir là-bas.

*rangée* interroge OVH une fois par jour. **Lire les coûts**, dans cette
fenêtre, l’interroge à nouveau tout de suite.

Les montants sont ceux qu’OVH compte. Ils peuvent différer de votre facture,
par exemple à cause des taxes.

### Un conteneur qu’OVH copie dans une autre région

OVH peut copier un conteneur dans une autre région tout seul, ce qu’il
appelle réplication. Vous l’activez chez OVH. Dans la fenêtre du compte,
appuyez sur **Dupliquer**, puis tapez l’endpoint et le nom de l’autre
conteneur. Il devient un compte de plus. Tout le reste est copié ; les clés
doivent pouvoir lire l’autre conteneur.

Le double est un stockage comme les autres, mais **OVH le remplit depuis un
autre conteneur** est activé : *rangée* n’y envoie rien. Après chaque
sauvegarde, *rangée* regarde quelles photos y sont arrivées, et regarde à
nouveau toutes les cinq minutes pendant une heure jusqu’à ce qu’elles y
soient toutes. **Vérifier** regarde tout de suite. Une photo y compte, comme
une copie de plus dans la règle 3-2-1, quand tous ses fichiers sont arrivés.
Les deux conteneurs dépendent toujours de votre seul compte chez OVH.

Si le premier conteneur est perdu, ouvrez la fenêtre du compte du double et
désactivez **OVH le remplit depuis un autre conteneur** : les sauvegardes
continuent là. Le premier n’est pas nécessaire pour cela.

OVH ne copie pas tout seul ce qui a été envoyé avant l’activation de la
réplication : demandez-lui là-bas de répliquer les objets existants. Quand
vous changez la phrase secrète du premier conteneur, tapez aussi la nouvelle
dans le double.

### Changer la phrase secrète

Tapez ou générez une autre phrase secrète et appuyez sur **Changer la phrase
secrète**. Les photos ne sont pas envoyées à nouveau. Un conteneur qui garde
les versions a encore son ancienne clé, que l’ancienne phrase secrète
ouvre : si quelqu’un a vu cette phrase, recommencez dans un nouveau
conteneur.

## Importer

### Depuis une carte ou un dossier

Une source est un volume qui a un dossier `DCIM`, ou n’importe quel dossier que
vous choisissez, sous-dossiers compris. Chaque fichier est copié, relu depuis
la photothèque et comparé par somme de contrôle SHA-256 avant de compter comme
importé. Un import s’arrête dès que le disque refuse un fichier, ou quand trois
copies de suite reviennent différentes de leur source.

![Ce qu’un import fait d’un fichier](import.svg)

### Depuis un téléphone ou un appareil photo en USB

L’appareil apparaît sur la page d’accueil et parmi les sources de la page
Importer. Un téléphone doit être déverrouillé, avec « Transfert d’images »
(PTP) choisi comme usage de l’USB. Ses dossiers d’images sont listés, chacun
avec une case : le dossier de l’appareil photo d’un téléphone est coché au
départ. Ce qui a été pris sur un appareil est retenu dans la photothèque
d’importation, si bien que seul ce qui est nouveau est montré la fois suivante.
Les fichiers sont copiés, vérifiés et supprimés selon les règles d’une carte
mémoire.

Pas encore : les films d’un appareil ne montrent pas d’aperçu avant d’être
importés, et un import depuis un appareil qui a été arrêté ne reprend pas de
lui-même.

### Choisir quoi importer

- La source est montrée avec **une ligne par évènement**, et
  quelques-unes de ses photos. Un évènement est ce qui a été pris au même
  endroit sans pause de plus d’un jour : une soirée qui dépasse minuit reste
  sur une seule ligne. Les photos qui ne disent pas où elles ont été prises
  sont coupées après six heures sans photo. La liste peut être ordonnée par date puis lieu,
  ou par lieu puis date.
- Les cases **JPEG/HEIF**, **Raw** et **Vidéos** choisissent les fichiers à
  importer ; *rangée* s’en souvient. Une photo qui n’a qu’un JPEG est laissée
  de côté quand JPEG/HEIF n’est pas coché, et la page dit combien le sont.
  Ce qui est laissé de côté reste sur la carte et n’est jamais supprimé.
  Vous pouvez l’importer plus tard : un fichier raw rejoint alors sa photo.
- Cochez les lignes à importer en cliquant ou en faisant glisser sur elles.
- Tapez un **nom d’album**, puis cliquez sur les lignes qui y vont. Les lignes
  qui reçoivent le même nom partagent l’album ; les lignes sans album sont
  rangées par jour.
- Sous le nom de l’album, trois champs facultatifs reçoivent **un titre, une
  légende et des mots-clés**. Ils sont écrits sur chaque photo importée dans
  cet album. Les photos déjà dans la photothèque sont laissées telles quelles.
- Les lignes **déjà importées** le disent, et quand. Un fichier dont le contenu
  est déjà dans la photothèque n’est pas copié à nouveau : importer deux fois
  la même carte est donc sans danger. Une photo dans la corbeille d’un album
  compte comme importée jusqu’à ce que cette corbeille soit vidée.
- Quand une autre de vos photothèques contient les photos, la ligne le dit et
  n’est pas cochée au départ, même si cette photothèque n’est pas connectée.
  Cochez-la pour les avoir aussi dans cette photothèque-ci.

### Après l’import

Quatre cases, en haut de la page Importer, disent ce qui est calculé à
partir des photos une fois qu’elles sont importées : **Qualité et photos
semblables**, **Décrire les photos**, **Trouver les personnes**, **Lire le
texte**. Décrire a besoin de la première. Leur état de départ se règle dans
les paramètres. Rien n’est calculé sans qu’une case soit cochée ; les albums
plus anciens se traitent depuis leur menu. Voir [Ce que *rangée* calcule à
partir des photos](#ce-que-rangée-calcule-à-partir-des-photos).

### Copier ou déplacer

En haut de la page Importer, choisissez **Copier** ou **Déplacer** :

- **Copier** : les photos restent aussi là où elles sont. C’est le choix de
  départ ; pour une carte, un téléphone ou un appareil photo, il se change dans
  les paramètres.
- **Déplacer** depuis le même disque : les photos changent de dossier et rien
  n’est réécrit. C’est plus rapide et cela ne prend pas plus de place. Chaque
  fichier est lu une fois, pour sa somme de contrôle.
- **Déplacer** depuis un autre endroit : chaque photo est copiée. Une fois
  toutes copiées et vérifiées, elles sont supprimées de là où elles étaient.
  Rien n’est supprimé après un import arrêté ou annulé, ni un fichier qui a
  changé depuis, ni un fichier qui a pris un autre nom parce que le sien était
  pris.

**Déplacer** n’est pas proposé pour une source protégée en écriture. Les
dossiers devenus vides restent où ils sont. Si le courant est coupé pendant un
déplacement, *rangée* retrouve les photos à la prochaine ouverture de la
photothèque et remet en place celles qui ne sont pas encore dans un album.

Les fichiers XMP, comme ceux de darktable, suivent leur photo. Quand la photo
est déjà dans la photothèque, son fichier XMP reste où il était.

### Les photos que vous avez déjà dans des dossiers

*rangée* ne travaille pas dans un dossier qui contient déjà des photos : une
nouvelle photothèque commence vide. Pour mettre de l’ordre dans d’anciens
dossiers :

1. Appuyez sur **Commencer une nouvelle photothèque…** et choisissez un dossier
   vide, sur le même disque si vous voulez.
2. Sur la page Importer, appuyez sur **Choisir un dossier…** et choisissez
   l’ancien.
3. Choisissez **Déplacer**, puis nommez les albums comme pour tout import.

## Les tâches, et quitter pendant qu’elles tournent

Le panneau Tâches, en bas de la fenêtre, montre chaque travail avec sa
progression, le temps écoulé, le temps restant et l’heure à laquelle il
devrait finir. Une tâche peut être arrêtée ; ce qu’elle a fait reste fait.
Le Journal, à côté, liste ce qui s’est passé fichier par fichier. Pendant
qu’une tâche tourne, un cercle autour de l’icône du bouton **Tâches** montre
où elle en est.

Les albums qui attendent d’être traités forment une file d’attente dans le même
panneau, une ligne par album. Des flèches font passer un album plus tôt ou plus
tard, un bouton le met en pause, et un autre arrête ce qui reste à faire pour
lui. La file d’attente est conservée dans la photothèque.

![La file d’attente des albums à traiter](queue.svg)

Quitter pendant qu’un travail tourne pose d’abord la question :

- **Ne pas quitter.**
- **Quitter et arrêter les tâches** : rien ne continue la fois suivante, et la
  file d’attente des albums est vidée.
- **Quitter et reprendre au prochain lancement** : un import, une vérification
  et les albums qui attendent reprennent là où ils se sont arrêtés, la
  prochaine fois que leur photothèque est ouverte.

## Messages

La cloche, en haut à droite de la fenêtre juste à gauche du menu, garde ce
qu’il faut savoir. Un point sur elle dit qu’il y a un message non lu. Un
clic dessus, ou Ctrl+M, ouvre la liste, groupée par nature :

- **Problèmes** : une tâche a échoué, ou des fichiers sont à regarder. C’est
  dit même quand la tâche était courte.
- **De la part de *rangée*** : une nouvelle version, ou un message important,
  écrits sur le site de *rangée*. Ils sont lus une fois par jour. Rien n’est
  envoyé sur vous ni sur vos photos ; le site voit votre adresse internet,
  comme pour toute page. Un interrupteur dans **Paramètres**, **Général**,
  arrête cela.
- **Copies et sauvegardes en retard** : des photos attendent depuis plus
  d’un mois de partir vers l’une de vos copies ou de vos sauvegardes en ligne.
- **Disques presque pleins** : il reste moins de 5 % de libre sur le disque de
  la photothèque d’importation ou sur une copie branchée.
- **Albums toujours partagés** : un album a été partagé en page web, ou mis
  à jour, il y a plus de 6 mois, et toute personne qui a le lien le voit
  encore. Un clic ouvre la liste où vous pouvez cesser de le partager.
- **Tâches terminées** : des photos que vous partagez sont arrivées, ou une
  autre tâche que vous avez lancée a pris plus d’une minute, et elle est
  finie.
- **Défi photo** : les thèmes que Wikimedia Commons, la photothèque de
  Wikipédia, propose chaque mois. Tout le monde peut participer, avec des
  photos qui n’y sont pas encore. Un message par mois ; un clic ouvre la
  page du défi dans votre navigateur. Un interrupteur, dans **Paramètres**,
  **Général**, l’arrête.
- **Souvenirs** : vos souvenirs du jour. Un message par jour, qui prend la
  place de celui de la veille.

Un clic sur un problème ouvre le Journal ; un clic sur un autre message ouvre
la page dont il parle. Un message reste nouveau jusqu’à ce que vous l’ouvriez
ou le marquiez comme lu ; il est alors montré en gris, et son premier bouton le
marque de nouveau comme non lu. Les deux boutons à côté d’un message le
marquent comme lu et le suppriment ; **Tout marquer comme lu** et **Tout
supprimer** le font pour toute la liste. Une notification du bureau a les deux
mêmes boutons. Les messages restent jusqu’à ce que vous les supprimiez, même si
*rangée* a été fermé entre-temps. Ils sont gardés sur votre ordinateur, pas
dans vos photothèques. Une tâche que vous arrêtez vous-même ne donne pas de
message.

### Les rappels

Le mois part de la dernière sauvegarde ou synchronisation, ou du dernier
jour où rien n’attendait : une photo importée aujourd’hui n’est jamais en
retard aujourd’hui. Une copie qui n’est pas branchée est rappelée aussi. Un
stockage rempli par un autre conteneur ne donne pas de rappel : il n’y a
rien à faire de votre côté.

Un rappel disparaît de lui-même une fois la sauvegarde ou la synchronisation
faite, ou quand le disque a de nouveau de la place. Si vous le retirez
avant, il revient après un mois. Le rappel d’un album partagé en page web
disparaît quand vous mettez l’album à jour ou cessez de le partager. Retiré
avant, il revient après 6 mois.

### Sur le bureau

Pendant que vous utilisez un autre programme, les problèmes et les tâches
terminées apparaissent aussi dans une notification du bureau. Un clic dessus
ramène *rangée* et ouvre ce dont elle parle. *rangée* doit être ouvert : une
fois fermé, il ne dit rien.

Dans les paramètres, sous **Général**, vous choisissez quels messages vous
voulez, si le bureau les montre aussi, et quand une copie ou une sauvegarde
est en retard : après 1, 3 ou 6 mois.

## Souvenirs

Chaque jour, *rangée* fait revenir quelques-unes de vos anciennes photos,
jusqu’à quatre souvenirs. Ce sont des cartes sur la page d’accueil, et des
lignes sous **Souvenirs** dans le panneau de gauche. Un clic fait défiler
les photos d’un souvenir, quinze au plus, en mosaïque glissante (voir
[Diaporama](#diaporama)). Échap montre ensuite sa page, comme les autres :
vous pouvez noter les photos, les partager ou les voir en plein écran. Les
paramètres, sous **Souvenirs**, permettent de choisir un autre diaporama, ou
la page seulement.

Aucune IA ne les choisit. *rangée* se fie à ce qu’il sait déjà : les dates,
les lieux, les personnes, les albums, vos cœurs, puis sa propre note. Avec
un peu de hasard, chaque jour est différent, mais le choix reste le même
toute la journée.

Seules les meilleures photos reviennent : celles qui ont quatre ou cinq
cœurs, ou celles à qui *rangée* a donné quatre ou cinq étincelles quand vous
n’avez donné aucun cœur. Avec trois cœurs, il faut aussi quatre étincelles,
si la photo a été analysée. Quand un album n’a pas été analysé, *rangée* ne
peut pas en connaître les meilleures photos et choisit au hasard :
analysez-le pour de meilleurs souvenirs.

### Ce qui revient

- **À la même date** : des photos prises vers la même date, il y a un an ou
  plus. Trois photos suffisent ; pour tous les autres souvenirs, l’album, le
  lieu ou la période doit en compter huit.
- **Les personnes au fil des années** : une personne que vous avez nommée,
  sur au moins deux années différentes.
- **Les personnes souvent ensemble** : au moins deux personnes que vous avez
  nommées, sur les mêmes photos au moins trois jours différents. Celles qui
  sont ensemble depuis le plus d’années passent en premier.
- **Voyages et albums** : un album, ou quelques jours dans une même ville,
  vieux d’au moins six mois.
- **Années et saisons** : une année ou une saison terminée. L’année qui
  s’achève compte à partir du 26 décembre.

Un souvenir déjà montré se repose trois mois, tant qu’il y en a d’autres.
Quand il n’y a rien à montrer, il n’y a pas de carte. Les vidéos, les photos
qui ne disent pas quand elles ont été prises et les photos marquées pour la
corbeille ne reviennent jamais. Un souvenir ne contient jamais deux photos
qui montrent presque la même chose, ni deux photos prises en moins d’une
minute : il vaut mieux qu’il soit court. S’il reste moins de trois photos,
il n’y a pas de souvenir.

### Cacher un souvenir ou une personne

Il vaut mieux laisser certaines photos en paix. Le bouton à trois points
d’une carte propose **Ne plus montrer ce souvenir** et, pour une personne,
de ne plus la montrer. Les photos d’une personne cachée ne reviennent dans
aucun souvenir, mais elles restent dans leurs albums. Les paramètres, sous
**Souvenirs**, listent ce que vous avez caché ; **Montrer à nouveau** le
fait revenir. Vous y choisissez aussi quelles sortes de souvenirs vous
voulez, ou vous les désactivez tous.

Ce qui a été montré et ce que vous avez caché sont gardés sur votre ordinateur,
pas dans vos photothèques.

### La petite ligne sous le titre

Elle donne les dates ou le nombre de photos. Si vous préférez, un modèle
peut l’écrire, pour rappeler ce que montrent les photos : activez **Faire
écrire la petite ligne par le LLM** dans les paramètres, sous **Souvenirs**.
C’est désactivé au départ, et il faut Ollama. Le modèle des publications
écrit la ligne d’après les légendes, jamais d’après les photos. Un souvenir
qui a moins de trois légendes différentes garde sa ligne simple. Passez la
souris sur une carte pour voir quel modèle a écrit sa ligne. Comme tout ce
qu’écrit un modèle, elle peut être fausse.

## Parcourir

### Le panneau de gauche

Il liste la photothèque par albums, dates, souvenirs, lieux, personnes,
mots-clés et appareils. Un clic sur **Albums** ouvre la page des albums, un
clic sur **Dates** la Chronologie, un clic sur **Souvenirs** les cartes du
jour, un clic sur **Lieux** la carte, et un clic sur **Mots-clés** le nuage de
mots-clés.

**Albums** montre les albums par année, la plus récente en premier. Celle-ci
est ouverte au départ, les autres sont repliées : la flèche les ouvre. Un
clic sur une année montre toutes ses photos. Un album sur plusieurs années
est au-dessus des années. Les photos sans album sont à la fin de leur année,
par jour. Un album qui a plusieurs dossiers est un arbre : l’album, puis ses
années, ses mois et ses jours.

Le petit bouton à droite d’**Albums** les trie : par date, par nom, par
nombre de photos, ou selon la moyenne des cœurs que vous avez donnés, dans
un sens ou dans l’autre. Pour tout autre tri que la date, les années
disparaissent : les albums forment une seule liste, et les photos sans album
sont ensemble à la fin, sous **Aucun album**. Les majuscules et les accents
d’un nom ne comptent pas. Un album dont aucune photo n’a de cœur vient en
dernier ; laissez le pointeur sur un album pour lire sa moyenne. La note
automatique n’est pas proposée : elle compare entre elles les photos d’un
même album, si bien que tous les albums ont à peu près la même moyenne.

**Dates** montre les années, leurs mois, puis les jours de chaque mois. Le
bouton à sa droite met en premier les plus anciennes ou les plus récentes.

### Le champ d’emplacement

En haut de la fenêtre. Tapez une partie d’un nom d’album, une date comme
`2026-08`, une recherche, ou une commande comme `import`, puis appuyez sur
Entrée. Précédent et suivant fonctionnent comme dans un navigateur web, et
n’importe quelle page peut être ajoutée aux favoris. **Accueil** et
**Historique** sont à sa gauche, après Précédent et Suivant. À sa droite se
trouvent **Favoris**, **Importer**, **Paramètres**, la cloche et le menu. Ce
qui est prévu et pas encore construit est affiché en gris, à sa future
place.

**Documentation**, dans le menu et sur la page d’accueil, ouvre ce texte
dans une fenêtre à part, qui reste au-dessus de celle de *rangée*. Son
sommaire est à gauche. La liste en haut change sa langue : **Automatique**
est celle de *rangée*.

Le champ en haut à gauche, ou Ctrl+F, cherche dans le texte. Il trouve les
textes qui contiennent tous les mots tapés ; le début d’un mot suffit, et
les accents et les majuscules ne comptent pas. Entrée va au suivant,
Maj+Entrée au précédent. Le sommaire ne garde que les parties où quelque
chose a été trouvé.

### La Chronologie

Toutes les photos de la photothèque sur une seule page, les plus anciennes
d’abord, ou les plus récentes : le bouton à droite de **Dates** le choisit. La
première photo de chaque jour porte sa date. Les vignettes sont lues à mesure
que la page arrive à elles, si bien qu’une photothèque de dizaines de milliers
de photos s’ouvre aussi vite qu’une petite.

### La règle

Dans la Chronologie, et sur la page d’une année, d’un mois ou d’un jour, une
règle entre les photos et la barre de défilement montre le temps, de la
première photo de la page à la dernière.

- La date et l’heure de la première photo et de la dernière sont toujours
  écrites, à ses deux bouts. La plus ancienne est en haut quand les photos
  les plus anciennes viennent d’abord.
- Un repère dit la date des photos que vous regardez, et avance quand vous
  faites défiler. Autour de lui le temps est étiré, pour qu’on lise les
  jours et les heures. Partout ailleurs il est régulier : une année prend
  autant de place qu’une autre, avec ou sans photos.
- Les barres grises disent quand vous avez pris des photos : une barre par
  jour, plus longue quand il y a plus de photos. Pas de barre : pas de photo
  ce jour-là. Sur une page de quelques jours, il y a une barre par heure.
- Cliquez sur une date, ou glissez le long de la règle, pour y aller.

### La page des albums

Un tableau de tous les albums : leurs dates, leurs photos, leur taille,
combien de photos sont analysées et combien sont marquées pour la corbeille.
Pour chaque copie, une colonne dit si l’album y est ; pour chaque stockage,
une colonne dit où en est sa sauvegarde et ce qu’elle coûte. Les deux
permettent de choisir si l’album y va. Un clic sur un album l’ouvre ; un clic
sur le titre d’une des premières colonnes trie le tableau. La colonne **Règle
3-2-1** dit si chaque album la suit.

### La liste des photos

- Les photos sont montrées en grille d’images ; un curseur, en bas à droite,
  règle leur taille. Tout à droite, chaque ligne contient une seule photo.
- Gauche et Droite réduisent ou agrandissent les photos. Haut et Bas montent
  ou descendent d’une ligne. Page préc. et Page suiv. vont à la photo
  d’avant ou d’après, une par une.
- Au-dessus, la première ligne change ce qui est vu : photos, vidéos ou les
  deux, photos semblables ensemble ou séparées, avec ou sans la qualité.
  Chaque choix est une case à cocher ; photos et vidéos ne peuvent pas être
  décochées toutes les deux. La seconde agit sur les photos sélectionnées :
  note, étiquette, **Comparer**, **Analyser**, **Partager**, **Copier**,
  **Déplacer**, **Ouvrir avec** et la corbeille. Un clic droit sur une photo
  propose la même chose.
- Pointer une photo indique sa taille, sa date, son album et quand elle a été
  vérifiée pour la dernière fois.
- La coche en bas à droite d’une photo la sélectionne en plus de celles déjà
  sélectionnées. Une fois plusieurs photos sélectionnées, un clic sur une
  autre l’ajoute et un clic sur une photo sélectionnée la retire. Maj et un
  clic sélectionnent toutes les photos, de la dernière sélectionnée à
  celle-ci. Échap les désélectionne toutes.
- Un double clic ouvre la photo : dans *rangée*, ou dans le programme choisi
  dans les paramètres.

### Filtrer une page

**Filtrer**, sur la première ligne au-dessus des photos, ne montre que
certaines photos de la page : par votre note (tant de cœurs ou plus, ou
aucune), par la note automatique (tant d’étincelles), par étiquette de
couleur, appareil, objectif, mot-clé et personne. Ce qui est proposé est ce
qu’ont les photos de la page.

- Une photo doit répondre à chaque sorte de chose demandée. De plusieurs
  étiquettes, appareils, objectifs, mots-clés ou personnes, un seul suffit.
- Les mots-clés forment un arbre, comme dans le panneau de gauche. Une
  flèche ouvre une branche ou un groupe ; sa case coche tous les mots-clés
  qui sont dessous, et montre un tiret quand certains seulement sont cochés.
- Au-delà de dix, les personnes sont en groupes de dix au plus, par ordre
  alphabétique. Un groupe porte les premières lettres de sa première
  personne et de sa dernière, comme **BEN…CHL**. Il s’ouvre et se coche
  comme un groupe de mots-clés.
- Le titre dit combien de photos sont affichées, comme « 12 sur 340
  photos ». **Enlever le filtre** les montre toutes de nouveau ; aller à une
  autre page aussi.
- Une photo que vous notez ou étiquetez pendant que le filtre est en place
  reste là jusqu’à ce que vous changiez le filtre ou la page.
- Ce qui agit sur toute la page, comme **Analyser** sans sélection ou la
  corbeille, n’agit que sur les photos affichées.

### Une photo

La visionneuse montre la photo aussi grande que la fenêtre. Les flèches vont à
la photo précédente et à la suivante ; Ctrl et la molette, ou deux doigts sur
un pavé tactile, l’agrandissent. Une vidéo s’ouvre de la même façon, avec un
bouton de lecture et une barre de temps : Espace lance la lecture ou la met en
pause.

Le bouton d’écran, ou F11, montre la photo seule sur tout l’écran ; depuis
la liste, F11 ouvre ainsi la photo sélectionnée, de même que l’icône d’écran
en haut à droite de la photo sous le pointeur. Les flèches et les touches
d’étoiles y fonctionnent ; dès que vous appuyez sur une touche d’étoiles,
les cœurs et les étincelles s’affichent jusqu’à ce que vous quittiez le
plein écran. F11 ou Échap revient à la fenêtre.

### Diaporama

**Diaporama**, dans la barre du bas à côté du curseur de la taille des
images, fait défiler les photos de la page sur tout l’écran. Si plusieurs
sont sélectionnées, seules celles-là défilent ; si une seule l’est, il
commence par elle. Les vidéos sont laissées de côté. Après la dernière photo
il recommence, et l’écran ne se met pas en veille.

La petite flèche à côté du bouton propose trois modes ; *rangée* retient le
dernier utilisé :

- **Photos** : chaque photo est montrée entière et ne bouge pas.
- **Photos en mouvement** : chaque photo remplit l’écran et se rapproche,
  s’éloigne ou glisse, vers les visages si *rangée* en a trouvé. Ses bords
  peuvent sortir de l’écran.
- **Mosaïque glissante** : des photos de tailles différentes remplissent une
  grille de trois cases sur trois. D’autres glissent à leur place, le plus
  souvent une par une, ici ou là. Avec moins de dix photos, la grille est
  plus petite, pour qu’aucune ne se voie deux fois. Les bords d’une photo
  peuvent être coupés ; les visages restent visibles quand *rangée* les a
  trouvés.

Le titre de la page ou du souvenir s’affiche sur la première photo, dans les
trois modes. Dessous, on lit quand les photos ont été prises, ou combien il
y en a quand le titre est une date.

Le nom du lieu où une photo a été prise s’affiche en bas à droite, quand la
photo contient sa position. La mosaïque ne le montre pas : elle a plusieurs
photos à la fois.

Espace met en pause. Les flèches gauche et droite vont à la photo précédente
et suivante, ou font venir ou partir une photo de la mosaïque. 1, 2 et 3
changent de mode, et Échap revient à la page. Bouger la souris montre une
barre avec les mêmes choix.

La durée de chaque photo, de 1 à 12 secondes, se règle dans les paramètres,
sous **Général**. Elle est de 3 secondes au départ. La mosaïque change plus
ou moins vite selon ce choix.

#### Musique

Les diaporamas jouent de la musique, dans un ordre tiré au hasard, une fois que
vous l’avez téléchargée : sous **Général** dans les paramètres, **Télécharger
de la musique** liste les morceaux, chacun avec son auteur et sa licence, et
attend que vous les acceptiez. Pour l’instant, il y a deux
morceaux de piano, dans le domaine public : d’autres viendront plus tard.

Le nom de l’auteur s’affiche un moment quand un morceau commence. Il revient
quand vous bougez la souris. Cliquez sur le titre, l’auteur ou la licence pour
ouvrir sa page : le diaporama se met alors en pause. Le haut-parleur de la
barre, ou M, coupe et remet la musique ; mettre le diaporama en pause la met
aussi en pause. La liste complète, avec ses liens, est dans **À propos de
rangée**, sous **Mentions légales**. Pour retrouver des diaporamas muets,
cliquez sur **Supprimer la musique** dans la fenêtre où vous l’avez téléchargée.

### Mosaïque

**Mosaïque**, à côté de **Diaporama**, réunit plusieurs photos en une seule
image, pour l’imprimer, l’envoyer ou la garder. Si deux photos ou plus sont
sélectionnées, elle prend celles-là ; sinon les 30 meilleures de la page,
d’après vos cœurs, puis d’après la note automatique, et une seule de celles
qui se ressemblent. Vous pouvez en demander moins, ou plus, jusqu’à 200 ; si
plus de photos sont sélectionnées, elle prend les 200 meilleures. Elle
marche aussi pour un souvenir. Les vidéos et les photos marquées pour la
corbeille sont laissées de côté.

Toutes les cases de la grille sont égales. Une photo en prend une, ou deux
côte à côte ou l’une au-dessus de l’autre. Elle est coupée pour les remplir,
mais jamais à travers les yeux ou la bouche de quelqu’un : une photo qui ne
peut pas être coupée autant garde une bande vide de deux côtés. Avec
**Désactiver toute IA**, *rangée* ne sait pas où sont les visages, et chaque
photo est montrée entière.

Le titre va dans une bande sous les photos, dans une case parmi elles, ou
nulle part. Vous pouvez le changer, comme la légende qui le suit. La légende
donne les dates ; avec **Activer les LLM pour tout**, un modèle en propose
une autre si assez de photos ont leur propre légende. Il ne voit aucune
photo, et ce que vous écrivez reste.

**Fond** est noir ou blanc, entre les photos et autour d’elles. Le blanc
convient à une image à imprimer, et demande moins d’encre.

**Autre disposition** place les mêmes photos autrement. Ensuite :

- **Enregistrer dans un album…** : la mosaïque devient une photo de l’album
  que vous choisissez ; elle est donc affichée, partagée, copiée et
  sauvegardée avec lui. Elle prend la date de sa photo la plus récente.
  *rangée* ne met jamais une de ses mosaïques dans une autre, ni dans un
  souvenir.
- **Copier** : pour la coller dans un message ou un document.
- **Exporter…** : un fichier JPEG dans le dossier de votre choix.

Vos photos ne sont pas modifiées.

### Le panneau de droite

Ctrl+I montre ce que l’on sait des photos sélectionnées : nom, formats,
taille, dates, album, position avec une petite carte et le nom du lieu, ce
que l’appareil a écrit (appareil, objectif, exposition), ce que *rangée* a
calculé, et les champs que vous pouvez remplir.

Quand aucune photo n’est sélectionnée, le panneau parle de toute la page :
combien de photos, quand elles ont été prises, leur taille, combien vous et
*rangée* en avez noté, leurs albums, leurs appareils et les personnes qui y
sont nommées. Avec un filtre, il parle des photos affichées. Une carte montre
où elles ont été prises. À la fin, de très petites images montrent les
meilleures photos d’abord : par votre note, puis par celle de *rangée*. Celles
qui ressemblent à une meilleure viennent en dernier. Un clic sur l’une va à
cette photo.

Pour un album, le panneau dit aussi, pour chaque copie, si l’album y est et,
pour chaque stockage, où en est sa sauvegarde et ce qu’elle coûte. Les deux
permettent de choisir si l’album y va.

Le panneau a neuf sections : Annotations, Qualité, Personnes, Texte dans la
photo, Partage et description, Fichier, Appareil, Autres champs EXIF et Lieu.
Un clic sur un titre replie ou ouvre sa section, et chacune reste comme vous
l’avez laissée. Une section qui n’a rien à dire n’est pas affichée. Sans
photo sélectionnée, les sections sont Détails, Lieux, Partage, Copies et
sauvegardes, Wikimedia Commons et Meilleures photos.

### Objectifs anamorphiques

Un tel objectif comprime l’image dans sa longueur. Sous **Analyse**, les
paramètres ont un tableau de ces objectifs avec leur rapport ; *rangée* montre
alors leurs photos comme elles doivent être, petites images comprises. Avec
1,6, 7728×5152 devient 7728×3220. **Ajouter un objectif…** propose les
autres objectifs des photos que vous avez importées, et la corbeille retire
un objectif du tableau. Un objectif dont le nom dit « anamorphic » et un
nombre est ajouté tout seul.

Les fichiers ne sont jamais modifiés. Les rapports sont gardés dans la
photothèque, dans `.rangee/LENSES`. Immich reçoit une copie corrigée, un JPEG
qui garde la date, l’appareil et la position ; les fichiers bruts sont envoyés
tels quels. Les autres logiciels montrent toujours l’image comprimée. Une image
déjà plus de deux fois plus longue que large est considérée comme corrigée
ailleurs.

### Les photos qui indiquent le mauvais objectif

Un objectif sans contacts ne dit rien à l’appareil : celui-ci écrit le
dernier objectif choisi dans son menu, qui n’est pas forcément celui
utilisé. *rangée* regarde les photos qui n’indiquent pas d’ouverture, et
seulement celles-là. Quand leurs visages sont analysés, il les juge avec les
photos prises en même temps :

- des visages comprimés ou non distinguent un objectif anamorphique des
  autres ;
- un visage qui remplit l’image vient rarement d’un très grand angle ;
- des photos prises à quelques secondes d’écart ont le même objectif.

La photo elle-même demande alors **Mauvais objectif ?**, avec l’objectif
qu’elle indique. En dessous, **Ignorer** garde cet objectif et lève le
doute, le bouton suivant accepte celui que c’était probablement. **Autre**
propose vos autres objectifs sans contacts, puis **Aucun objectif**, pour
une photo qui ne doit en nommer aucun, et **En ajouter un nouveau…**. Un
objectif ajouté peut aussitôt être choisi pour les autres photos. Une
réponse peut régler les photos prises en même temps.

Le panneau de droite indique aussi **Sans doute le mauvais objectif**,
pourquoi, et offre les mêmes choix, pour une photo ou toutes celles
sélectionnées. Sur une photo sans doute, **Choisir l’objectif** les propose
tous, y compris celui écrit par l’appareil. Le filtre n’affiche que les
photos douteuses avec **Sans doute le mauvais objectif**.

Les fichiers des photos ne sont pas modifiés. L’objectif choisi est écrit
dans le fichier XMP (`exifEX:LensModel` et `exif:FocalLength`) et utilisé
partout : listes, recherche, filtre, et rapport d’un objectif anamorphique.
Rien n’est dit des photos sans visage ni voisine pour les juger, et *rangée*
peut se tromper : rien ne change tant que vous n’acceptez pas.

### Copier une photo

**Copier**, au-dessus des photos ou dans le menu d’une photo, propose deux
copies :

- **Image dans le presse-papiers** fait un JPEG de la photo, quel que soit son
  format, à coller dans un message ou un document. Sous **Général**, les
  paramètres disent comment : sa taille maximale (2048 pixels au départ ; les
  choix sont ceux des photos partagées), sa qualité (85 %), et les métadonnées
  qu’elle emporte : toutes, toutes sauf le lieu, ou aucune, ce qui est le choix
  habituel. Ils disent aussi ce que pèse une telle image, d’après quelques
  photos de la photothèque.
- **Fichiers dans le presse-papiers** copie les fichiers d’origine des
  photos sélectionnées, tels quels, à coller dans un gestionnaire de
  fichiers.

## Trier les photos

### Étoiles et étiquettes de couleur

Cliquez sur l’un des cinq cœurs d’une photo pour lui donner autant
d’étoiles, sans la sélectionner d’abord ; un clic sur le même les enlève. La
ligne au-dessus des photos et le panneau de droite le font, ainsi que les
étiquettes, pour toutes les photos sélectionnées. Les touches 0 à 5 donnent
ce nombre d’étoiles aux photos sélectionnées. F1 à F5 donnent une étiquette
de couleur (rouge, jaune, vert, bleu, violet) ; la même touche l’enlève. Les
deux fonctionnent dans la liste, dans la visionneuse et pendant une
comparaison.

### Titre, légende et mots-clés

Le panneau de droite a un champ pour chacun, enregistré quand on appuie sur
Entrée ou qu’on quitte le champ, pour une photo ou pour plusieurs à la fois.
Les mots-clés se tapent séparés par des virgules. Le panneau de gauche liste
tous les mots-clés utilisés. *rangée* connaît environ 11 000 mots courants :
il les montre dans votre langue et les écrit en anglais dans les fichiers,
pour qu’une chose n’ait qu’un mot, quel que soit son auteur. « ceinture »,
tapé en français, est écrit « belt ». Un mot qu’il ne connaît pas, comme un
nom, est écrit tel que vous l’avez tapé.

### Les mots-clés en arbre

Les mots-clés sont rangés dans dix branches : Personnes, Activité et
événement, Lieu et cadre, Nature, Objet, Bâtiment et art, Marque et texte,
Aspect, Ambiance, et Non rangés. Toutes sauf la dernière ont des groupes ;
un mot-clé est donc au troisième niveau : Objet, puis Mobilier, puis
`chaise`. Un clic sur une branche ou un groupe montre ses photos ; sa flèche
l’ouvre.

Un clic sur **Mots-clés**, dans le panneau de gauche, les montre tous dans
un seul nuage, par ordre alphabétique. Plus un mot-clé a de photos, plus il
est grand, et sa couleur est celle de sa branche. Les branches et les
groupes y sont aussi : les branches en lettres très grasses, les groupes en
gras, les mots-clés en lettres fines. Un clic sur un mot montre ses photos,
et le panneau de gauche s’ouvre à la place de ce mot dans l’arbre.

- *rangée* connaît la place des 11 000 mots qu’il peut donner, et les range de
  lui-même, sans modèle. Les autres mots-clés, comme les noms que vous
  tapez, sont rangés par le modèle qui écrit les textes, à partir des seuls
  mots ; sans modèle, ils restent dans Non rangés.
- Pour déplacer un mot-clé, faites-le glisser sur une branche ou un groupe,
  ou faites un clic droit dessus et choisissez **Déplacer vers…**, où vous
  pouvez aussi créer un groupe. Le modèle ne le déplace plus jamais.
- L’arbre est gardé une seule fois dans la photothèque, dans
  `.rangee/KEYWORDS`. Les fichiers XMP contiennent les mots-clés simples comme
  avant, et à côté ceux qui sont rangés avec leurs parents
  (`Object|Furniture|chair`), pour les logiciels qui montrent un arbre. Les
  noms des branches y sont toujours en anglais.

### Comparer côte à côte

Avec 2 à 16 photos sélectionnées, la touche C ou le bouton Comparer les montre
ensemble.

- La molette, les touches `+` et `-`, ou les boutons du haut agrandissent et
  réduisent ; `*` montre à nouveau les photos entières. Faire glisser déplace.
- Quand **Agrandir et déplacer ensemble** est activé, toutes les photos
  suivent celle sur laquelle vous agissez. Désactivez-le pour en manier une
  seule.
- Un clic choisit une photo, signalée par son cadre : les étoiles, les
  étiquettes et Suppr agissent sur elle.
- Le bouton d’écran en haut à droite de la photo sous le pointeur montre
  cette photo seule sur tout l’écran. Les flèches y parcourent les photos
  comparées ; F11 ou Échap revient à la comparaison.
- Échap revient à la liste.

### Jeter, en deux temps

**Pourquoi marquer d’abord ?** Pour trier vite une grosse séance. Quand il y
a des centaines de photos à passer en revue, vous marquez celles dont vous
ne voulez pas, sans vous arrêter pour hésiter sur chacune. Puis vous y
repensez : les photos marquées sont toujours là, à côté des autres, et une
touche enlève la marque. Vous les mettez à la corbeille toutes ensemble, une
fois votre choix fait.

1. Suppr ou Retour arrière **marque** les photos sélectionnées : un cadre
   rouge en tirets et une icône de corbeille. La même touche enlève la
   marque. Le bouton **Marquer pour la corbeille** le fait aussi, et dit
   **Démarquer** pour des photos déjà marquées. Elles restent à leur place,
   grisées.
2. **Mettre à la corbeille** déplace toutes les photos marquées, chacune
   avec tous ses fichiers, dans la corbeille de leur album. **Tout
   démarquer** enlève au contraire toutes les marques.

**Corbeille de cet album…**, au-dessus des photos d’un album, liste ce que
contient sa corbeille, remet les photos comme elles étaient, et la vide. Vider
la corbeille est la seule façon dont *rangée* supprime une photo de la
photothèque.

Les trois boutons ont trois icônes : une corbeille fermée pour marquer, une
flèche qui entre dans une corbeille pour déplacer, et une flèche qui sort
d’une corbeille pour ouvrir la corbeille.

### Albums

Un clic droit dans la liste des albums crée un nouvel album, en renomme un,
ou en supprime un après avoir demandé. Voir plus bas ce que font la copie et
la suppression. Les photos que l’on fait glisser de la liste sur un album y
sont déplacées avec tous leurs fichiers ; les fichiers d’images que l’on
fait glisser d’ailleurs sur un album y sont importés.

**Déplacer**, au-dessus des photos ou dans leur menu, demande vers quel album
vont les photos sélectionnées : tapez une partie de son nom, ou le nom d’un
nouvel album. **Aucun album** les remet dans les dossiers par jour. Une photo
n’est que dans un seul album : elle quitte donc celui où elle était. Ce que
vous et *rangée* savez d’elle la suit. Une photo reste où elle est quand
l’album en contient déjà une du même nom.

**Annuler l’action**, en bas de la fenêtre, remet les photos à leur place,
celles que l’on a fait glisser aussi. Le bouton reste là tant que *rangée* n’a
rien d’autre à dire. Un album créé pour elles, désormais vide, va dans la
corbeille de la photothèque.

### Les albums et les autres photothèques

*rangée* se souvient des albums de chaque photothèque qu’il a ouverte, avec
quatre petites images de chacun. Ceux qu’aucune photothèque ouverte ne contient
sont en gris, dans le panneau de gauche et sur la page des albums. L’œil, à
côté de **Albums**, les montre ou les cache.

Un clic sur un album en gris ouvre une page à son sujet : ses images, les
photothèques et les sauvegardes en ligne qui le contiennent, et s’il suit la
règle 3-2-1. Si l’une de ces photothèques est connectée, **Ouvrir cette
photothèque et l’album** le montre ; vos nouvelles photos vont toujours dans la
photothèque d’importation. Le panneau de droite dit où en est la règle 3-2-1
pour les albums des photothèques ouvertes.

Dans le menu d’un album, avec un clic droit :

- **Copier dans une autre photothèque** le copie sur une copie connectée de la
  photothèque. Sur un album en gris, **Copier dans cette photothèque**
  l’apporte ici.
- **Supprimer cet album…** demande d’où. **Supprimer de cette photothèque
  seulement** relit chaque photo dans une autre photothèque connectée qui
  contient l’album, puis la supprime ici définitivement. Une photo qui y manque
  ou y est abîmée reste ici. **Supprimer de partout** met l’album dans la
  corbeille de cette photothèque et des copies connectées. Il ne peut alors
  être repris qu’à la main. Les copies débranchées suivent à leur prochaine
  synchronisation, et les sauvegardes en ligne le gardent.
- **Oublier les photothèques déconnectées qui le contiennent…** fait que
  *rangée* ne compte plus ces copies. Sur un album en gris, **Oublier cet
  album…** le retire de la liste. Aucune photo n’est supprimée, et ce qui a été
  oublié revient quand la photothèque est reconnectée.

Copier un album, ou le supprimer de cette photothèque seulement, synchronise
les deux photothèques en entier, pas seulement cet album. **Supprimer de cette
photothèque seulement** est en gris dans une photothèque qui garde tous les
albums, et quand aucune autre photothèque qui contient l’album n’est connectée.

## Ce que *rangée* calcule à partir des photos

Quatre travaux peuvent tourner sur un album. Chacun se demande sur la page
Importer, ou plus tard depuis le menu d’un album.

### Qualité et photos semblables

C’est une aide pour trier quand il y a beaucoup de photos. Après une rafale,
ou une journée de plusieurs centaines de photos, dix images peuvent se
ressembler, et trouver celle qui est nette et où personne ne cligne des yeux
oblige à les ouvrir une par une. *rangée* les regarde toutes d’abord : il
regroupe celles qui se ressemblent, met la meilleure en premier, et montre
lesquelles sont floues, trop sombres ou avec les yeux fermés. Ce n’est qu’une
aide. Il ne jette rien : c’est vous qui choisissez, et une photo floue est
peut-être celle que vous aimez.

Chaque photo est mesurée sur une image réduite : sa netteté, la part de
l’image qui est trop claire ou trop sombre, et, quand un visage est trouvé, la
netteté de ses yeux et la largeur de son sourire. Les photos d’un album sont
ensuite comparées entre elles et reçoivent de 1 à 5 étoiles, la meilleure
toujours 5.

- Ces étoiles sont dessinées par une rangée de cinq étincelles, pleines puis
  creuses. Les étoiles que vous donnez sont une rangée de cinq cœurs,
  au-dessus. Ils sont creux si vous n’en avez donné aucune.
- Les photos d’un même album prises à moins d’une minute l’une de l’autre,
  et dont les images concordent à un petit déplacement près, forment un
  groupe de **photos semblables**, et chacune indique combien elles sont (`≈
  7`).
- **Groupe**, au-dessus des photos, met les photos d’un groupe côte à côte,
  chacune dans un cadre de la même couleur. La première dit combien elles
  sont. La meilleure vient en premier. Aucune autre photo n’est sur leur
  ligne. Rien n’est caché : vous les voyez toutes et vous choisissez. Un
  clic sur l’étiquette sélectionne tout le groupe, puis C le compare. Case
  décochée, chaque photo reste à son heure.
- Les paramètres ont un curseur pour régler à quel point les photos doivent se
  ressembler.

Ce qui a été mesuré se voit à deux endroits :

- La section **Qualité** du panneau de droite a une toile d’araignée et onze
  barres, puis un histogramme des couleurs. Trois des barres concernent le
  visage, quand il y en a un : la netteté des yeux, leur ouverture, et le
  sourire. Dans un groupe, ce sont les yeux les plus fermés qui comptent :
  une seule personne qui baisse les yeux suffit.
- **Qualité**, au-dessus des photos, pose la même chose sur chaque photo de
  la liste, avec ses couleurs dessous. Chaque clic, ou Q, passe de rien à la
  toile, puis aux barres, puis de nouveau à rien ; sa case montre lequel.
  Sur une photo ouverte seule, en plein écran aussi, c’est en bas à gauche.

Chaque barre compare la photo à son seul album. La moins bonne de l’album a
une toute petite barre rouge, la meilleure une barre verte et pleine. Entre
les deux, la barre s’allonge et passe du rouge au jaune, puis au vert. Une
barre n’est pas une note : dans un album de photos nettes, la moins nette a
quand même une barre rouge.

Avec la toile ou les barres, de petits carrés montrent sur la photo ce qui a
été mesuré : un autour de chaque œil, et un autour de la bouche du visage
principal. Leur couleur est celle de la barre : rouge pour les yeux les plus
fermés ou le plus petit sourire de l’album, puis jaune, et vert pour les
meilleurs. Sur une photo de groupe, les yeux de chaque visage assez net ont
leurs carrés. Pour les photos analysées avant que *rangée* dessine ces carrés,
choisissez une fois **Analyser**, puis **Ce qui manque**.

Deux autres barres viennent de la photo en taille réelle et de l’appareil.
**Peu de grain** regarde les parties lisses de l’image. Elle ne dit rien
quand l’appareil devait ajouter du grain, comme sur une pellicule.
**Droite** dit de combien de degrés l’appareil penchait. Seuls certains
appareils l’écrivent, comme le Fujifilm X-T6. Elle est seulement montrée, et
ne compte jamais dans les étoiles.

Le pourcentage sur la photo, aussi dans le panneau de droite, est sa **note
moyenne** : toutes ses mesures prises ensemble, la netteté du sujet et les
yeux comptant le plus. Les étincelles en découlent.

Une photo qui a des semblables montre aussi son rang parmi elles : `#2/5 · 73 %` est la deuxième sur cinq. Le pourcentage dit ce qu’elle vaut à côté de
ces cinq-là seulement, toutes mesures réunies.

### Trouver les personnes

Les visages sont cherchés dans chaque photo, et conservés pour les regrouper
par personne. Voir [Personnes](#personnes).

### Lire le texte

*rangée* lit ce qui est écrit sur vos photos : panneaux, menus, affiches,
billets. Vous retrouvez ensuite une photo par un mot que vous y avez vu.
Voir [Rechercher](#rechercher).

- Le panneau de droite montre ce qui a été lu, sous **Texte dans la photo**,
  avec un bouton pour le copier.
- Ce texte est gardé à part. Il ne va jamais dans vos titres, vos légendes
  ou vos mots-clés, ni dans les fichiers XMP.
- *rangée* lit les langues écrites en lettres latines, le chinois et le
  japonais. Il ne lit pas les autres écritures, comme le coréen, l’arabe ou
  le russe.
- Il fait des erreurs : une lettre fausse, un mot coupé en deux, un texte
  petit ou flou oublié. La recherche accepte quelques lettres fausses.
- Il faut environ 2 secondes par photo. C’est pourquoi sa case, sur la page
  Importer, n’est pas cochée au départ. Les vidéos ne sont pas lues.
- Ce qui est écrit sur la photo d’un passeport ou d’une lettre devient
  cherchable aussi. Cela reste dans vos photothèques et dans vos copies.
- La lecture est faite par un petit modèle contenu dans *rangée*, PP-OCRv5,
  pas par un LLM. Dans nos essais, les LLM écrivaient parfois des mots qui
  n’étaient pas sur la photo.

### Décrire les photos

Un modèle qui voit les images écrit un titre (quelques mots), une légende (une
phrase factuelle) et jusqu’à douze mots-clés pour chaque photo. *rangée* ne
contient pas de tel modèle : il s’adresse à [Ollama](https://ollama.com), un
programme distinct qui fait tourner des modèles sur votre ordinateur. Les
paramètres listent les modèles que détient Ollama et qui peuvent regarder une
image. [Comment l’installer](ai.md#installer-ollama).

- Seuls un titre vide, une légende vide et des mots-clés vides sont
  remplis : ce que vous avez tapé n’est jamais remplacé. Les photos décrites
  avant que *rangée* écrive des titres en reçoivent un quand vous choisissez
  **Analyser › Ce qui manque**.
- Les photos dont l’image est presque la même reçoivent une seule
  description, écrite pour la plus nette. C’est plus strict que pour les
  photos semblables.
- Le modèle ne peut employer que des mots de la liste d’Open Images :
  « belts » devient « belt », et un mot absent de la liste est écarté. Un
  mot sans traduction est montré en anglais.
- Le panneau de droite nomme le modèle qui a écrit un texte. Un texte que vous
  avez modifié est désormais le vôtre.

### Choisir ce que fait l’IA

L’IA fait quatre choses dans *rangée*. Vous choisissez lesquelles.

- **Reconnaître les visages** : elle trouve les visages dans vos photos,
  regroupe les photos d’une même personne, et voit les sourires et les yeux
  ouverts. Cela fait partie de *rangée* : il n’y a rien à installer.
- **Lire** : elle lit ce qui est écrit sur vos photos, comme un panneau ou
  un menu, pour que vous les retrouviez par ce texte. Cela aussi fait partie
  de *rangée*.
- **Comprendre** : elle regarde une photo et trouve ses mots-clés, range les
  mots-clés que vous avez tapés, comprend les phrases que vous tapez dans la
  barre d’adresse, vous aide à écrire des scripts, et répond aux questions
  de vos scripts.
- **Écrire des textes** : elle écrit des légendes, des titres et le texte de
  vos publications, les traduit, et peut écrire une ligne sur vos souvenirs.
  Une IA qui comprend et écrit s’appelle un LLM. Elle tourne dans Ollama, un
  programme à part que vous installez.

Les paramètres, sous IA, offrent quatre choix :

- **Désactiver toute IA** : l’IA ne reconnaît pas les visages, ne lit pas le
  texte des photos et n’écrit rien. Vous écrivez vous-même légendes,
  mots-clés et publications.
- **Désactiver les LLM** : l’IA reconnaît les visages et lit le texte des
  photos, mais n’écrit rien. Vous écrivez vous-même légendes, mots-clés et
  publications. Ollama ne sert pas.
- **Activer les LLM, mais pas pour écrire des textes** : L’IA reconnaît les
  visages et lit le texte des photos. Le LLM trouve et range les mots-clés,
  comprend ce que vous tapez dans la barre d’adresse, et aide pour les
  scripts. Vous écrivez vous-même légendes, titres et publications. Ollama
  doit être installé.
- **Activer les LLM pour tout** : La même chose, et le LLM écrit aussi des
  textes : légendes, titres, publications et lignes des souvenirs. Ollama
  doit être installé.

![Ce que l’IA fait dans rangée, selon votre choix](ai.svg)

La netteté, la lumière, la note automatique et les photos semblables
marchent dans les quatre cas : elles sont calculées, sans IA. Désactiver
l’IA n’efface rien : les noms, les légendes et les mots-clés restent.

Ce qui a besoin de l’IA que vous avez désactivée s’arrête aussi. Un petit
texte en dessous dit pourquoi, avec un lien vers ce choix. Quand vous
réactivez l’IA, tout revient comme vous l’aviez réglé, et les albums qui
attendaient continuent.

Dans les quatre cas, l’IA tourne sur votre ordinateur seulement. Aucune
photo et aucun texte n’est envoyé à une IA en ligne. Cela ne change que si
vous tapez l’adresse d’un autre ordinateur sous Ollama. La seule autre
exception est [un assistant IA à vous](#laisser-entrer-un-assistant-ia), si
vous le laissez regarder vos photos.

[Outils d’IA pour *rangée*](ai.md) explique comment installer Ollama, parmi
quels modèles choisir, quelles langues ils écrivent et ce qu’est la
température.

### Demander, refaire, effacer

- **Analyser**, puis **Ce qui manque**, au-dessus des photos, ou la touche
  A, lance les quatre travaux sur les photos sélectionnées, ou sur toutes
  celles affichées si aucune ne l’est. Seul ce qui manque est calculé.
- Une photo pas encore analysée montre cinq étincelles grises : un clic
  dessus analyse cette photo. Une fois sa qualité connue, elles prennent la
  couleur d’accentuation, et une à cinq sont pleines.
- Un album entier attend dans la file du panneau Tâches ; quelques photos
  sont traitées tout de suite.
- **Analyser** est aussi dans le menu d’un album et d’une photo. **Tout
  refaire** et **Effacer les résultats** demandent lequel des quatre travaux
  est concerné. **Tout refaire** prend toutes les photos affichées quand
  aucune n’est sélectionnée ; **Effacer les résultats** n’agit que sur des
  photos sélectionnées.
- **Les quatre**, sous **Tout refaire**, refait les quatre travaux d’un coup.
  Ceux qui demandent une IA que vous avez désactivée sont laissés de côté.
- **Effacer les résultats** enlève ce que *rangée* a calculé et garde ce que
  vous avez dit : vos étoiles, les textes que vous avez tapés, les visages
  que vous avez nommés.
- Le panneau de droite a une ligne pour chaque travail : son résultat,
  « Non analysé », « En attente d’analyse », « En pause », ou « En cours
  d’analyse » avec l’heure à laquelle il devrait finir. Un clic droit sur
  une ligne en attente propose **Analyser cet album d’abord**.

## Personnes

Le panneau de gauche a une section Personnes : les personnes que vous avez
nommées, puis les groupes de visages qui ressemblent à une même personne et
que nul n’a encore nommés, puis les visages sans semblable, puis ceux que vous
avez écartés.

Une ligne ouvre une page avec les visages :

- **Enregistrer le nom** donne le nom tapé aux visages sélectionnés, ou à tous
  les visages de la page quand aucun n’est sélectionné. Donner le nom de
  quelqu’un d’autre fait des deux une seule personne.
- Les visages qui ressemblent à quelqu’un que vous avez nommé sont montrés sur
  la page de cette personne avec un « ? ». Rien n’est nommé sans vous : **Oui,
  c’est elle** les nomme, **Non, ce n’est pas elle** les renvoie pour de bon.
- **Écarter** sert pour ce qui n’est pas un visage, ou pour les personnes que
  vous ne voulez pas nommer ; **Reprendre** l’annule.
- **Photos** montre les photos de la personne.
- Un clic droit sur un visage propose la même chose, plus **Afficher la
  photo** et **Marquer la photo pour la corbeille**.
- Un clic droit sur une ligne de la section Personnes propose **Renommer…**,
  **Fusionner avec…** et le reste pour tous ses visages.

La partie Personnes du panneau de droite le fait aussi, pour la photo
sélectionnée : à côté de chaque visage trouvé, tapez le nom et appuyez sur
Entrée. Les noms déjà utilisés sont proposés pendant que vous tapez ; un nom
vide le retire. Quand *rangée* pense connaître le visage, il pose la question.

Ce que vous dites sert tout de suite :

- Chaque visage nommé ou confirmé aide *rangée* à connaître cette personne. À
  partir de cinq visages, il demande aux autres de ressembler aux siens autant
  que les siens se ressemblent entre eux.
- Un visage refusé éloigne aussi les visages qui lui ressemblent plus qu’à
  cette personne.

Limites : deux personnes qui se ressemblent peuvent être mises dans un même
groupe ; un visage lointain, caché ou vu de dos n’est pas trouvé ; une photo
déplacée dans un autre album y est examinée à nouveau, et les noms de ses
visages sont perdus.

## Les lieux et la carte

- Quand une photo dit où elle a été prise, *rangée* la range sous son pays et sa
  ville. Il les trouve tout seul, parmi les 160 000 villes fournies avec lui :
  rien n’est envoyé, et aucune connexion n’est nécessaire.
- Une carte simple est aussi fournie avec *rangée* : pays, grandes villes,
  grandes routes et rivières, dans votre langue. Personne n’apprend quels lieux
  vous regardez.
- Pour voir plus de villes et de routes, appuyez sur **Télécharger la carte
  détaillée**, sous **Lieux** dans les paramètres. Elle pèse environ 65 Mo, puis
  fonctionne aussi sans internet. Beaucoup d’appareils photo n’écrivent pas où
  une photo a été prise : si c’est le cas du vôtre, vous n’en avez pas besoin.
  **Supprimer la carte détaillée** vous ramène à la carte simple.
- Pour voir les rues, et nommer le quartier ou le village, activez **Utiliser la
  carte et les noms de lieux en ligne** dans les paramètres. La carte vient
  alors d’OpenStreetMap, et un service de noms de lieux nomme les lieux. Les
  lieux qui ont déjà un nom le gardent.
- La **Carte** montre les photos là où elles ont été prises. Les photos
  proches les unes des autres partagent un cercle qui indique combien elles
  sont ; un clic ouvre le lieu.
- Une photo **sans position** prend, à l’import, la position de la photo la
  plus proche dans le temps (une heure au plus par défaut), et est marquée
  comme l’ayant empruntée.
  Pourquoi : beaucoup d’appareils photo reçoivent leur position de votre
  téléphone, en Bluetooth. Cette connexion se coupe parfois un moment :
  quelques photos n’ont alors pas de position, alors que celles prises juste
  avant et juste après ont la bonne. L’emprunt comble ces trous.
- Les photos déjà dans la photothèque qui pourraient en emprunter une sont
  listées sous **Peuvent emprunter** : acceptez pour toutes ou une par une,
  refusez, ou donnez la position en tapant des coordonnées ou un nom de lieu.
- Les positions sont écrites dans les fichiers propres à *rangée*, jamais dans
  les photos.

## Appareils

À l’import, *rangée* conserve ce que chaque photo dit de l’appareil, de
l’objectif, de la focale, de l’ouverture, du temps de pose, de l’ISO et du
flash. Le panneau de gauche a une section Appareils : chaque appareil avec ses
photos, ce qui permet de distinguer les photos d’un téléphone de celles d’un
appareil photo. Sous chaque appareil viennent ses objectifs. Les albums
importés avant que cela soit conservé sont lus une fois, à l’ouverture de leur
photothèque.

## Rechercher

Tapez dans le champ d’emplacement. Plusieurs termes resserrent le résultat :
une photo doit correspondre à tous.

- `stars:4` (exactement 4), `stars:4+` (4 ou plus), `stars:0` (aucune).
- `label:red`, ou `yellow`, `green`, `blue`, `purple`, `none`.
- `person:Lou`, ou `person:"Sarah B."`.
- `camera:x-t4`, `camera:none`, `lens:23mm`, `lens:none`.
- `iso:400`, `iso:3200+`, `iso:100-400`.
- `focal:23-35`, `aperture:2.8`, `exposure:1/250`, `flash:yes`.
- `date:2024`, `date:2024-07`, `date:2024-07-14`, ou de l’une à l’autre :
  `date:2023-2024`, `date:2024-06..2024-08`.
- `place:Paris` : le pays, la ville ou le quartier, ou une partie de son
  nom.
- `text:miyako` : seulement ce qui est écrit sur la photo elle-même. Les
  majuscules et les accents ne comptent pas. Un mot de 6 lettres ou plus
  peut avoir une lettre mal lue, et à partir de 9 lettres deux. Les
  guillemets gardent plusieurs mots ensemble : `text:"mon cher Watson"`.
- `kind:video` pour les vidéos seulement, `kind:photo` pour tout le reste.
- Les mots simples trouvent les photos qui ont ce mot comme mot-clé, ou dans
  leur titre, leur légende, le nom de quelqu’un qu’elles montrent ou le
  texte écrit dessus. Les guillemets gardent plusieurs mots ensemble. Un
  mot-clé se trouve dans votre langue et en anglais.

Les majuscules et les accents ne comptent pas : `heloise` trouve les photos
d’Héloïse, et `foret` celles d’une forêt. Si une Zoe et une Zoé sont toutes
deux nommées, `person:` les distingue.

Une recherche est une page comme une autre : elle peut être ajoutée aux
favoris.

### Taper une phrase

Quand les LLM sont activés, la barre d’adresse lit aussi des phrases :
quatre mots ou plus, ou une question qui finit par un point d’interrogation.
**Demander à l’IA** vient alors en premier dans la liste, et Entrée le
choisit. Un interrupteur dans les paramètres, sous IA, désactive cela.

« photos d’Amélie à Paris en 2024 » devient la recherche `person:Amélie
date:2024 place:Paris`. La barre d’adresse la montre : vous voyez ce qui a
été compris et pouvez le corriger. Les mots qu’aucune photo n’a sont laissés
de côté, et la barre du bas les nomme.

« comment créer une sauvegarde ? » reçoit une courte réponse, écrite d’après
cette documentation, avec un bouton qui ouvre la bonne page de *rangée* et un
autre qui ouvre la documentation au bon endroit. Le modèle fait des
erreurs : dans le doute, lisez la documentation.

C’est le modèle des publications qui lit la phrase. Il tourne sur votre
ordinateur, comme toute l’IA de *rangée*.

## Autres logiciels

### Ouvrir une photo ailleurs

Les paramètres choisissent ce que fait un double clic, et quel programme
installé développe un fichier brut, retouche une photo, ou l’affiche.

### Fichiers XMP

Ce que vous dites d’une photo (étoiles, étiquette de couleur, titre, légende,
mots-clés, noms des personnes) est conservé dans un fichier XMP standard à
côté d’elle, que d’autres logiciels lisent. Quand un autre programme tient son
propre fichier XMP pour une photo, le panneau de droite montre ce qu’il dit,
et un paramètre décide de ce que *rangée* en fait : compléter ce que la photo
n’a pas, laisser le fichier le plus récent l’emporter, ou afficher seulement.
*rangée* n’écrit jamais dans le fichier de l’autre programme.

### Copies retouchées

Une copie exportée par un autre programme est regroupée avec sa photo quand
elle se trouve dans `exported/` ou `darktable_exported/` à l’intérieur du
dossier de la photo et qu’elle porte le nom de la photo. La visionneuse montre
d’abord la copie retouchée ; la touche E passe à la version suivante, la photo
de l’appareil étant la dernière.

### Rendre avec darktable

Quand darktable conserve des retouches pour une photo et qu’aucune copie n’a
été exportée, la visionneuse a un bouton qui demande à darktable un JPEG en
taille réelle avec ces retouches. Votre darktable, ses réglages et ses
fichiers restent intacts.

## Scripts

Un script est un petit programme que vous écrivez, dans le langage Lua, pour
faire la même chose à beaucoup de photos. Il peut changer leurs cœurs, leur
étiquette, leur titre, leur légende, leurs mots-clés et leur album, et les
marquer pour la corbeille. Il ne supprime jamais de photo et ne modifie
jamais le fichier d’une photo.

![Ce qu’un script peut faire dans rangée, et comment](scripts.svg)

### Utiliser un script

**Paramètres**, **Scripts** donne la liste de vos scripts. Trois exemples y
sont pour commencer. **Nouveau script** en crée un, et **Modifier** l’ouvre :
voir [L’éditeur de scripts](#léditeur-de-scripts).

- Activez un script, puis sélectionnez des photos, faites un clic droit, et
  choisissez-le sous **Scripts**.
- **Touche** lui donne une touche : F7, F9 ou F12, seule ou avec Maj ou
  Ctrl.
- **Après chaque import** le lance sur les photos qui viennent d’être
  importées.

*rangée* montre d’abord la liste de ce qui changerait. Rien n’est écrit tant
que vous n’avez pas choisi **Modifier les photos**. **Annuler**, dans la
barre du bas, remet tout comme avant, jusqu’à ce que vous changiez autre
chose.

Un script trop long peut être arrêté dans le panneau Tâches. Ses erreurs
vont dans le Journal et à la cloche.

### Écrire un script

Un script est lancé une fois pour chaque photo, qui s’appelle `image` :

```lua
if image.rating == 5 then
    image.green = true
    image:attach_tag("best")
end
```

Les noms sont ceux de darktable partout où darktable a la même chose. Un
script fait pour darktable ne marche pas ici tel quel.

La [référence Lua](lua-reference.md) explique chaque mot qu’un script peut
utiliser, avec un exemple. Dans l’application, elle est à côté de ce manuel,
en haut de la fenêtre.

- À lire et à écrire : `image.rating`, `image.title`, `image.description`
  (la légende), et les étiquettes `image.red`, `image.yellow`,
  `image.green`, `image.blue`, `image.purple`.
- À lire seulement : `image.filename`, `image.album`, `image.people`,
  `image.country`, `image.city`, `image.latitude`, `image.longitude`,
  `image.exif_datetime_taken`, `image.exif_model`, `image.exif_lens`,
  `image.marked`.
- Mots-clés : `image:attach_tag("…")`, `image:detach_tag("…")`,
  `image:has_tag("…")`, `image:get_tags()`.
- Album et corbeille : `image:move_to("…")`, `image:mark()`,
  `image:unmark()`.
- Une question au LLM : `image:ask("…", {"…", "…"})`.
- `print("…")` écrit une ligne dans le Journal.

### L’éditeur de scripts

**Nouveau script** et **Modifier** ouvrent le script dans une fenêtre à part.

- D’un côté, tout ce qu’un script peut utiliser est présenté en arbre : la
  photo, ses mots-clés, son album, et le langage Lua. Un clic sur un mot
  l’explique, avec un exemple. Un double clic l’écrit dans le script.
- **Essayer** donne la liste de ce que le script changerait aux photos
  sélectionnées dans *rangée*. Rien n’est écrit, et aucun autre programme n’est
  lancé. Une erreur est montrée avec sa ligne.
- **Enregistrer** garde le script. Aucune photo ne change.
- **Annuler l’action**, **Rétablir** et une recherche sont là aussi. **Ouvrir
  dans un autre éditeur** ouvre le script dans l’éditeur de texte de votre
  ordinateur.

Un LLM peut aider, si vous l’avez [activé](#choisir-ce-que-fait-lia) :

- **Demander** : dites avec vos mots ce que le script doit faire, ou ce qu’il
  faut y changer.
- **Corriger** : il corrige l’erreur du dernier essai.
- **Expliquer** : il dit en mots simples ce que fait le script.

Vous voyez ce qu’il changerait dans le script, puis vous appuyez sur
**Accepter** ou **Refuser**. Il ne lance et n’enregistre jamais de script, et
il ne voit jamais vos photos. Il fait des erreurs : après avoir accepté,
essayez le script. Un modèle plus grand écrit souvent de meilleurs scripts :
choisissez-le sous **Paramètres**, **IA**, **Modèle pour les scripts**.

### Interroger le LLM sur une photo

Un script peut poser une question sur une photo, et se servir de la
réponse :

```lua
if image:ask("Is there a dog?", {"yes", "no"}) == "yes" then
    image:attach_tag("dog")
end
image.description = image:ask("Describe this photo in one sentence.") or image.description
```

- **Avec une liste de réponses**, la réponse est toujours l’une de la liste.
  Donnez des réponses dont une seule peut être vraie : pour une maison dans
  un champ, « bâtiment » et « paysage » le sont toutes les deux.
- **Sans liste**, la réponse est un texte, dans la langue de la question.
- **Pour une vidéo**, la réponse est `nil`, c’est-à-dire rien : il n’y a pas
  d’image à montrer. Dans l’exemple, `or image.description` garde alors la
  légende telle quelle.

Le LLM doit être [activé](#choisir-ce-que-fait-lia). Avec **Activer les LLM,
mais pas pour écrire des textes**, seules les questions avec une liste
obtiennent une réponse.

C’est le modèle qui regarde les photos qui répond. Il reçoit une petite
copie de la photo. Chaque question prend quelques secondes : pour 1 000
photos, une demi-heure ou plus. Vous pouvez arrêter le script à tout moment
dans le panneau Tâches. Si Ollama ne répond plus, le script s’arrête, et
rien n’est écrit.

Un LLM fait des erreurs : lisez la liste des changements avant d’accepter.

### Lancer d’autres programmes

Un script peut demander de lancer un autre programme, une fois que vous avez
activé **Le laisser lancer d’autres programmes** pour ce script :

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

Le programme reçoit une copie de la photo, jamais la photo elle-même, et la
copie est supprimée ensuite. *rangée* ne peut ni empêcher ni annuler ce qu’un
programme fait ailleurs sur l’ordinateur : ne le permettez qu’à un script de
confiance. Dans le Flatpak, un script ne trouve que les programmes qui sont
à l’intérieur.

### Depuis un terminal

Un script peut aussi être lancé sans la fenêtre :

```
rangee --run green-label --on "date:2026 stars:5"
```

On désigne un script par son fichier ou par son nom. Après `--on` vient une
recherche, comme dans [Rechercher](#rechercher). `--library FOLDER` prend une
autre photothèque que la photothèque d’importation. Les changements sont
listés, et une question est posée avant de faire quoi que ce soit. *rangée*
doit être fermé, et ces changements ne peuvent pas être annulés dans *rangée*.

## Laisser entrer un assistant IA

Un assistant IA est un programme à vous, avec lequel vous discutez. Il peut
regarder dans *rangée* pour vous répondre : « montre-moi mes meilleures photos
de l’été dernier ». Il doit connaître MCP, le langage commun entre les
assistants et les autres programmes.

**MCP est désactivé par défaut.** Vous devez d’abord l’activer, dans
**Paramètres**, **IA** : d’ici là, aucun assistant ne voit rien.

[Outils d’IA pour *rangée*](ai.md#mettre-en-place-mcp) explique comment activer
MCP, ce que l’assistant peut voir et changer, que lui demander, et comment en
utiliser un qui reste sur votre ordinateur.

## Partager sur Immich

*rangée* peut envoyer des photos à un serveur [Immich](https://immich.app/) qui
vous appartient. Rien n’est envoyé sans que vous appuyiez sur Partager et que
vous confirmiez.

Le partage est à part du stockage. Un lieu où des photos sont partagées garde
des copies à montrer : ce n’est ni l’une de vos photothèques ni une sauvegarde,
et *rangée* n’y reprend jamais vos photos.

### La mise en place

Dans les paramètres, sous Comptes, appuyez sur **Ajouter un compte** et
choisissez Immich. Donnez l’adresse du serveur et une clé créée dans Immich,
dans les paramètres de votre compte. Donnez à la clé ces permissions et
aucune autre :

- `asset.upload` : demande au serveur quels fichiers il détient déjà, et
  envoie les autres.
- `album.read` : trouve l’album que vous avez nommé.
- `album.create` : crée cet album quand aucun ne porte ce nom.
- `albumAsset.create` : met dans l’album les photos envoyées.
- `stack.create` : empile le fichier brut sous son image.
- `asset.read`, `asset.view`, `asset.statistics` : facultatives, pour que la
  page d’accueil montre les dernières photos du serveur et les compte.

*rangée* demande au serveur s’il accepte la clé, puis la met dans le trousseau
de l’ordinateur, jamais dans la photothèque des photos.

Vous pouvez ajouter plusieurs comptes, sur plusieurs serveurs ou sur le même.
Deux comptes du même serveur doivent avoir des noms différents, et *rangée* ne
peut pas savoir lequel des deux a reçu une photo. La page d’accueil a une
carte pour chaque compte. Ce qui est proposé quand vous partagez se règle
sous Partage, à **Immich**.

### Partager des photos

Sélectionnez des photos, appuyez sur **Partager** et choisissez le compte
sous Immich. Ou faites de même depuis **Partager** dans le menu d’un album.
Sans photo sélectionnée, le partage sur Immich prend toutes les photos
affichées. La fenêtre liste les albums d’Immich, le dernier créé en premier :
choisissez-en un, tapez le nom d’un nouveau, ou « Aucun album » pour la
chronologie seule. Elle demande aussi s’il faut envoyer les fichiers bruts :
les paramètres, sous Partage, disent si cette case est cochée au départ. Avec
chaque fichier part ce que vous avez dit de la photo : la légende, les
étoiles, les mots-clés et les noms des personnes.

Les photos marquées pour la corbeille, ou qui y sont, ne sont jamais
partagées.

Un fichier que le serveur détient déjà n’est pas envoyé à nouveau. Avec un
filigrane, chaque partage envoie de nouvelles copies. Si vous avez retouché une
photo depuis son partage, la nouvelle version est empilée sur l’ancienne, et
rien n’est supprimé sur le serveur. Une photo partagée porte un « ↑ », et le
panneau de droite donne un lien vers elle sur le serveur. Chaque lien est
gardé. Une photo partagée à plusieurs endroits, ou plusieurs fois au même, les
montre tous dans le panneau de droite, le plus récent en premier.

Limites : les vidéos ne sont pas envoyées ; la légende, les étoiles, les
mots-clés et les noms que vous changez après l’envoi d’une photo ne sont pas
envoyés à nouveau ; une photo retirée d’un côté n’est pas retirée de
l’autre.

## Partager sur Pixelfed

*rangée* peut partager quelques photos dans une publication sur
[Pixelfed](https://pixelfed.org/), où chacun suit les photos des autres. Ni
photo ni texte n’est envoyé tant que vous n’avez pas appuyé sur Partager et
confirmé. Seul le nom de la ville part à l’ouverture de la fenêtre, pour le
chercher sur votre serveur.

### Connecter votre compte

Dans les paramètres, sous Comptes, appuyez sur **Ajouter un compte** et
choisissez Pixelfed. Tapez l’adresse de votre serveur Pixelfed, comme
`https://pixelfed.social`, et appuyez sur **Connecter**. Votre navigateur
s’ouvre sur ce serveur. Acceptez : *rangée* se connecte alors tout seul. *rangée*
ne voit jamais votre mot de passe. La clé que donne le serveur est gardée
dans le trousseau de l’ordinateur. **Retirer**, sous Comptes, l’en retire.

Vous pouvez ajouter plusieurs comptes. Pour un second sur le même serveur,
déconnectez-vous d’abord du premier dans votre navigateur : sinon, le serveur
redonne le même compte, et *rangée* le dit.

### Partager des photos dans une publication

Sélectionnez des photos, puis appuyez sur **Partager** et choisissez le
compte sous Pixelfed. Une fenêtre demande :

- Le texte. Un modèle en écrit un court à partir des légendes des photos et
  du nom de leur album. Sans modèle, ce sont leurs titres et leurs légendes.
  Vos mots-clés suivent en hashtags : décochez ceux dont vous ne voulez pas.
- Une description de chaque photo, pour les personnes aveugles. Elle
  commence par la légende. Les flèches changent l’ordre des photos.
- Ce qui a pris chaque photo : appareil, objectif, focale, ouverture,
  vitesse, ISO, exposition, flash et logiciel de retouche. C’est rempli
  d’après le fichier. Changez ou videz ce que vous voulez, ou décochez
  **Dire l’appareil et ses réglages**.
- Le lieu. Quand les photos disent où elles ont été prises, et que *rangée*
  connaît le nom de la ville, il est cherché sur votre serveur et rempli.
  Choisissez **Aucun lieu** pour ne rien dire.
- Qui peut voir la publication : tout le monde, toute personne ayant le
  lien, ou vos abonnés seulement. Une publication pour toute personne ayant
  le lien n’est pas privée : elle se voit sans compte.
- Si la publication reste seulement sur votre serveur, sa langue, qui peut
  la citer, si elle est sensible, et si les commentaires sont autorisés ou
  protégés. Les commentaires protégés ne sont montrés qu’une fois acceptés
  par vous.

Le modèle écrit le texte à l’ouverture de la fenêtre. La **flèche dans le
sens des aiguilles d’une montre** lui en fait écrire un autre, autant de
fois que vous voulez. La **flèche en sens inverse** revient au texte
d’avant, sans limite. Ensuite, la flèche dans le sens des aiguilles d’une
montre repasse d’abord par les textes déjà écrits, et n’en demande un
nouveau qu’après le dernier. Le **carré** arrête l’attente et laisse les
textes tels quels. Relisez et corrigez ce qu’un modèle a écrit avant de
partager.

Les paramètres, sous Partage, ont une **Langue de vos publications**. Si ce
n’est pas celle de vos légendes, le modèle traduit aussi les descriptions.
Choisissez une autre langue dans la fenêtre et les textes y sont réécrits.
Si le modèle ne répond pas, les textes restent tels quels et la fenêtre dit
pourquoi. Vos photos gardent leurs légendes.

Le serveur reçoit une copie JPEG de chaque photo, réduite quand elle est
trop lourde pour lui. La copie elle-même ne dit ni où, ni quand, ni qui, ni
quel appareil : seul ce que vous voyez dans la fenêtre est envoyé, et votre
nom si vous le demandez. Un serveur plus ancien n’a pas tous ces choix : ils
sont grisés. Vos fichiers ne sont pas modifiés.

Chaque serveur dit combien de photos et de caractères il accepte par
publication : la fenêtre vous le dit avant tout envoi. Une publication est
faite avec toutes ses photos ou pas du tout.

Une photo partagée porte un « ↑ », et le panneau de droite mène à la
publication. Chaque lien est gardé. Une photo partagée à plusieurs endroits,
ou plusieurs fois au même, les montre tous dans le panneau de droite, le
plus récent en premier.

Limites : les vidéos ne sont pas envoyées ; *rangée* ne modifie ni ne supprime
une publication. Cela n’a été essayé pour l’instant que sur un seul vrai
serveur Pixelfed.

## Partager un album en page web

*rangée* peut faire une page web d’un album, ou de photos que vous choisissez,
et vous donner un lien à envoyer. Toute personne qui l’ouvre voit les photos
dans un navigateur, sans compte ni application.

- **Toute personne qui a le lien voit les photos.** Il n’y a pas de mot de
  passe. Le lien ne peut pas être deviné, sauf si vous enlevez ses lettres
  au hasard. Mais toute personne qui l’a peut le transmettre, et enregistrer
  les photos.
- **Ces photos ne sont pas chiffrées**, contrairement à la sauvegarde :
  l’entreprise qui les garde pourrait les regarder.
- **Le lien marche jusqu’à ce que vous l’arrêtiez.** L’arrêter supprime les
  copies que *rangée* a mises en ligne, pas celles que d’autres ont
  enregistrées.

### Choisir où vont les albums partagés

Il n’y a rien à choisir à l’avance. **Partager** liste tous les endroits où vous
pouvez partager, sous Page web, Immich, Pixelfed et Wikimedia Commons : vous en
choisissez un à chaque fois. Tous vos comptes S3, SFTP, FTPS et FTP peuvent
contenir des albums partagés, y compris celui de votre sauvegarde. Vous les
ajoutez sous Comptes.

- **Votre S3** : les liens commencent par l’adresse que donne l’entreprise. Le
  mieux est un conteneur réservé aux albums partagés, avec Versioning
  désactivé : ce que vous cessez de partager est alors vraiment supprimé. Une
  sauvegarde a besoin de Versioning activé : dans le même conteneur, ce que vous
  cessez de partager ne peut plus être vu, mais il est gardé et vous continuez
  de le payer. Chez OVH, laissez l’utilisateur de vos clés administrer le
  conteneur : sans cela, personne ne peut ouvrir les photos. Le nom du conteneur
  se voit dans les liens : choisissez-en un qui ne dit rien de privé.
- **SFTP, FTPS et FTP** : les liens commencent par l’adresse web du compte.
  Pour la changer, modifiez le compte.

Pour essayer un compte sur un serveur, modifiez-le et appuyez sur
**Tester** : *rangée* envoie une toute petite page, la regarde comme n’importe
qui le ferait, puis l’enlève. Un serveur ne dit pas ce que permet votre
abonnement : écrivez-le sous **Place que permet votre abonnement**, par
exemple 100 Mo. *rangée* en retire ce qu’il y a mis lui-même, dit ce qui reste,
et prévient avant une sauvegarde ou un album partagé qui ne tiendrait pas. Il
ne compte pas les autres fichiers de votre site.

### Partager un album ou des photos

Dans le menu d’un album, ouvrez **Partager** et choisissez le compte sous
Page web. Ou sélectionnez des photos et faites de même avec le bouton
**Partager** : si aucune photo n’est sélectionnée, toutes les photos
affichées sont prises. Une fenêtre demande :

- Le titre de la page, et une ligne de texte si vous voulez.
- L’adresse de la page : les mots dont le lien est fait. **Ajouter des
  lettres au hasard** met dix lettres à la suite, et est coché au départ.
  Sans ces lettres, n’importe qui peut deviner le lien et voir les photos.
- Ce que montre la page : les dates, les titres et légendes, et les lieux.
  Tout est coché au départ. Les lieux peuvent montrer où vous habitez :
  décochez-les si vous préférez.
- **Ajouter une carte**, pour que l’on voie d’un coup d’œil où vous étiez. Elle
  vient après les photos, avec une épingle par ville, et le nom des villes
  dessous. Ce n’est pas coché au départ. Si la case est grise, aucune photo ne
  dit où elle a été prise, ou aucune ville n’est proche. La fenêtre montre la
  carte avant que vous la partagiez.
- Si la page a des boutons pour télécharger une photo, ou toutes dans un
  fichier ZIP. Ce fichier est fait par le navigateur de la personne : il ne
  prend pas de place sur le site. Ce n’est pas coché au départ.
- La licence, le texte, le filigrane, la taille maximale et la qualité du
  JPEG : voir [Licence, texte et filigrane sur les photos
  partagées](#licence-texte-et-filigrane-sur-les-photos-partagées). La licence
  est aussi montrée en bas de la page.

La fenêtre dit combien pèsent les copies, et combien de place il reste quand
vous avez écrit ce que permet votre abonnement, avant que vous appuyiez sur
**Partager**. *rangée* les envoie ensuite, et montre le lien, avec un bouton
pour le copier et un autre pour l’ouvrir. Seules des copies JPEG sont
envoyées. Les fichiers ne disent ni où ni quand ils ont été pris, ni avec
quel appareil : seule la page le dit, si vous le demandez.

Sur la page, on peut ouvrir une photo en grand et lancer un diaporama. Le
titre, la légende, la date et le lieu d’une photo sont cachés au départ : le
bouton **i**, sur la photo en grand, les montre, au survol ou d’un clic. La
page est dans la langue de la personne qui la regarde si c’est l’une des six
de *rangée*, en anglais sinon. Elle ne charge rien d’autres sites et ne compte
pas ses visites. Elle demande aux moteurs de recherche de ne pas la
référencer. En bas, un lien mène au site de *rangée*.

La page ne dit jamais le lieu exact d’une photo : seulement le nom de la ville,
ou du pays si aucune ville n’est proche. Les épingles de la carte sont au
centre des villes. *rangée* dessine la carte lui-même, comme une image gardée à
côté des photos : rien ne vient d’un autre site. Un clic sur la carte, ou sur le
nom d’une ville, ouvre OpenStreetMap. Dans les paramètres, sous **Lieux**, vous
pouvez télécharger une carte détaillée : l’image montre alors plus de routes et
de villes.

Limites : les vidéos et les fichiers bruts ne sont pas envoyés. Les photos
marquées pour la corbeille, ou dedans, ne sont jamais partagées.

### Mettre à jour un album, et arrêter

Vous retrouvez vos albums partagés à trois endroits :

- Sur la page d’accueil, chaque compte qui contient des albums partagés a une
  carte, avec quatre de ses photos. Un clic dessus donne la liste de tous les
  albums qui y sont partagés, quelle que soit la photothèque qui contient leurs
  photos.
- Le panneau de droite d’un album dit où il est partagé, même quand sa
  photothèque est absente.
- Les paramètres, sous Partage, à **Page web**, donnent la liste des albums
  partagés depuis les photothèques ouvertes.

Un autre ordinateur connaît ces albums une fois qu’il a lu une photothèque où
ils sont notés. Il y a trois boutons :

- **Modifier…** change le titre, le texte, l’adresse et ce que la page montre,
  ou retire des photos. La photothèque des photos n’est pas nécessaire. Après
  un changement d’adresse, l’ancien lien ne montre plus rien, sauf si vous
  cochez **Envoyer l’ancien lien vers le nouveau**.
- **Mettre à jour…** envoie ce qui a changé depuis, comme de nouvelles photos,
  et permet de changer la licence, le texte, le filigrane et la taille. Il faut
  la photothèque des photos. Le lien reste le même. Rien ne se met à jour tout
  seul.
- **Cesser de partager…** supprime la page et les copies en ligne. Le lien
  ne montre alors plus rien.

Pour les trois, *rangée* doit pouvoir joindre le compte où est l’album. Si vous
avez perdu vos clés ou votre mot de passe, supprimez vous-même les photos
là-bas, sur le site de l’entreprise.

## Licence, texte et filigrane sur les photos partagées

Les photos que vous partagez sur Immich, sur Pixelfed ou en page web peuvent
dire qui les a prises, ce que les autres ont le droit d’en faire, et où chaque
copie a été partagée. Les paramètres, sous Partage, ont ces choix pour chaque
endroit. La licence, le texte et le filigrane sont désactivés au départ. Les
photos gardent leur taille, sauf dans les albums partagés en page web : 2048
pixels. La fenêtre de partage les reprend, vous laisse les changer pour cette
fois, et montre la photo telle qu’elle sera partagée. Les photos de votre
photothèque ne sont jamais marquées.

- **Licence** : tous droits réservés, CC0, ou l’une des six licences Creative
  Commons, avec le nom de l’auteur. Elle est écrite dans les fichiers JPEG
  envoyés et, sur Pixelfed, à la fin du texte aussi. Les sites retirent
  souvent ce qui est écrit dans les fichiers. Vous ne pouvez pas retirer une
  licence aux copies déjà partagées.
- **Texte sur la photo** : ce que vous tapez, comme « Pour Anna »,
  « Brouillon » ou votre nom. Laissez vide pour ne rien écrire. Toutes les
  photos partagées ensemble reçoivent le même texte.
- **Position, police, taille, couleur et opacité** du texte. Il y a six
  positions, en haut ou en bas. La police est une de celles de votre
  ordinateur. La taille est la largeur du texte, en pour cent de la largeur de
  la photo. La couleur est automatique au départ : claire sur une photo sombre,
  sombre sur une photo claire. La photo de la fenêtre de partage montre chaque
  changement.
- **Filigrane invisible** : personne ne le voit, et il indique où une copie a
  été partagée. Il est encore là dans la plupart des copies réduites, coupées
  ou prises en capture d’écran. Chaque photo en reçoit un nouveau à chaque
  partage.
- **Taille maximale** : le nombre maximal de pixels du plus grand côté.
  Choisissez dans la liste, ou **Autre** pour taper le vôtre. Une photo plus
  petite n’est jamais agrandie.
- **Qualité du JPEG**, en pour cent : une qualité plus basse pèse moins et
  montre plus de défauts. Au départ, elle est de 95 sur Immich, de 90 sur
  Pixelfed et de 88 pour une page web. Sur Immich, elle ne compte que quand des
  copies sont envoyées à la place de vos fichiers. Après un changement, la
  prochaine mise à jour d’un album partagé renvoie toutes ses photos.

Le nom qui accompagne la licence est celui que votre appareil ou une autre
application a écrit dans chaque photo. Une photo qui n’en contient aucun reçoit
le nom tapé dans les paramètres, ou dans la fenêtre de partage. Quand des
photos partagées ensemble ont plusieurs auteurs, la page web ou le texte de la
publication les nomme tous. Sur Wikimedia Commons, vous tapez l’auteur
vous-même.

Avec un texte, un filigrane ou une taille réduite, Immich reçoit des copies
JPEG à la place de vos fichiers, sans les fichiers bruts. Avec un filigrane,
une photo partagée à nouveau est envoyée à nouveau, comme une nouvelle copie.
Dans un album partagé en page web, chaque photo garde son filigrane.

### Vérifier un filigrane

Vous trouvez une de vos photos sur un site et vous vous demandez d’où elle a
été prise. Cliquez sur **Partager**, puis sur **Vérifier un filigrane…**.

Donnez l’image à *rangée*, ou une capture d’écran :

- déposez-la dans la fenêtre ;
- ou copiez-la ailleurs, puis cliquez sur **Coller** ;
- ou enregistrez-la, puis cliquez sur **Choisir une image…**.

*rangée* montre de quelle photo il s’agit, où vous avez partagé cette copie, et
quand. Tout se passe sur votre ordinateur.

Limites : seules les photos partagées depuis les photothèques ouvertes sont
comparées. Une copie sans filigrane est reconnue aussi, mais *rangée* ne peut
alors donner que tous les endroits où vous avez partagé la photo. Un très petit
morceau de photo, ou une copie très modifiée, peut ne pas être reconnu.

## Vérifier, et la santé des disques

### Vérifier

**Vérifier les photothèques**, sur la page d’accueil, relit chaque fichier et
le compare à la somme de contrôle enregistrée à l’import. Choisissez toutes les
photothèques ouvertes, l’une d’elles, ou un album. Les fichiers endommagés,
absents et inconnus sont listés dans le Journal. Une photothèque entière prend
des heures ; un contrôle peut être arrêté et repris.

### Santé de votre disque

À l’ouverture d’une photothèque, puis toutes les heures, *rangée* lit ce que
son disque dit de lui-même et le montre sur la carte de la photothèque. Il
avertit quand le disque dit qu’il est en train de lâcher, quand il a plus de
zones endommagées qu’avant, ou quand son dernier autotest a trouvé un défaut,
et à nouveau avant un import dans cette photothèque.

### Rapports de santé

**Rapports de santé…**, sous **Plus** sur la carte d’une photothèque, ouvre ses
rapports et en fait un nouveau. Pour une photothèque, c’est le rapport complet
du disque (le système demande le mot de passe administrateur). Une carte
mémoire ne donne aucune donnée de santé, elle est donc lue à la place : tous
ses fichiers, ou la carte entière. Le rapport indique ce qui n’a pas pu être lu
et la vitesse de lecture. Rien n’est écrit sur la carte.

### Test de vitesse

**Test de vitesse**, sous **Plus** sur la carte d’une photothèque ou d’une
carte mémoire, mesure sa vitesse. Chaque résultat est gardé avec les rapports
de santé, et dit combien de temps prendraient 64 Go de photos. Quand la vitesse
a baissé de moitié depuis le premier test, le rapport le dit : le disque ou la
carte s’use peut-être.

- **Une photothèque** : *rangée* écrit un fichier temporaire de 1 Go au plus,
  le relit et le supprime, en 30 secondes au plus. Vos photos ne sont pas
  touchées. Il faut 5 Go de place libre. Sur un NAS, le réseau compte aussi.
- **Une carte mémoire** : *rangée* lit seulement des photos, pendant 15
  secondes au plus. Le lecteur de la carte compte aussi : comparez des tests
  faits avec le même.
- **Écrire sur une carte mémoire** : **Tester aussi l’écriture…**, dans les
  rapports de santé de la carte, pose d’abord une question, puis écrit un
  fichier temporaire et le supprime. Ne le faites pas si vous avez supprimé
  des photos par erreur et espérez encore les récupérer. Le bouton est gris
  quand la carte est verrouillée ou trop pleine.

Certaines cartes n’ont pas de numéro qui permette de les reconnaître. Leurs
rapports sont rangés avec ceux d’autres cartes du même genre et de la même
taille.

## Comment les photos sont rangées dans la photothèque

![Comment une photothèque est organisée](drive.svg)

Les photos sont rangées selon la date à laquelle elles ont été prises :

- Sans album : `2026/2026-06/2026-06-22/`
- Album pris en un jour : `2026/2026-06 Concert Paris/`
- Album sur plusieurs jours d’un même mois :
  `2026/2026-06 Concert Paris/2026-06-22/`
- Album sur plusieurs mois d’une même année :
  `2026/Concert Paris/2026-06/2026-06-22/`
- Album sur plusieurs années : `Concert Paris/2026/2026-06/2026-06-22/`

Un nom, c’est un seul album sur l’ensemble de vos photothèques. Un album qui
gagne un jour, un mois ou une année change de dossier de lui-même. Les noms de
fichiers de l’appareil sont conservés.

Dans chaque dossier, les fichiers bruts vont dans un sous-dossier `raw/`, pour
que le dossier lui-même montre les JPEG quand on le parcourt sans *rangée* :

```
2026/2026-06 Concert Paris/
    DSCF1234.JPG
    DSCF1234.xmp
    raw/
        DSCF1234.RAF
    .rangee/
        SHA256SUMS
```

### Sans *rangée*

Chaque dossier de photos porte un dossier caché `.rangee` avec sa propre base
de données et un fichier `SHA256SUMS`. Un dossier peut être contrôlé sans
aucun autre outil :

```
cd "2026/2026-06 Concert Paris/.rangee"
sha256sum -c SHA256SUMS
```

Chaque dossier se lit avec des outils courants. Toutes les commandes
ci-dessous se lancent depuis le dossier de photos ; aucune n’écrit quoi que
ce soit.

Lister les fichiers avec leur taille, leur somme de contrôle et la date de
leur import. La base est un fichier SQLite :

```
sqlite3 -readonly .rangee/folder.db "SELECT name, size, sha256, imported_at FROM files ORDER BY name"
```

Lister les photos par date de prise de vue, avec le lieu :

```
sqlite3 -readonly .rangee/folder.db "SELECT stem, taken_at, latitude, longitude FROM photos ORDER BY taken_at"
```

Étoiles, étiquette de couleur, titre et légende des photos de quatre étoiles
ou plus, puis les mots-clés de chaque photo :

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, a.stars, a.label, a.title, a.caption FROM annotations a JOIN photos p ON p.id = a.photo_id WHERE a.stars >= 4"
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, group_concat(k.word, ', ') FROM keywords k JOIN photos p ON p.id = k.photo_id GROUP BY p.stem"
```

Appareil, objectif et réglages de chaque photo :

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, h.camera, h.lens, h.focal_length, h.aperture, h.exposure_time, h.iso FROM how_taken h JOIN photos p ON p.id = h.photo_id"
```

Qui est sur chaque photo, et ce qu’un modèle en a écrit :

```
sqlite3 -readonly .rangee/folder.db "SELECT DISTINCT p.stem, f.person FROM faces f JOIN photos p ON p.id = f.photo_id WHERE f.person <> ''"
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, d.title, d.caption, d.keywords FROM described d JOIN photos p ON p.id = d.photo_id"
```

Netteté et zones brûlées ou bouchées, la moins nette d’abord :

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, m.sharpness, m.blown, m.crushed FROM measures m JOIN photos p ON p.id = m.photo_id ORDER BY m.sharpness"
```

Où chaque photo a été partagée :

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, s.service, s.at, s.link FROM published s JOIN photos p ON p.id = s.photo_id"
```

Ce que contient la corbeille du dossier, et depuis quand. Les fichiers
eux-mêmes sont dans `.rangee/trash/` :

```
sqlite3 -readonly .rangee/folder.db "SELECT name, trashed_at FROM trashed ORDER BY name"
ls .rangee/trash
```

Écrire la petite image de chaque photo en fichiers JPEG dans `/tmp/small` :

```
mkdir -p /tmp/small
sqlite3 -readonly .rangee/thumbs.db "SELECT writefile('/tmp/small/' || stem || '.jpg', jpeg) FROM thumbs"
```

Ce qui est dit d’une photo est aussi dans son fichier XMP, que tout logiciel
lisant le XMP affiche. Avec ExifTool :

```
exiftool -Rating -Label -Title -Description -Subject -PersonInImage *.xmp
```

Ce que disent les photos elles-mêmes, pour tout un dossier :

```
exiftool -T -FileName -Model -LensModel -DateTimeOriginal .
```

Ne modifiez pas `folder.db` à la main pendant que *rangée* tourne. *rangée* y
note ce qu’il sait ; les photos et les fichiers XMP n’en dépendent jamais.

Le dossier `.rangee` à la racine de la photothèque contient un index de tous
les dossiers. Ce n’est qu’une copie : *rangée* le reconstruit à partir des
dossiers quand ils diffèrent.

## La vie privée et le réseau

*rangée* fonctionne sans réseau, à ces exceptions près :

- **La carte et les noms de lieux en ligne**, seulement si vous les activez. Les
  positions des photos, arrondies à un kilomètre environ, sont alors envoyées à
  un service de noms de lieux (OpenStreetMap Nominatim par défaut), qui répond
  par le nom de chaque lieu. Chaque lieu n’est demandé qu’une fois. Les images
  de la carte sont téléchargées depuis le serveur de tuiles d’OpenStreetMap, qui
  apprend ainsi quelles zones sont regardées.
- **Ce que vous téléchargez vous-même**, en appuyant sur son bouton : la carte
  détaillée et la musique, depuis le site de *rangée* ; Ollama et ses modèles,
  depuis Ollama. Chacun voit votre adresse internet. Rien n’est envoyé sur vos
  photos.
- **Les messages de *rangée*.** Une fois par jour, un fichier est lu sur le
  site de *rangée*, qui voit votre adresse internet. Rien n’est envoyé. Un
  interrupteur dans les paramètres arrête cela.
- **Le défi photo.** Une fois par jour, une page est lue sur Wikimedia
  Commons, qui voit votre adresse internet. Rien n’est envoyé. Un
  interrupteur dans les paramètres arrête cela.
- **Le partage**, quand vous le demandez.
- **La sauvegarde**, quand vous la demandez : tout est chiffré avant d’être
  envoyé.
- **Les coûts chez OVH**, seulement si vous avez ajouté un compte pour cela
  : une fois par jour, *rangée* demande à OVH ce que coûtent vos stockages.
  Rien n’est envoyé sur vos photos.
- **La description**, seulement si vous réglez l’adresse d’Ollama sur un autre
  ordinateur : les photos y sont alors envoyées, réduites.
- **Un assistant IA**, seulement si vous en laissez entrer un : ce qu’il
  voit va là où il tourne, souvent les ordinateurs d’une entreprise. Voir
  [Laisser entrer un assistant IA](#laisser-entrer-un-assistant-ia).

Les visages sont trouvés, et le texte est lu, par des modèles compilés dans
*rangée* : rien n’est envoyé nulle part et rien n’est téléchargé. Aucune photo
n’est jamais envoyée pour nommer un lieu ou dessiner une carte.

## Paramètres

- **Général** : thème clair ou sombre ; la couleur d’accentuation, celle du
  système ou l’une des neuf proposées ; si les boutons montrent une icône, du
  texte ou les deux (ceux de la barre du haut sont toujours des icônes, ceux de
  la barre du bas et les liens de la page d’accueil montrent toujours les
  deux) ; la langue (anglais, français, allemand, espagnol, italien,
  néerlandais), appliquée au prochain démarrage ; que faire de ce que d’autres
  logiciels ont écrit ; ce que fait un double clic et quels programmes ouvrent
  les photos ; comment une image copiée est faite ; combien de temps reste
  chaque photo d’un diaporama, et la musique à télécharger ; quelles
  photothèques ouvertes gardent tous les albums ; quels messages donne la
  cloche, ceux du site de *rangée* et le défi photo compris, et si le bureau les
  montre aussi ; et un bouton qui reconstruit l’index des photothèques ouvertes.
- **Importer** : si un import commence par conserver ou par supprimer les
  fichiers de la source ; des sons quand un import est terminé ou qu’une tâche
  rencontre un problème.
- **Comptes** : les endroits en ligne que *rangée* peut atteindre : votre S3,
  SFTP, FTPS, FTP, Immich, Pixelfed et Wikimedia Commons, avec leurs adresses,
  leurs clés et leurs mots de passe, ce qui utilise chacun d’eux et, pour la
  sauvegarde, sa phrase secrète, si tous les albums y vont par défaut et, sur
  votre S3, la sorte de stockage et son prix ; et un fichier pour les emporter
  tous sur un autre ordinateur.
- **Partage** : votre nom d’abord ; puis, sur la même page, tout ce qui se
  règle pour **Page web**, **Immich**, **Pixelfed** et **Wikimedia Commons** :
  la licence, le texte, le filigrane, la taille maximale et la qualité du JPEG
  des photos partagées. Page web a aussi la liste des albums partagés.
- **Lieux** : la carte détaillée à télécharger ; si la carte et les noms de
  lieux viennent d’internet, ce qui est désactivé au départ ; puis le service de
  noms de lieux, avec un bouton qui remet le service habituel ; si les photos
  sans position en empruntent une, et dans quelle limite de minutes.
- **Analyse** : quelles cases sont cochées au départ sur la page Importer ;
  à quel point les photos doivent se ressembler pour aller ensemble ; le
  tableau des objectifs anamorphiques.
- **Souvenirs** : si d’anciennes photos reviennent, de quelles sortes,
  comment un souvenir s’ouvre, et si la cloche les annonce ; si un modèle
  écrit leur petite ligne ; ce que vous avez caché.
- **Scripts** : vos scripts, et leur éditeur ; pour chacun, s’il est lancé
  après chaque import, sa touche, et s’il peut lancer d’autres programmes.
- **IA** : ce que l’IA peut faire ; l’adresse d’Ollama, ses trois modèles, la
  langue des légendes, la température, et ce qu’un assistant IA peut voir et
  proposer.

### Repartir de zéro

**Réinitialiser les paramètres…**, en bas de **Général**, **n’efface jamais vos
photos**. Vos photothèques, avec leurs albums, cœurs, mots-clés et noms, ne sont
pas touchées, ni votre sauvegarde en ligne, ni ce que vous avez partagé.

Cela efface ce que *rangée* garde sur votre ordinateur : vos paramètres, vos
messages, la liste de vos photothèques, vos sauvegardes avec leurs phrases
secrètes, et vos comptes avec leurs clés et leurs mots de passe.

**Exportez d’abord vos comptes**, avec **Exporter les comptes…** : la fenêtre
qui pose la question a un bouton pour cela. Le fichier contient vos comptes et
les phrases secrètes de vos sauvegardes, et vous pouvez l’importer ensuite. Sans
sa phrase secrète, plus personne ne peut ouvrir votre sauvegarde en ligne.

*rangée* pose la question deux fois, et la seconde fois il faut taper `RESET`.
Il se ferme ensuite, puis s’ouvre à nouveau comme au premier jour.

## Clavier

- Ctrl+L : champ d’emplacement.
- Alt+Gauche, Alt+Droite : précédent et suivant.
- Ctrl+I : le panneau de droite.
- Ctrl+M : les messages.
- F11 : la photo sur tout l’écran, et retour.
- Maj+F11 : faire défiler les photos de la page. Ensuite, Espace : pause, ou
  continuer. Gauche, Droite : photo précédente, suivante. 1, 2, 3 : photos,
  photos en mouvement, mosaïque. M : la musique, ou non. Échap : retour à la
  page.
- Ctrl+Maj+M : réunir les photos de la page en une mosaïque.
- 0 à 5 : étoiles. F1 à F5 : étiquette de couleur.
- Suppr ou Retour arrière : marquer pour la corbeille, ou retirer la marque.
- P : photos ou non. V : vidéos ou non. G : photos semblables ensemble ou
  séparées. Q : qualité en toile, en barres, ou non. F : le filtre. Maj+F :
  l’effacer.
- C : comparer. A : analyser. E : version suivante d’une photo retouchée.
- Ctrl+D : développer le fichier brut de la photo sélectionnée.
- F7, F9, F12 : les scripts à qui vous avez donné ces touches.
- Parmi les photos : Gauche, Droite : plus petit, plus grand. Haut, Bas :
  une ligne plus haut, plus bas. Page préc., Page suiv. : photo précédente,
  suivante.
- Une photo ouverte : Gauche, Droite : photo précédente et suivante.
- Échap : retour à la liste, ou tout désélectionner.
- Pendant une comparaison : `+`, `-` et `*`.

## Ce qui fonctionne, et où

*rangée* ne tourne aujourd’hui que sous Linux. Ce qu’il peut faire dépend de la
façon dont il est installé.

- **Compilé depuis les sources ou installé depuis le `.deb`** : tout ce qui
  est décrit ici, pourvu que le système ait ce sur quoi s’appuie chaque
  fonction : libgphoto2 pour les téléphones et les appareils photo, un service
  de trousseau pour le partage, `smartmontools` et `pkexec` pour les
  rapports de santé complets, darktable pour le rendu, des greffons GStreamer
  pour les vidéos.
- **Flatpak** : il démarre et ouvre une photothèque. Il ne peut pas importer
  depuis un téléphone ou un appareil photo, faire des rapports de santé
  complets, lire une carte mémoire entière, lister les programmes de
  l’ordinateur, ni faire un rendu avec darktable. Le reste n’a pas encore été
  essayé de cette façon.
- **macOS et Windows** : pas encore de version. Un portage est prévu.

## Pas encore là

![Vos photothèques, leurs copies et les lieux où les photos sont partagées](copies.svg)

Ceci est prévu et pas encore construit :

- Le partage sur Wikimedia Commons.

## Votre avis

Votre avis compte : l’open source, c’est avant tout ce qu’en disent ses
utilisateurs et utilisatrices. Mais ce projet est fait gratuitement, et
personne ne le finance. Gardez-le à l’esprit en écrivant.

[Écrire votre message sur GitHub](https://github.com/benjaminbellamy/rangee/issues/new)

- Toutes les idées sont les bienvenues : aucune n’est mauvaise.
- N’hésitez pas à proposer une pull request.
- Les messages agressifs sont supprimés sans aucun avertissement.
- Les messages générés par une IA sur un problème de sécurité sont ignorés,
  sauf s’ils viennent avec un correctif complet, vérifié par un être humain.

## Noms et marques

*rangée* est un projet indépendant. Il n’a aucun lien avec les entreprises,
les projets et les marques cités dans sa documentation. Aucun ne l’a fait, ne
le paie, ne l’approuve ni n’en répond. Leurs noms et leurs marques
appartiennent à leurs propriétaires, et ne sont cités que pour dire avec quoi
*rangée* fonctionne, ce qu’il utilise ou sur quoi il a été essayé :

- **Services en ligne** : [OVHcloud](https://www.ovhcloud.com), [Amazon
  S3](https://aws.amazon.com/s3/), [Immich](https://immich.app),
  [Pixelfed](https://pixelfed.org), [Wikimedia
  Commons](https://commons.wikimedia.org), [Wikidata](https://www.wikidata.org),
  [Wikipedia](https://www.wikipedia.org),
  [WikiPortraits](https://wikiportraits.org),
  [OpenStreetMap](https://www.openstreetmap.org),
  [Nominatim](https://nominatim.org), [Protomaps](https://protomaps.com),
  [GeoNames](https://www.geonames.org), [Unicode](https://home.unicode.org),
  [GitHub](https://github.com), [Creative Commons](https://creativecommons.org).
- **IA** : [Ollama](https://ollama.com), [OpenCode](https://opencode.ai),
  [Model Context Protocol](https://modelcontextprotocol.io),
  [Qwen](https://qwen.ai),
  [Gemma](https://deepmind.google/models/gemma/),
  [Mistral AI](https://mistral.ai), [Prism ML](https://prismml.com),
  [Xiaomi MiMo](https://mimo.xiaomi.com), [Liquid AI](https://www.liquid.ai),
  [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR),
  [OpenCV](https://opencv.org),
  [MediaPipe](https://developers.google.com/edge/mediapipe/solutions/vision/face_landmarker),
  [Open Images](https://storage.googleapis.com/openimages/web/index.html),
  [Google](https://about.google).
- **Logiciels** : [darktable](https://www.darktable.org),
  [GIMP](https://www.gimp.org), [ExifTool](https://exiftool.org),
  [Lua](https://www.lua.org), [SQLite](https://www.sqlite.org),
  [GNOME](https://www.gnome.org), [GTK](https://www.gtk.org),
  [GStreamer](https://gstreamer.freedesktop.org),
  [Flatpak](https://flatpak.org), [Flathub](https://flathub.org).
- **Ordinateurs et appareils photo** : [Linux](https://www.kernel.org),
  [Ubuntu](https://ubuntu.com), [Debian](https://www.debian.org),
  [Windows](https://www.microsoft.com/windows),
  [macOS](https://www.apple.com/macos), [NVIDIA](https://www.nvidia.com),
  [AMD](https://www.amd.com), [Fujifilm](https://www.fujifilm.com),
  [Bluetooth](https://www.bluetooth.com).

*rangée* utilise aussi des ressources faites par d’autres. Merci à leurs
auteurs :

- **Police** : [Montserrat](https://github.com/JulietaUla/Montserrat), pour les
  titres des diaporamas, les mosaïques et le nuage de mots-clés ([SIL Open Font
  License 1.1](https://openfontlicense.org)).
- **Mots-clés** : les mots d’[Open
  Images](https://storage.googleapis.com/openimages/web/index.html), de Google
  (Apache 2.0 et [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), et
  leurs traductions venant de [Wikidata](https://www.wikidata.org)
  ([CC0](https://creativecommons.org/publicdomain/zero/1.0/)).
- **Modèles qui trouvent les visages** :
  [MediaPipe](https://developers.google.com/edge/mediapipe/solutions/vision/face_landmarker),
  de Google, et SFace, d’[OpenCV](https://opencv.org) (Apache 2.0).
- **Modèles qui lisent le texte** : PP-OCRv5, de
  [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) (Apache 2.0).
- **Cartes et noms de lieux** : © les contributeurs
  d’[OpenStreetMap](https://www.openstreetmap.org/copyright)
  ([ODbL](https://opendatacommons.org/licenses/odbl/)), en tuiles de
  [Protomaps](https://protomaps.com). La liste des villes est celle de
  [GeoNames](https://www.geonames.org) ([CC BY
  4.0](https://creativecommons.org/licenses/by/4.0/)), et quelques noms de pays
  sont ceux du [CLDR d’Unicode](https://cldr.unicode.org).
- **Mots des phrases secrètes** : la liste anglaise de [BIP
  39](https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki).
