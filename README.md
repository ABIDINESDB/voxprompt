# VoxPrompt

**Prompteur de bureau natif en Rust**, conçu pour les créateurs **YouTube** et l'enregistrement de **voix off** fluides, naturelles et sans stress.

Léger, rapide, 100 % local (zéro cloud, zéro abonnement) et compatible Windows 10/11.

> **Nouveau ?** Consultez le **[Guide d'utilisation personnel pas à pas (`GUIDE_UTILISATION.md`)](GUIDE_UTILISATION.md)** (réglages recommandés FR, calibration micro VAD, workflows OBS/FocalRec, mode miroir, dépannage).

---

## Aperçu

![VoxPrompt en mode Prompteur](assets/prompter.png)

| Mode Éditeur & Bibliothèque | Réglages Studio (Onglets) |
| :---: | :---: |
| ![Éditeur](assets/editor.png) | ![Réglages](assets/settings.png) |

| Thème Papier Clair (WCAG AA) | Overlay Compact (sous webcam) |
| :---: | :---: |
| ![Papier Clair](assets/light.png) | ![Overlay compact](assets/compact.png) |

| Mode Miroir (vitre prompteur) |
| :---: |
| ![Miroir](assets/mirror.png) |

---

## Pourquoi VoxPrompt ?

Conçu après analyse des meilleurs systèmes de prompteur du marché (*PromptSmart*, *VoicePrompter*, *Speakflow*, *QPrompt*, *Textream*, *Steadi*) :

- **Défilement activé par la voix (VAD local pur Rust)** : lit le volume RMS du micro via `cpal`, estime automatiquement le bruit ambiant, applique une hystérésis et un maintien de pause (pour éviter les à-coups entre deux phrases). **100 % hors ligne**, latence quasi nulle, charge CPU minime.
- **Bande de focus & flèches de ligne de regard** : assombrit légèrement les lignes hors focus et maintient vos yeux alignés près de la caméra pour une voix off naturelle.
- **Cadence voix off calibrée pour le français** : réglée par défaut à **135 MPM** (mots par minute), avec préréglages *Posé 120*, *YouTube 135* et *Rapide 155*.
- **Masquage OBS / Zoom / Teams / Discord (`WDA_EXCLUDEFROMCAPTURE`)** : rend la fenêtre **invisible aux captures d'écran modernes** tout en restant parfaitement lisible pour vous, avec vérification directe de l'état OS (`GetWindowDisplayAffinity`).
- **Overlay compact flottant & transparent** : mode minimal sans bordure, toujours au premier plan, déplaçable à la souris pour être placé juste sous la webcam.
- **Mode miroir horizontal & vertical** : prêt pour les rigs physiques à vitre semi-réfléchissante.
- **Éditeur intégré & bibliothèque multi-scripts** : sauvegarde automatique JSON dans `%APPDATA%\VoxPrompt\`, import/export `.md` et `.txt`, estimation de durée en direct, comptage exact des mots parlés (hors titres et repères).
- **5 thèmes anti-reflet (sombre & clair)** avec cartes d'aperçu visuel : *Graphite*, *Papier Clair*, *OLED Mat*, *Sépia*, *Ambre Nuit*.
- **Interface épurée anti-slop** : palette neutre `#0E0E10` + accent focal unique Studio Crimson `#E5484D`, icônes vectorielles dessinées à la main (`egui::Painter`), interrupteurs tactiles `36×20 px`, sélecteurs segmentés à rayons concentriques, sliders fins monospace (`Consolas`) et *keycaps* clavier.

---

## Syntaxe de script YouTube

VoxPrompt reconnaît une syntaxe Markdown ultra-simple pensée pour le tournage :

```markdown
# CHAPITRE 1 — L'accroche

// Note non lue à l'antenne
[PAUSE]

Et si je vous disais que le **plus gros frein** de vos vidéos
n'est ni votre caméra, ni votre montage ? [RESPIRATION]

C'est la façon dont vous *lisez votre script*.

---
```

- `# ` / `## ` : badges de chapitres (cliquables dans la barre du bas et navigables avec `←` / `→`).
- `[PAUSE]`, `[RESPIRATION]`, `[SOURIRE]`, etc. : pastilles visuelles exclues du comptage des mots.
- `**gras**` : mots clés à accentuer (soulignés subtilement).
- `*emphase*` : nuance en italique coloré.
- `// note` : indication de jeu/ton discrète (non comptée).
- `---` : séparateur visuel de respiration.

---

## Raccourcis clavier

| Touche | Action |
| :--- | :--- |
| `Espace` | Lire / Pause |
| `V` | Activer / couper le défilement vocal (micro) |
| `H` | Masquer / afficher la fenêtre dans OBS, Zoom, Discord |
| `C` | Basculer l'overlay compact flottant |
| `M` | Miroir horizontal |
| `T` | Toujours au premier plan |
| `E` | Basculer Prompteur ↔ Éditeur |
| `←` / `→` | Chapitre précédent / suivant |
| `↑` / `↓` | Défiler manuellement (`Shift + ↑/↓` : vitesse ±5 MPM) |
| `+` / `−` | Agrandir / réduire la police |
| `F` | Plein écran |
| `R` | Retour au début du script |
| `Échap` | Quitter plein écran / overlay / pause |

---

## Installation & compilation

### Prérequis
- Rust stable (`rustc` ≥ 1.95)
- Windows 10 (2004+) ou Windows 11 pour le masquage `WDA_EXCLUDEFROMCAPTURE`

### Compiler et tester

```powershell
# Lancer les tests unitaires (parseur, durée MPM, VAD vocal, sauvegarde)
cargo test -j 2

# Compiler en mode release
cargo build --release -j 2

# Vérification rapide (smoke test CLI + détection des micros)
.\target\release\voxprompt.exe --smoke-test
```

### Installer sur la machine (raccourcis Bureau + Menu Démarrer)

```powershell
.\scripts\install.ps1
```

L'exécutable est copié dans `%LOCALAPPDATA%\Programs\VoxPrompt\voxprompt.exe` avec un script de démo en français prêt à l'emploi.

---

## Options CLI

```text
voxprompt.exe [FICHIER.md|.txt] [OPTIONS]

--mode <prompter|playing|editor|compact|settings|mirror>
--smoke-test   Vérifie le parseur, le VAD vocal, les micros et la config
--version      Affiche la version
--help         Affiche cette aide
```

---

## Architecture du code

```text
src/
├── main.rs         Point d'entrée, options CLI, lancement eframe/glow
├── app.rs          Interface Prompteur, Éditeur, Overlay compact, Réglages
├── script.rs       Parseur Markdown/repères voix off, calcul durée MPM
├── voice.rs        Détection d'activité vocale (VAD) + capture micro cpal
├── win_native.rs   API Win32 SetWindowDisplayAffinity (masquage OBS/Zoom)
├── storage.rs      Persistance JSON des scripts et préférences (%APPDATA%)
├── theme.rs        5 palettes anti-slop calibrées (Graphite, Papier Clair, OLED, Sépia, Ambre)
├── ui_kit.rs       Composants tactiles (icônes vectorielles, switches, segments, sliders, keycaps)
└── fonts.rs        Chargement propre des polices système (Segoe UI + Consolas)
```

---

## Licence

MIT — © 2026 ABIDINE SIDIBE
