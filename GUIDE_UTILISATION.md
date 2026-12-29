# Guide d'utilisation personnel — VoxPrompt

> **Fiche personnelle** pour tirer le meilleur de **VoxPrompt** sur vos vidéos YouTube et voix off.  
> *Ce guide est maintenu à jour à chaque évolution de l'application.*

**Version couverte :** `1.0.0` (refonte design anti-slop Graphite / Papier Clair)  
**Raccourci Bureau :** `VoxPrompt.lnk`  
**Exécutable installé :** `%LOCALAPPDATA%\Programs\VoxPrompt\voxprompt.exe`  
**Dépôt GitHub :** https://github.com/ABIDINESDB/voxprompt

---

## 1. À quoi sert VoxPrompt (et comment le combiner avec FocalRec)

VoxPrompt est votre prompteur bureau natif en **Rust**, conçu pour enregistrer des **voix off naturelles** sans bafouiller ni détourner le regard de la caméra :
- **En voix off pure** : vous lisez au rythme français idéal (**135 MPM**) avec la bande de focus qui empêche vos yeux de sauter une ligne.
- **En tutoriel vidéo avec FocalRec** : placez VoxPrompt en mode **Overlay compact (`C`)** juste sous votre webcam et activez **Masquer à OBS/Zoom (`H`)** — vous voyez votre script en permanence, **jamais** dans la vidéo enregistrée.

---

## 2. Installation, lancement et mise à jour

### Lancer l'application
Double-cliquez simplement sur **VoxPrompt** sur votre Bureau (ou dans le Menu Démarrer).

Vous pouvez aussi ouvrir directement un script depuis PowerShell :
```powershell
& "$env:LOCALAPPDATA\Programs\VoxPrompt\voxprompt.exe" "C:\chemin\vers\mon_script.md"
```

### Mettre à jour après une évolution
1. **Fermez d'abord la fenêtre VoxPrompt** ouverte (sinon Windows verrouille `voxprompt.exe`).
2. Lancez le script d'installation depuis le dossier du projet :
   ```powershell
   powershell -ExecutionPolicy Bypass -File "C:\Users\USER\.gemini\antigravity\scratch\voxprompt\scripts\install.ps1"
   ```
3. Vos scripts et préférences personnels **ne sont jamais effacés** (ils sont stockés dans `%APPDATA%`, séparés du binaire).

---

## 3. Premier lancement — Vos réglages optimaux recommandés

Ouvrez **Réglages** (bouton en haut à droite) pour configurer votre base idéale une fois pour toutes :

### Onglet `Lecture`
| Réglage | Valeur recommandée (FR) | Pourquoi |
| :--- | :--- | :--- |
| **Vitesse de lecture** | **135 MPM** (*YouTube 135*) | Cadence la plus naturelle en français (ni précipitée, ni molle). Passez à **120** pour un sujet technique/posé, **155** pour un intro/hook dynamique. |
| **Décompte** | **3 s** | Vous laisse le temps de poser vos épaules, sourire et inspirer avant le premier mot. |
| **Taille du texte** | **38–44 px** (écran ~70–80 cm) | Assez grand pour lire sans plisser les yeux ni bouger la tête. |
| **Interligne** | **1.55×** | Évite de perdre sa ligne lors des changements de paragraphe. |
| **Largeur de colonne** | **60 %–74 %** | Garde vos yeux centrés près de l'objectif (moins de balayage gauche/droite visible). |
| **Alignement** | **Gauche** (voix off) / **Centré** (face caméra) | À gauche pour la vitesse de lecture pure ; centré quand la webcam est pile au milieu. |
| **Bande de focus** | **Activée** (`34 %` en normal) | Aligne votre ligne active en haut d'écran, au plus près de la caméra. |
| **Atténuation hors focus** | **50 %–55 %** | Empêche le regard de filer trop loin vers la phrase suivante. |
| **Flèches de regard** | **Activées** | Repères rouges discrets de chaque côté de la ligne active. |
| **Repères `[PAUSE]` & Notes `//`** | **Activés** | Indispensables pour respirer et garder la bonne intention. |

### Onglet `Apparence`
- **Graphite** *(défaut)* : idéal en bureau sombre ou face caméra (zéro reflet bleu dans les lunettes).
- **Papier Clair** : idéal en plein jour près d'une fenêtre.
- **OLED Mat** : idéal sur une vitre prompteur (noirs purs).
- **Sépia / Ambre Nuit** : idéal pour les longues sessions tard le soir.
- **Opacité** : laissez à **100 %** en plein écran / fenêtre normale ; baissez à **80–90 %** uniquement en mode Overlay compact si vous voulez deviner l'arrière-plan.

---

## 4. Écrire et structurer vos scripts dans l'Éditeur (`E`)

Cliquez sur **Éditeur** (ou appuyez sur `E`). La colonne gauche contient votre bibliothèque de scripts (**`+` Nouveau**, **Importer** `.md`/`.txt`, **Exporter** `.md`, **corbeille** au survol).

