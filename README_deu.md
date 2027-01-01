<!-- =============================================================================
EH3D-LAB-BRIDGE
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_LAB_BRIDGE_BANNER.svg" alt="EH3D-LAB-BRIDGE banner" width="100%">
</p>

# <img src="images/brand/png/icon-64.png" alt="" width="40" height="40" align="absmiddle"> EH3D-LAB-BRIDGE

<p align="center"><a href="README.md">🇺🇸 English</a> | <a href="README_spa.md">🇪🇸 Español</a> | <a href="README_fra.md">🇫🇷 Français</a> | <a href="README_ita.md">🇮🇹 Italiano</a> | 🇩🇪 <b>Deutsch</b> | <a href="README_zho.md">🇨🇳 中文</a> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### EH3D-LAB-BRIDGE: gemessene Kurven, Prüfprotokolle und der Vergleich mit einer simulierten Kurve, wobei die Unsicherheit mitgeführt wird. Früher Code.

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Markdown%20%2B%20Python-blue.svg" alt="Markdown and Python">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Tests-216-2EA043.svg" alt="Tests">
  <img src="https://img.shields.io/badge/Version-0.1.2-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-scaffolding-FFB020.svg" alt="Maturity">
</p>

---

**Ehrlichkeitscheck - was heute tatsächlich läuft:** eine Rust-Bibliothek und eine Befehlszeile, die eine gemessene Kurve aus einem festgelegten CSV-Format lesen (eine Kopfzeile nennt die Einheit jeder Spalte, optional mit einer Unsicherheitsspalte), ein Prüfprotokoll prüfen (Gerät, Bedingungen, Größe und SHA-256 der Daten) und die gemessene Kurve mit einer simulierten vergleichen, mit der Abweichung jedes Punkts und seiner erweiterten Unsicherheit. Ein Vergleich wird nur gegen eine Toleranz bewertet, die die Person festlegt; ohne sie steht dort, dass nicht bewertet wird. Alles lief nur mit Kurven der eigenen Tests. Es fehlen: das Lesen von Dateien echter Messgeräte und jede Gerätesteuerung.

---

> **Stand von Sicherheit und IT-Sicherheit:** dieses Repository steht am Anfang und ist kein Sicherheitssystem (Safety). Nichts hier Geschriebenes ersetzt die Grenzen, Verriegelungen und den Not-Aus der Maschine und ihrer Steuerung.

## 📋 Auf einen Blick

| | |
|---|---|
| Version | `0.1.2` |
| Reifegrad | Gerüst |
| Tests | 216 |
| Technologie-Stack | Rust, Python 3.10+ |
| Auf echter Hardware | Noch nicht auf Hardware ausgeführt |