### Syntaxe YouTube prise en charge
Utilisez les boutons rapides au-dessus de la zone de texte ou tapez directement :

```markdown
# HOOK — Titre du chapitre

// Note de réalisation non lue à l'antenne
[PAUSE]

Et si je vous disais que le **plus gros frein** de vos vidéos
n'est ni votre caméra, ni votre montage ? [RESPIRATION]

C'est la façon dont vous *lisez votre script*.

---
```

- `# Titre` / `## Sous-titre` : crée un **badge de chapitre** (barre verticale rouge) cliquable dans la barre du bas et navigable avec `←` / `→`. **Non compté dans les mots parlés.**
- `[PAUSE]`, `[RESPIRATION]`, `[SOURIRE]`, `[TON CALME]`, etc. : pilules visuelles neutres exclues du comptage de mots (ajoute ~0,9 s au temps estimé par repère).
- `**mot clé**` : texte gras souligné en rouge discret — vous savez exactement quel mot appuyer à la voix.
- `*emphase*` : italique nuancé pour moduler le ton.
- `// note` : mémo de jeu/énergie discret, jamais lu.
- `---` : fine ligne de séparation entre deux blocs.

### Règles d'or de rédaction pour une voix off fluide
- **2 à 3 phrases courtes par paragraphe**, séparées par une ligne vide (= respiration naturelle).
- Ajoutez un `[PAUSE]` **juste après votre hook** et **juste avant une révélation**.
- Regardez la ligne monospace sous le titre (ex. `201 mots parlés · 01:35 à 135 MPM`) pour calibrer la durée exacte de votre vidéo avant même de tourner.
- **Sauvegarde automatique** : toute modification est enregistrée automatiquement après ~0,75 s.

---

## 5. Les 4 meilleurs workflows selon votre tournage

### Workflow A — Voix off pure (micro seul, sans caméra)
1. Ouvrez votre script et vérifiez que le compteur indique `0%` (touche `R` pour revenir au début).
2. Ajustez la cadence sur **135 MPM** (ou **120** si le sujet est dense).
3. Choisissez soit :
   - **Mode manuel** : appuyez sur `Espace` (décompte 3 s puis défilement régulier). Ajustez en direct avec `Shift + ↑/↓`.
   - **Mode vocal (`V`)** : fortement recommandé pour une lecture 100 % naturelle (voir Workflow C).
4. En cas de bafouillage : appuyez sur `Espace` (pause), remontez d'une phrase à la molette ou `↑`, reprenez calmement. *(Votre outil de dérushage coupera ensuite la pause proprement.)*

### Workflow B — Face caméra ou tutoriel écran (OBS / FocalRec / Zoom)
1. Appuyez sur **`H`** pour activer **Masquer à OBS/Zoom** :
   - Vérifiez dans **Réglages → Apparence** la mention `OS : invisible à la capture`.
   - *À partir de cet instant, la fenêtre reste 100 % visible pour vous, mais est totalement invisible dans OBS (Windows Graphics Capture), FocalRec, Zoom, Teams et Discord — sans rectangle noir.*
2. Appuyez sur **`C`** pour passer en **Overlay compact** (fenêtre sans bordure, toujours au premier plan).
3. Attrapez la **poignée de 6 points (`Grip`)** à gauche de `VoxPrompt` et glissez la barre **tout en haut de l'écran, juste sous votre webcam**.
4. Réduisez la largeur de fenêtre autour de 600–760 px : vos yeux ne bougeront presque plus !
5. Appuyez sur `Espace` ou `V` et tournez. Appuyez sur `C` (ou **Agrandir**) pour revenir en mode complet.

### Workflow C — Défilement vocal local (`V`) — calibration en 30 secondes
Le suivi vocal écoute votre micro **en 100 % local** (zéro cloud, zéro latence, quasi zéro CPU).
1. Ouvrez **Réglages → Voix**.
2. Activez l'interrupteur **Défilement vocal** (ou appuyez sur `V`).
3. Sélectionnez votre vrai micro d'enregistrement dans la liste (si vous avez un casque ou un micro USB/XLR).
4. **Calibrez le seuil de déclenchement** en regardant la barre **Niveau en direct** (la barre rouge verticale = le seuil) :
   - Taisez-vous 3 secondes → observez la valeur `Bruit ambiant` (ex. `-55 dB`).
   - Parlez normalement → observez le niveau `Signal` (ex. `-22 dB`).
   - Placez le **Seuil de déclenchement** **entre les deux** (typiquement `-38 dB` à `-32 dB`, soit ~10–15 dB au-dessus du bruit de fond).
   - La barre passe au **vert (`Parole détectée`)** uniquement quand vous parlez et revient à **`En écoute`** quand vous vous taisez.
5. **Maintien entre deux phrases** :
   - **280–350 ms** *(défaut 320 ms)* : parfait pour le français (le texte ne s'arrête pas entre deux syllabes).
   - Montez à **450–600 ms** si vous aimez parler très lentement avec de longues respirations.

### Workflow D — Vitre prompteur physique (rig miroir)
1. Passez sur le thème **OLED Mat** (`Réglages → Apparence`) pour des noirs parfaits sans halo derrière la vitre.
2. Appuyez sur **`M`** pour activer le **Miroir horizontal** (`MIROIR H` s'affiche discrètement en haut à droite).
3. Si votre montage inverse aussi le haut et le bas, activez **Miroir vertical** dans **Réglages → Apparence**.
4. Appuyez sur **`F`** pour le **Plein écran**, augmentez la police avec **`+`** jusqu'à lire confortablement depuis votre place.

---

## 6. Tous les raccourcis clavier

| Touche | Action |
| :--- | :--- |
| `Espace` | Lire / Pause (annule aussi le décompte en cours) |
| `V` | Activer / couper le suivi vocal (micro local) |
| `H` | Masquer / rendre visible la fenêtre dans OBS, Zoom, Teams, Discord |
| `C` | Basculer en Overlay compact webcam (ou revenir en normal) |
| `M` | Activer / couper le miroir horizontal |
| `T` | Épingler / désépingler toujours au premier plan |
| `E` | Basculer entre Prompteur et Éditeur |
| `←` / `→` | Sauter au chapitre précédent / suivant |
| `↑` / `↓` (ou molette) | Défiler manuellement vers le haut / bas |
| `Shift + ↑` / `Shift + ↓` | Augmenter / réduire la vitesse de **5 MPM** |
| `+` / `−` | Agrandir / réduire la taille de police |
| `F` | Plein écran |
| `R` | Retour au début du script (remet aussi le chrono `prise` à `00:00`) |
| `Échap` | Quitter plein écran / quitter overlay / mettre en pause / fermer Réglages |

*Astuce souris : un **double-clic** n'importe où sur le texte du prompteur lance ou met en pause la lecture.*

---

## 7. Emplacement de vos données & sauvegarde

Tout est sauvegardé localement dans un seul fichier JSON lisible :
```text
%APPDATA%\voxprompt\VoxPrompt\config\state.json
```
*(Chemin complet sur ce PC : `C:\Users\USER\AppData\Roaming\voxprompt\VoxPrompt\config\state.json`.)*

Il contient :
- Tous vos scripts (titre, contenu, date de modification)
- Tous vos réglages (vitesse, police, thème, bande de focus, seuil micro, opacité, mode miroir, etc.)

Pour sauvegarder vos scripts : copiez simplement ce fichier, ou utilisez le bouton **Exporter** dans l'onglet **Éditeur** pour les archiver en `.md`.

---

## 8. Dépannage concret

| Problème constaté | Cause probable | Solution rapide |
| :--- | :--- | :--- |
| **Le suivi vocal ne bouge pas quand je parle** | Mauvais micro sélectionné ou seuil trop haut | Allez dans `Réglages → Voix`, vérifiez le micro choisi et baissez le seuil vers `-42` / `-45 dB`. |
| **Le texte avance tout seul dans le silence** | Ventilateur PC ou seuil trop bas | Montez le seuil vers `-32` / `-28 dB` jusqu'à ce que la barre reste blanche au repos. |
| **La fenêtre reste visible dans OBS** | Capture en mode ancien (*Display BitBlt*) | Dans OBS, choisissez la méthode **Windows 10/11 (WGC)** dans les propriétés de la source Capture d'écran, puis vérifiez `H` (`OS : invisible à la capture`). |
| **Je ne vois plus ma fenêtre lors d'un partage d'écran que je veux montrer** | Le mode `H` est resté actif | Appuyez simplement sur `H` (l'icône redevient un œil ouvert `OBS`). |
| **Impossible de mettre à jour `voxprompt.exe` (« fichier en cours d'utilisation »)** | VoxPrompt est encore ouvert | Fermez la fenêtre VoxPrompt puis relancez `scripts\install.ps1`. |
| **Le texte défile trop vite ou trop lentement** | Débit naturel différent de 135 MPM | Ajustez à la volée avec `Shift + ↑/↓` (chaque palier = ±5 MPM) ou les boutons `−` / `+`. |

---

## 9. Checklist express avant d'appuyer sur REC

- [ ] Bon script sélectionné et revenu au début (`R`)
- [ ] Vitesse calibrée (`135 MPM` par défaut, ou suivi vocal `V` testé avec 2 mots)
- [ ] Fenêtre masquée à la capture (`H` → icône œil barré) si vous filmez l'écran
- [ ] Mode Overlay compact (`C`) placé juste sous la webcam (si face caméra)
- [ ] Décompte `3 s` actif (ou `Espace` prêt) — inspirez, souriez, tournez !