**Springe zu:** [Überblick](#-überblick) · [Architektur](#-architektur) · [Schnellstart](#-schnellstart) · [Tests](#-tests) · [Struktur des Repositorys](#-struktur-des-repositorys) · [Verwandte Projekte](#-verwandte-projekte)

## 🚦 Projektstatus

Jede Zeile ist ein Teil dieses Repositorys, und die Ampel sagt, wie weit er heute ist. Sie beruht auf dem, was das Repository zeigen kann (Tests, Builds, Läufe), nicht auf dem, was geplant ist.

🟢 Fertig und überprüft · 🟡 Funktioniert, mit bekannten Grenzen · 🟠 Teilweise fertig oder noch nicht überprüft · 🔴 Nicht gemacht oder funktioniert nicht

| Bereich | Stand | Was das hier bedeutet |
|---|---|---|
| Repository-Prüfungen | 🟡 | Die Repository-Prüfung, die Prüfung der Bilder und die 68 Tests der Basis laufen in der CI und bestehen. |
| Tests | 🟡 | Die 150 Tests des Rust-Codes und die 68 der Basis bestehen auf einem Rechner. Sie verwenden nur Kurven und Protokolle der Tests selbst. |
| Echte Hardware | 🟠 | Auf keiner Maschine und keiner Platine ausgeführt: nichts hier wurde auf Hardware ausprobiert. |
| Geplante Funktion | 🟠 | Geschrieben: das CSV-Format mit Einheiten, das ohne Gerät abgelehnte Prüfprotokoll, der Vergleich mit Interpolation, Abweichung, Unsicherheit und einem Urteil innerhalb, außerhalb oder nicht eindeutig. Nicht geschrieben: Dateien echter Messgeräte. |
| Anforderungen | 🟠 | Von den 36 Anforderungen sind 31 umgesetzt, 4 im Prototyp und 1 geplant; keine ist validiert, und alles lief bisher nur mit von den Tests erzeugten Daten. |

## 🎯 Überblick

* **Was es gibt:** eine Bibliothek und eine Befehlszeile ohne Fenster, die eine gemessene Kurve lesen (`import`), mit einer simulierten vergleichen (`compare`) und ein Prüfprotokoll gegen seine Datendatei prüfen (`record`). Es gibt auch den Eintrag aus, der ein Prüfprotokoll im Abschnitt für Protokolle eines technischen Passes (oder mit `--as-check` in der Liste der Prüfungen, die ältere Pässe benutzten) zitiert, und sagt, ob ein Pass es zitiert (`link`, `link-check`): der Eintrag trägt den Hash des Protokolls, sodass ein nach dem Zitieren geändertes Protokoll von einem nie zitierten unterschieden wird. Es sagt auch, ob zwei Protokolle die Prüfung gleich aufbauen (`same-setup`): Messgerät, benannte Einstellungen, Bedingungen und Messgröße. **Geplant:** Dateien echter Messgeräte und eine Art Serveraufgabe. Eine Kurve einer Touchstone-1.x-Datei (`from-touchstone`) und zwei Spalten eines Textes mit Trennzeichen, dessen Aufbau die Person angibt (`from-table`), werden zu diesem CSV; keine von einem echten Gerät geschriebene Datei wurde gelesen. Ein Prüfprotokoll kann die Zitate der Fertigungsprofile aufbewahren (`profiles`).

## 🧩 Rolle in EH3D

EH3D-LAB-BRIDGE gehört zur PHOENIX-Familie der EH3D Fabrication Suite. Was es tun wird, was es noch nicht tun wird, seine Anforderungen und seine Beziehungen zu anderen Repositories stehen im Ordner `docs/`.

## 🏛️ Architektur

<p align="center">
  <img src="images/architecture.svg" alt="Architektur von EH3D-LAB-BRIDGE: wer es nutzt, was es enthält und wovon es abhängt" width="100%">
</p>

Wie die Teile dieses Repositorys zusammenpassen: wer es nutzt, was es enthält und wovon es abhängt. Das Bild wird aus `docs/architecture.json` gezeichnet und gegen den Code geprüft.

## 🖼️ Screenshots

<p align="center">
  <img src="images/screens/lab-bridge-01-cli.png" alt="Die Befehlszeile importiert eine gemessene Kurve und vergleicht sie mit einer simulierten" width="100%">
</p>

<p align="center"><em>Die Befehlszeile: `import` gibt die Zusammenfassung und den SHA-256 einer gemessenen Kurve aus, und `compare` liefert die Abweichung jedes Punkts mit seiner erweiterten Unsicherheit und ein Urteil, hier innerhalb der Toleranz von 0,1 aus der Einstellungsdatei (Exit-Code 0).</em></p>

## 🚀 Schnellstart

Für die Prüfungen brauchst du Python 3.10 oder neuer, für den Code eine Rust-Toolchain. Das Repository EH3D-COMMON muss neben diesem geklont sein: die gemeinsamen Crates werden von dort über den Pfad bezogen.

```bash
cargo build --release
cargo test
cargo run -- import <curve.csv>
cargo run -- from-touchstone <file.s2p> S21 db
cargo run -- from-table <file.csv> --x TIME --x-unit s --y CH1 --y-unit V
python -I tools/ci_validate.py
python -I tools/make_architecture.py --check
python -I tools/make_structure.py --check --readmes
python -I -m unittest discover -s tools -p "test_*.py"
```

## 🧪 Tests

Der Code hat 150 Tests (`cargo test`), die Basis hat 68 (`python -I -m unittest discover -s tools -p "test_*.py"`); alle bestehen auf einem Rechner. Die CI führt die Repository-Prüfung, die Prüfung der Bilder, die Tests der Basis und für den Rust-Code die Formatprüfung, clippy mit Warnungen als Fehlern und die Tests unter Linux und Windows aus.

## 🏗️ Build und Veröffentlichung

Die Version steht in der Datei `VERSION` und in `eh3d.project.json`, und jede Version hat ihren Eintrag in [CHANGELOG.md](CHANGELOG.md). `cargo build --release` baut die Bibliothek und das Programm `eh3d-lab-bridge`; Releases werden auf GitHub veröffentlicht.

## 📂 Struktur des Repositorys

<p align="center">
  <img src="images/repository-structure.svg" alt="Struktur des Repositorys EH3D-LAB-BRIDGE" width="100%">
</p>

<details>
<summary>Textversion des Baums</summary>

```text
EH3D-LAB-BRIDGE/
├── docs/
│   ├── architecture.json structure.json         die Daten der beiden Bilder
│   ├── SCOPE.md REQUIREMENTS.md                 der Umfang und das Anforderungsregister mit dem Test jeder Anforderung
│   ├── DEPENDENCIES.md THREAT_MODEL.md          Beziehungen zu anderen Repositories und Bedrohungsmodell
│   ├── DECISIONS.md STATUS.md                   hier geltende Entscheidungen und ehrlicher Status
│   ├── NOT_YET.md RULES.md                      Ideen für später und Regeln zum Schreiben von Code
│   └── adr/                                     die angenommenen Entscheidungsprotokolle
├── AGENTS.md                                    Regeln für alle, die das Repository ändern
├── src/                                         die Bibliothek und die Befehlszeile
├── tests/                                       simulierte Messbank, Registertest
├── Cargo.toml Cargo.lock deny.toml              Rust-Paket und Richtlinie der Abhängigkeiten
├── rust-toolchain.toml                          die festgelegte Rust-Toolchain
├── tools/                                       die Repository-Prüfung, ihre Tests und die Bild-Werkzeuge
├── images/                                      Banner und die Bilder von Architektur und Repository-Struktur
├── .github/                                     CI- und Dashboard-Workflows, Vorlagen für Issues und Pull Requests
├── eh3d.project.json                            Manifest: Version, Rolle, Reifegrad und Build-Befehl
├── VERSION                                      die Version des Repositorys
├── CHANGELOG.md                                 was sich in jeder Version geändert hat
├── SECURITY.md SUPPORT.md                       Schwachstellen melden und Fragen stellen
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   Mitwirken, Verhaltenskodex und Lizenz
```

</details>

## 🗺️ Roadmap und bekannte Grenzen

**Bekannte Grenzen heute**

* Früher Code: nur mit Kurven der eigenen Tests ausgeführt; es gibt absichtlich keine Standardtoleranz, und es steuert kein Messgerät.

**Als Nächstes**

* Warten, bis die Verträge, von denen dieses Projekt abhängt, akzeptiert sind (siehe `docs/DEPENDENCIES.md`), dann die erste Version mit Tests schreiben und die Statuszeilen durch echte Ergebnisse ersetzen.

## 🌍 Sprachen

README und Texte gibt es auf Englisch, Spanisch, Französisch, Italienisch, Deutsch, Chinesisch, Japanisch und europäischem Portugiesisch.

## 🔗 Verwandte Projekte

* [EH3D-DOCS](https://github.com/JuanenRac/EH3D-DOCS): die Karte der Suite, ihre Architektur, die Konventionen und die gemeinsamen Prüfungen
* Geplante Beziehungen, noch nicht gebaut (EH3D-PHOENIX-PCB, EH3D-COMMON, EH3D-THERMAL-LAB, EH3D-PROJECT-PASSPORT): siehe [docs/DEPENDENCIES.md](docs/DEPENDENCIES.md)

## 📚 Dokumentation

* [Die Konventionen der Suite](https://github.com/JuanenRac/EH3D-DOCS/blob/main/docs/CONVENTIONS.md)
* [Änderungsprotokoll](CHANGELOG.md)
* [Umfang](docs/SCOPE.md): wofür das Programm da ist, was es nicht tut und was es nie entscheidet.
* [Anforderungen](docs/REQUIREMENTS.md): das Register der Fähigkeiten, der Stand jeder einzelnen und der Test, der sie zeigt.
* [Stand](docs/STATUS.md): was es gibt, was fehlt und was noch offen ist.
* [Noch nicht](docs/NOT_YET.md): gute Ideen, die in dieser Version fehlen.
* [Regeln für Änderungen am Repository](AGENTS.md): die Regeln für alle, die das Repository ändern.

## 🤝 Mitwirken und Community

* Führe vor einem Pull Request `python -I tools/ci_validate.py` und die Tests der Basis aus: alles muss bestehen. Siehe [CONTRIBUTING.md](CONTRIBUTING.md) und den [Verhaltenskodex](CODE_OF_CONDUCT.md).
* Das README gibt es in acht Sprachen: Eine Textänderung wird in allen acht Dateien gemacht, und die beiden Bilder werden aus `docs/architecture.json` und `docs/structure.json` mit `tools/make_architecture.py` und `tools/make_structure.py` gezeichnet.
* Melde eine Schwachstelle privat: [SECURITY.md](SECURITY.md). Fragen, Ideen und Meldungen: electrohobby3d@gmail.com ([SUPPORT.md](SUPPORT.md)).

## 👤 AUTOR

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 LIZENZ

Software: GPL-3.0-or-later. Siehe [LICENSE](LICENSE). Die Hardware-Entwürfe der Suite verwenden die CERN OHL-S.
