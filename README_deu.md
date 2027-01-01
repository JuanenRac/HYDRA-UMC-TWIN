<!-- =============================================================================
HYDRA-UMC-TWIN - Digital Twin integration hub
Copyright (C) JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/HYDRA_UMC_BANNER.svg" alt="HYDRA-UMC-TWIN banner" width="100%">
</p>

# 🪞 HYDRA-UMC-TWIN

<p align="center"><a href="README.md">🇺🇸 English</a> | <a href="README_spa.md">🇪🇸 Español</a> | <a href="README_fra.md">🇫🇷 Français</a> | <a href="README_ita.md">🇮🇹 Italiano</a> | 🇩🇪 <b>Deutsch</b> | <a href="README_zho.md">🇨🇳 简体中文</a> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### 🌐 Physikbasierter Digitaler Zwilling & High-Fidelity Simulations-Engine

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/-Rust-orange.svg" alt="">
  <img src="https://img.shields.io/badge/Feature-HIL%20Ready-green.svg" alt="Feature">
  <img src="https://img.shields.io/badge/Stage-Functional%20v0-yellow.svg" alt="Stage">
  <img src="https://img.shields.io/badge/Tests-363%20passing-2ea44f.svg" alt="Tests">
  <img src="https://img.shields.io/badge/Version-0.2.3-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-0F6CBD.svg" alt="Maturity">
</p>

---

> **Stand von Sicherheit (Safety) und Security:** Dieses Ökosystem ist kein zertifiziertes Sicherheitssystem. Es gibt noch keinen Hardware-E-STOP-Pfad, keine von der Firmware durchgesetzten Grenzen oder Verriegelungen; Bewegungsbefehle haben echte Maschinen nur an einem 3D-Drucker und einem Bestückungsautomaten bewegt (nicht an einer CNC oder einem Laser), und kein Stopp hier ist eine Sicherheitsfunktion; Firmware-Images werden mit CRC-32 und einer Ed25519-Signatur geprüft, und ein Release-Build verweigert die veröffentlichten Entwicklungsschlüssel (die URTC-Bootloader hinter dem Relais verwenden keinen gemeinsamen Schlüssel mehr: die Hauptplatine prüft einen Ed25519-Eintrag gegen eine Tabelle öffentlicher Schlüssel, und eine Erweiterungsplatine installiert ein Abbild nur, wenn die Hauptplatine ihr genau dieses Abbild bestätigt hat); TLS und gegenseitiges TLS sind optional und standardmäßig aus; noch keine eigene Platine wurde bestückt oder getestet. Lesen Sie die [Sicherheitsbasis](https://github.com/JuanenRac/HYDRA-UMC-DOCS/blob/main/docs/SECURITY_BASELINE.md) und das [Bedrohungsmodell](https://github.com/JuanenRac/HYDRA-UMC-DOCS/blob/main/docs/THREAT_MODEL.md), bevor Sie sich für die Sicherheit einer Person auf eine Aussage hier verlassen.

---

## 📋 Auf einen Blick

| | |
|---|---|
| Version | `0.2.3` |
| Reifegrad | Funktionsfähig |
| Tests | 363 (`cargo test`) |
| Technik | Rust / tiny_http |
| Ziel | Der Raspberry Pi CM5 einer HYDRA-UMC-Zelle |
| Auf echter Hardware | Nur simuliert: gegen Emulatoren, Attrappen oder Simulatoren getestet; für diese Version ist kein Lauf auf echter Hardware vermerkt |

**Springe zu:** [Überblick](#-überblick) · [Architektur](#-architektur) · [Sicherheit und Schutz](#-sicherheit-und-schutz) · [Konfiguration](#-konfiguration) · [Schnellstart](#-schnellstart) · [Tests](#-tests) · [Struktur des Repositorys](#-struktur-des-repositorys) · [Verwandte Projekte](#-verwandte-projekte)

## 🚦 Projektstatus

Jede Zeile ist ein Teil dieses Repositorys, und die Ampel sagt, wie weit er heute ist. Sie beruht auf dem, was das Repository zeigen kann (Tests, Builds, Läufe), nicht auf dem, was geplant ist.

🟢 Fertig und überprüft · 🟡 Funktioniert, mit bekannten Grenzen · 🟠 Teilweise fertig oder noch nicht überprüft · 🔴 Nicht gemacht oder funktioniert nicht

| Bereich | Stand | Was das hier bedeutet |
|---|---|---|
| Software | 🟡 | Funktioniert für seinen Hauptzweck; die Ehrlichkeitsprüfung in diesem README nennt, was noch fehlt |
| Tests | 🟢 | 363 automatische Tests, bei jeder Änderung ausgeführt |
| Echte Hardware | 🟠 | Nur simuliert: gegen Emulatoren, Attrappen oder Simulatoren getestet; für diese Version ist kein Lauf auf echter Hardware vermerkt |
| Schnittstelle und Protokolle | 🟡 | Die angebotenen Routen oder Nachrichten sind dokumentiert und mit einem Client getestet; noch nicht jeder Client hat sie benutzt |
| Integration | 🟠 | Seine Nachrichten und Routen werden gegen die gemeinsamen Verträge des SDK geprüft; es lief noch nicht zusammen mit der echten Ausrüstung |
| Sicherheit | 🟡 | Zugriffskontrolle, Eingabegrenzen oder Signaturen sind umgesetzt und auf einem Rechner getestet; niemand außerhalb des Projekts hat sie geprüft |
| Bereitstellung | 🟡 | Als Dienst auf dem CM5-Prüfstand mit Installer und Unit installiert; bei jeder Aktualisierung neu gestartet |
| Betrieb | 🟡 | Stellt /metrics im Prometheus-Textformat mit einer Gesundheitsübersicht bereit; noch nicht an ein Überwachungs-Dashboard angeschlossen |
| Aktualisierungen | 🟡 | Wird über HYDRA-UMC-UPDATER aktualisiert (signierte Züge, Sicherungen und Rücknahme auf einem Rechner getestet) |
| Stopp und Sicherheit | 🔴 | Der Stoppbefehl ist vorhanden, aber noch verbindet ihn nichts mit der Anlage oder ihrer Statusquelle; der Stopp muss von einem anderen Teil des Systems kommen |
| Dokumentation | 🟢 | README in acht Sprachen, bei jeder Änderung gegen das Manifest geprüft |

## 🎯 Überblick

**HYDRA-UMC-TWIN** soll das virtuelle Herz des Ökosystems werden: eine physikbasierte Nachbildung der Mikrofabrik zum sicheren Testen, Trainieren und Überwachen von Roboterschwärmen. Nichts davon existiert bisher.

In Rust geschrieben, liest es heute die Manifeste seiner drei Kinder (PHYSICS-REPLICA, HIL-BRIDGE, SYNTHETIC-DATA-GEN) und prüft, ob jedes synchronisierungsbereit ist. Die Bevy/URDF-Physik-Engine, die Trägheit, Reibung und Motordrehmoment emulieren soll („wenn es im Zwilling funktioniert, funktioniert es in der Halle“), ist geplant und noch nicht umgesetzt.

### Hauptmerkmale:
* 🧩 **Familien-Bereitschaftscheck (v0):** der echte Subbefehl `family-status` liest die eigene `hydra-umc.project.json` jedes der 3 echten Kinder und meldet Vorhandensein/Version/Reife/Rolle - ehrlich für einen Integrations-Hub, der selbst noch keine Engine ausführt. Siehe "Ehrlichkeitscheck" unten.
* 🔒 **Echtes v0 - Zustands-Sync-Vertrag:** `family-sync` filtert jedes Kind nach einem echten, testbaren Vertrag - Mindestreife (`functional`) und eine maximal kompatible Hauptversion - bevor es überhaupt als sync-bereit behandelt wird, und weist ein unreifes oder versionsinkompatibles Kind mit einem echten Grund ab, statt gegen eine unverifizierte Zustandsform zu synchronisieren.
* 🔏 **Verriegelungszertifikate:** `POST /interlock/certify` signiert einen Risikobericht (Gelenk, Position, `collision_imminent`, `distance_m`) mit dem Ed25519-Schlüssel des Zwillings und liefert ein Zertifikat, das HYDRA-UMC-HIL-BRIDGE nur für genau diesen Befehl akzeptiert (aktuell, einmalig verwendbar), bevor es etwas an echte Hardware schickt. Die Route gibt es nur, wenn der Server mit `--signing-key-file` und `--certify-token-file` (oder `HYDRA_UMC_TWIN_CERTIFY_TOKEN`) startet: ohne das Token kann niemand eine Signatur anfordern, ohne Schlüssel antwortet die Route `404`, und eines ohne das andere startet nicht. `keygen --key-file PFAD` erzeugt einen Schlüssel (nie über eine vorhandene Datei) und gibt den öffentlichen Schlüssel aus, der der Bridge gegeben wird. Solange es die Physik-Engine nicht gibt, signiert der Zwilling den Bericht des Aufrufers mit dem Token (der Physik-Replik), keinen selbst berechneten: ein Zertifikat ist nur so gut wie seine Quelle. Das Format steht in `docs/INTERLOCK_CERTIFICATE.md`. *(implementiert, gegen die echte Bridge-Binärdatei erprobt)*
* 🔌 **HTTP-JSON-API (v0):** `serve [--addr ADDR] [--port PORT] [--workspace PFAD]` (Standard `127.0.0.1:8111`) stellt genau dieselbe family-status/family-sync-Logik über `GET /family-status`, `GET /family-sync`, `GET /stats` per echtem, blockierendem `tiny_http`-Server bereit - dieselbe Binärdatei, die die Einheit `systemd/hydra-umc-twin.service` auf einer bereitgestellten CM5 ausführt (nur Loopback). Siehe [`docs/CLI_REFERENCE.md`](docs/CLI_REFERENCE.md) für den vollständigen Vertrag.
* 🩺 **Aktive Gesundheitsprüfung der Kinder (v0):** `family-health` glaubt den Manifesten nicht: Es führt die gebaute PHYSICS-REPLICA-Binärdatei auf einer Test-URDF aus und vergleicht die Pose mit der exakten und ruft `GET /stats` der laufenden HIL-Brücke auf (`--physics-replica-bin`, `--hil-bridge-addr`, `--timeout-ms`). Ein Kind, das sich nicht starten oder erreichen lässt oder falsch antwortet, wird als solches gemeldet; SYNTHETIC-DATA-GEN hat nichts auszuführen und gilt als nicht geprüft. `serve --health-probes` fügt `GET /family-health` hinzu (standardmäßig aus, Antworten zwischengespeichert, die Anfrage wählt nie, was ausgeführt wird). *(umgesetzt)*
* 🚧 **Kollisionsvorhersage (standardmäßig aus):** mit `serve --collision-predict` beantwortet `POST /predict/collision`, ob eine kurze Liste künftiger Gelenkzustände voraussichtlich in eine Zone der Zonendatei eindringt oder den Roboter selbst berührt; dazu wird HYDRA-UMC-PHYSICS-REPLICA gefragt (das konstruktionsbedingt überschätzt). Die Gelenke, die ein Zustand weglässt, stammen aus den letzten Meldungen der realen Gelenke, und ein Gelenk, das niemand kennt, ist ein Fehler, nie null. Es ist nur eine Information: die Zertifikate und `/interlock/*` lesen sie nicht, und ein Fehler wird nie als „frei“ gelesen. Nicht mit einem echten Roboter erprobt. Siehe `docs/COLLISION_PREDICTION.md`.
* 🌐 **Vollständige Fabriksimulation (geplant):** repliziert Roboter, Werkzeuge und die Umgebung in einem einheitlichen 3D-Raum - setzt voraus, dass zuerst eine echte Bevy-Engine-Integration existiert.
* ⚡ **Hardware-in-the-Loop (HIL) (geplant):** Verbinden Sie Apps und Studios mit dem Simulator, als wäre er ein echter Controller.
* 📊 **Verschleißvorhersage (geplant):** schätzt die Lebensdauer von Komponenten basierend auf simuliertem mechanischem Stress.
* 🛡️ **Sicherheitsvalidierung (geplant):** testet komplexe Trajektorien und Kollisionsvermeidung vor der physischen Ausführung.
* 🩺 **Ein einheitliches `GET /health`, standardmäßig geschlossen:** `serve --health-open` (oder `HYDRA_UMC_TWIN_HEALTH_OPEN=1`) lässt den Dienst auf `GET /health` mit `{"status": "ok", "service": ..., "version": ...}` antworten, derselbe Inhalt in jedem Dienst der Familie; ohne den Schalter antwortet die Route mit `404` wie eine nicht vorhandene Route. Ein Aufrufer außerhalb von Loopback muss das Bearer-Token des Dienstes vorlegen, und der Inhalt enthält keinen Pfad, keine Konfiguration und kein Geheimnis.
* 🪪 **Die Identität von HYDRA-UMC-SERVER, standardmäßig aus:** `serve --identity-key-file DATEI` (oder `HYDRA_UMC_TWIN_IDENTITY_KEY_FILE=DATEI`) lässt den Dienst das signierte Token akzeptieren, das der Server bei der Anmeldung ausstellt, neben dem eigenen Token: Ein Betrachter darf lesen, aber nichts ändern, und eine Anfrage ohne Berechtigungsnachweis wird selbst auf Loopback abgelehnt. Ohne den Schalter ändert sich nichts.

**Ehrlichkeitscheck - was heute wirklich läuft:** Der argumentlose Aufruf gibt weiterhin Identität/Version/Rolle aus, es gibt jetzt aber drei echte Subbefehle. `family-status [--workspace PFAD]` liest die echten eigenen Manifeste von `HYDRA-UMC-PHYSICS-REPLICA`/`HYDRA-UMC-HIL-BRIDGE`/`HYDRA-UMC-SYNTHETIC-DATA-GEN` aus einem lokalen Checkout und meldet ehrlich, was er findet. `family-sync [--workspace PFAD]` geht einen Schritt weiter: Es lässt jedes vorhandene Kind durch einen echten Zustands-Sync-Vertrag laufen (Mindestreife `functional`, maximal kompatible Hauptversion) und meldet pro Kind `READY`, `REJECTED (immature)`, `REJECTED (incompatible version)` oder `MISSING`. `serve` stellt beides über echtes HTTP JSON bereit statt über einmalige CLI-Aufrufe. Es gibt noch keine Bevy-App, kein Rendering, keine Physik-Tick-Schleife, kein Laden von URDF-Szenen und keinen echten Netzwerk-Sync-Transport - siehe [`CHANGELOG.md`](CHANGELOG.md) für genau das, was geliefert wurde, [`docs/CLI_REFERENCE.md`](docs/CLI_REFERENCE.md) für jeden Befehl/Endpunkt, und die Roadmap unten für das, was noch aussteht.

## 🧩 Rolle in HYDRA-UMC

**HYDRA-UMC-TWIN** ist der Integrationsknoten der Digital-Twin-Familie. Er liest die Manifeste seiner drei Kinder, meldet, ob die Familie bereit und im Gleichschritt ist, prüft deren Gesundheit und signiert Interlock-Zertifikate, die der Hardware-in-the-Loop-Brücke sagen, dass ein Risikobericht vom Twin stammt. Die Physik-Engine selbst ist noch geplant.

Ein minimaler kinematischer Zwilling braucht keine Grafik-Engine: `GET /twin/poses` liefert die Pose jedes Gelenk-Koordinatensystems aus den letzten Berichten der Gelenke, `POST /dryrun/trajectory` führt eine geplante Bahn in der Simulation aus und signiert ein Urteil, bei dem nur `pass` eine Erlaubnis ist, und `POST /drift/observe` überwacht die Abweichung zwischen realem und simuliertem Roboter, mit optionalem, standardmäßig ausgeschaltetem Senden an HYDRA-UMC-DATALAKE. Ein WebSocket (standardmäßig aus) sendet den Zustand an die Clients, ein Eingang nimmt Position und Lage eines unbemannten Fahrzeugs von seiner Bridge entgegen, und das Senden an den Data Lake kann HTTPS nutzen. Nicht mit einem echten Roboter erprobt; siehe `docs/KINEMATIC_TWIN.md`. Greifen und Ablegen werden anhand gemessener Posen beurteilt (`verify-grasp`), und `sweep` durchläuft die Empfindlichkeit gegenüber physikalischen Parametern und der Montage an einem synthetischen Szenario, einem Modell und keinem Roboter; siehe [docs/VERIFICATION.md](docs/VERIFICATION.md).

> **Plattform:** Wo dieses README CM5 sagt, ist der Pilotprüfstand gemeint, der heute läuft; die Zielplattform von HYDRA-UMC ist ein NVIDIA Jetson Orin NX 16 GB, ein Entwurf, der weder gebaut noch getestet wurde.

## 🏛️ Architektur

<p align="center">
  <img src="images/architecture.svg" alt="HYDRA-UMC-TWIN architecture" width="100%">
</p>

<details>
<summary>Textversion des Diagramms (Mermaid)</summary>

```mermaid
flowchart TB
    URDF["URDF-Modelle (EDITOR)"] --> TWIN["HYDRA-UMC-TWIN"]
    TWIN --> PHYS["PHYSICS-REPLICA (MuJoCo/PhysX)"]
    PHYS --> SYNC["HIL-BRIDGE (Befehlssynchronisation)"]
    SYNC --> APP["Android / iOS App"]
    SYNC --> STUDIO["HYDRA-UMC-STUDIO"]
    TWIN --> DATA["SYNTHETIC-DATA-GEN"]
```

</details>

### ARCHITEKTUR & DESIGNENTSCHEIDUNGEN

* **Warum diese Engine keine `hardware/`/`firmware/`/`os/`-Ordner hat.** Reine Software ohne eigene Platine; Quellordner werden nur aufgenommen, wenn ihre Implementierung sie erfordert.
* **Warum `Cargo.toml` bewusst noch keine Bevy-Abhängigkeit hat.** Bevy ist eine schwere Grafik-Engine - lange Kompilierzeiten, benötigt eine GPU-/Grafik-Toolchain, die nicht immer verfügbar ist. v0 hat nur `serde`/`serde_json`/`tiny_http` hinzugefügt (zum Lesen der Manifeste der Kinder) - die echte Rendering-Arbeit wartet weiterhin darauf, dass eine echte GPU-/Grafik-Toolchain existiert, gegen die kompiliert werden kann.
* **Warum `docker-compose.blueprint.yml` existiert, bevor seine 3 Kinder ein Dockerfile haben.** Den Integrationsvertrag jetzt zu entscheiden und zu dokumentieren (welcher Dienst von welchem abhängt, welche Device-/Volume-Mounts jeder benötigt) verhindert, dass diese Form später ad hoc erfunden wird, auch wenn `docker compose up` erst vollständig gelingen kann, wenn jedes Kind sein eigenes Dockerfile veröffentlicht.
* **Wie sich das ins restliche Ökosystem einfügt.** Der Integrations-Elternteil der Digital-Twin-&-Simulation-Familie - HYDRA-UMC-PHYSICS-REPLICA liefert ihm einen echten Physik-Solver, HYDRA-UMC-HIL-BRIDGE lässt echte Apps ihn steuern, als wäre er Hardware, und HYDRA-UMC-SYNTHETIC-DATA-GEN rendert Trainingsdatensätze über seine eigene Engine.
* **Warum `family-status` das eigene Manifest jedes Kindes liest, statt eine handgepflegte Liste zu führen.** `hydra-umc.project.json` ist bereits die einzige Wahrheitsquelle, der Dashboard/Updater des Ökosystems vertrauen - eine zweite Liste hier würde in dem Moment auseinanderlaufen, in dem sich die echte Reife eines Kindes ändert und niemand daran denkt, sie zu aktualisieren.
* **Warum ein fehlender Geschwister-Checkout ein echtes, ehrliches "nicht gefunden" ist, statt eines Absturzes.** Ein Integrations-Hub kann wirklich nicht wissen, ob ein Entwickler alle 3 Kinder lokal ausgecheckt hat - `manifest.rs` gibt für jeden echten Fehlerfall (fehlendes Repo, fehlende Datei, fehlerhaftes JSON) `None` zurück, damit `family-status` es klar melden kann, statt in Panik zu geraten.
* **Warum `family-sync` sowohl nach Reife ALS AUCH nach einer Versionsobergrenze filtert, nicht nur nach "ist es da".** `family-status` beantwortet bereits "ist dieses Kind ausgecheckt und was behauptet es über sich selbst" - aber ein ausgechecktes Kind mit `scaffolding`-Reife hat noch keinen echten Zustand, der eine Synchronisation wert wäre, und ein Kind, das die von diesem Twin verifizierte maximale Hauptversion überschritten hat, könnte seine eigene Zustandsform auf eine Weise geändert haben, die dieser Twin noch nicht kennt. Beides sind echte Gründe, die Synchronisation zu verweigern, verschieden von "fehlend" - daher prüft und meldet `contract.rs` sie getrennt, statt alles in ein generisches "nicht bereit" zu vermengen.
* **Warum die Reife in `contract::assess()` vor der Versionskompatibilität geprüft wird.** Die Versionsnummer eines unreifen Kindes ist noch kein aussagekräftiges Signal - die Reife zuerst zu prüfen bedeutet, dass der gemeldete Ablehnungsgrund immer das grundlegendste Gate benennt, das tatsächlich fehlgeschlagen ist, statt dass eine Versionsinkompatibilität ein grundlegenderes Problem à la "dieses Kind ist noch nicht echt" verdeckt.

**Verträge mit JSON Schema geprüft.** `validate-state DATEI` prüft einen Twin-Zustand (den Vertrag `TwinState` des SDK: Gelenkzustände, benannte Posen, Zeitpunkt, Bezugssystem und ob der Zustand `real` oder `simulated` ist) gegen sein Schema und lehnt ein Posen-Quaternion ohne Einheitslänge und ein doppelt benanntes Gelenk ab. Das Manifest eines Kindes, das `schema_version` angibt, wird mit der Crate `jsonschema` (Draft 2020-12, Formate geprüft) gegen das Projektmanifest-Schema des SDK validiert; beide Schemas liegen unter `schemas/`.

## 🖼️ Screenshots

Aufgenommen auf einem Prüfstand mit erfundenen Beispieldaten und ohne eine echte Anlage dahinter.

<p align="center">
  <img src="images/screenshots/sweep.png" alt="Pick-and-Place-Durchlauf" width="100%">
</p>

<p align="center"><em>`sweep` führt ein kleines Pick-and-Place-Modell mit verschiedenen Parametern aus und meldet die Erfolgsquote; es ist ein Modell, keine Messung an einem Roboter.</em></p>

## 🔒 Sicherheit und Schutz

| Bedrohung | Abwehr | Wo |
|---|---|---|
| Ein Risikobericht, geschrieben von dem, der den Roboter bewegen will | Der Bericht reist als Zertifikat, signiert mit dem Ed25519-Schlüssel des Twins; die Brücke hält nur den öffentlichen Teil, wer sie erreicht, kann also keines ausstellen | `src/certificate.rs`, `docs/INTERLOCK_CERTIFICATE.md` |
| Jeder, der den Twin um eine Signatur bittet | `POST /interlock/certify` gibt es nur, wenn der Twin mit Signaturschlüssel und Zertifizierungs-Token startet; sein Body ist auf 4 KiB begrenzt und `keygen` überschreibt nie eine Datei und schreibt sie unter Unix mit Modus 0600 | `src/server.rs`, `src/main.rs` |

**Was er nie tut:** Physik simulieren, noch nicht. Bis die Engine existiert, signiert der Twin den Bericht des Aufrufers mit Zertifizierungs-Token; ein Zertifikat ist also so gut wie die Quelle des Berichts.

Die Überschreibung `?workspace=` der HTTP-API ist standardmäßig auf den bereitgestellten Arbeitsbereich begrenzt, sodass eine Anfrage die API nicht andere Verzeichnisse des Rechners untersuchen lassen kann; `--strict-workspace-root PFAD` wählt eine andere Wurzel, und `--allow-any-workspace` bringt das frühere, unbegrenzte Verhalten zurück.

## ⚙️ Konfiguration

| Variable | Standard | Was sie festlegt |
|---|---|---|
| `--addr` | `127.0.0.1` | Adresse der HTTP-API |
| `--port` | `8111` | Port der HTTP-API |
| `--workspace` | der Ordner, der dieses Repository enthält | wo die Geschwister-Repositories gesucht werden |
| `--physics-replica-bin` / `HYDRA_UMC_TWIN_PHYSICS_REPLICA_BIN` | keiner | Binärdatei des Physik-Replikats, die die Gesundheitsprüfung startet |
| `--hil-bridge-addr` / `HYDRA_UMC_TWIN_HIL_ADDR` | keiner | Host:Port der Hardware-in-the-Loop-Brücke, die geprüft wird |
| `--timeout-ms` | `5000` | Zeit, die jede Gesundheitsprüfung hat |
| `--signing-key-file` / `HYDRA_UMC_TWIN_SIGNING_KEY_FILE` | keiner | Ed25519-Schlüssel, der das Signieren von Zertifikaten einschaltet |
| `--certify-token-file` / `HYDRA_UMC_TWIN_CERTIFY_TOKEN` | keiner | Token, den `POST /interlock/certify` verlangt |
| `--twin-config FILE` | none | die Konfiguration der folgenden Routen: URDF, Aktualität, Grenzen, Drift-Schwellen, Protokoll, Data Lake |
| `--poses` | off | schaltet `GET /twin/poses` ein (braucht `--twin-config`, den Signierschlüssel und das Token) |
| `--dryrun` | off | schaltet `POST /dryrun/trajectory` ein, das ein Urteil für eine Bahn signiert |
| `--accept-commanded-state` | off | auch `commanded`-Positionen zum Zertifizieren und für einen Probelauf akzeptieren |
| `--drift` | off | schaltet `POST /drift/observe` und `GET /drift` ein, den Drift-Monitor zwischen real und simuliert |
| `--drift-datalake` | off | sendet zusätzlich jede Drift-Beobachtung an HYDRA-UMC-DATALAKE (reines HTTP an einer Loopback-Adresse oder HTTPS mit dem in der Konfiguration genannten Zertifikat) |
| `--uav-input` | off | schaltet `POST /twin/uav` und `GET /twin/uav` ein, den Eingang für Position und Lage eines unbemannten Fahrzeugs (braucht `--twin-config`, den Signierschlüssel und das Token) |
| `--ws` | off | öffnet den WebSocket `/twin/ws` an einem eigenen Listener, der den Zustand des Roboters und der Fahrzeuge sendet (braucht `--poses` oder `--uav-input`) |

## 🚀 Schnellstart

Benötigt die stabile Rust-Toolchain (Edition 2021) mit `cargo`.

```bash
./build.sh  # Linux, macOS (build.bat on Windows)
./run.sh family-status
./run.sh family-sync
./run.sh serve --port 8111
./run.sh keygen --key-file twin.key
```

## 🧪 Tests

363 automatische Tests laufen mit `cargo test`. Sie brauchen weder Hardware noch etwas außerhalb dieses Rechners.

Die CI führt `HYDRA_UMC_CI=1 python tools/ci_validate.py` aus; das prüft das Manifest, die Dokumente, die acht READMEs und die Bilder.

## 🏗️ Build und Veröffentlichung

Erfordert die Rust-Toolchain (`cargo`/`rustc`, Installation via [rustup](https://rustup.rs)) und Python 3.10+ (nur für `bump_version.py`).

```bash
# Linux / macOS
./build.sh   # `cargo test` (363 Tests), dann `cargo build --release`
./run.sh     # führt target/release/hydra-umc-twin aus, gibt Name + Version + Rolle aus
```

```bat
:: Windows
build.bat
run.bat
```

`build.sh`/`build.bat` ändern die Version nie (nur `python tools/hydra_project_tool.py bump` erhöht sie), führen die echte Testsuite aus und bauen dann eine Release-Binärdatei.

Der echte Subbefehl `family-status` prüft den echten lokalen Checkout:

```bash
./run.sh family-status
./run.sh family-status --workspace /pfad/zu/einem/anderen/checkout

# Windows
run.bat family-status
```

```text
Digital Twin family status (workspace: /pfad/zu/GitHub):
  HYDRA-UMC-PHYSICS-REPLICA: v0.0.6, maturity=established, role=library
  HYDRA-UMC-HIL-BRIDGE: v0.0.8, maturity=established, role=service
  HYDRA-UMC-SYNTHETIC-DATA-GEN: v0.0.9, maturity=established, role=tool

All 3 children present.
```

Standardmäßig wird das eigene übergeordnete Verzeichnis dieses Repositorys verwendet - das echte Geschwister-Checkout-Layout, das dieses Ökosystem bereits nutzt. Beendet sich mit `1`, wenn ein echtes Kind fehlt.

Der echte Subbefehl `family-sync` geht weiter - er prüft auch den echten Zustands-Sync-Vertrag (Mindestreife, maximal kompatible Hauptversion) für jedes vorhandene Kind:

```bash
./run.sh family-sync --workspace /pfad/zu/einem/checkout
```

```text
Digital Twin family sync contract (workspace: /pfad/zu/einem/checkout):
  HYDRA-UMC-PHYSICS-REPLICA: READY (v0.0.6, maturity=functional)
  HYDRA-UMC-HIL-BRIDGE: REJECTED (incompatible version) - HYDRA-UMC-HIL-BRIDGE reports major version 1 - this Twin's sync contract is only verified up to major 0 (incompatible simulator version)
  HYDRA-UMC-SYNTHETIC-DATA-GEN: MISSING (not checked out)

Not every child is sync-ready - see the lines above.
```

Beendet sich nur dann mit `0`, wenn jedes erwartete Kind `READY` ist; mit `1` für jedes `MISSING`/`REJECTED`-Kind.

**Wichtig:** `Cargo.toml` enthält absichtlich **noch keine Bevy-Abhängigkeit**. Bevy ist eine schwere Grafik-Engine (lange Kompilierzeiten, benötigt eine GPU/Grafik-Toolchain, die nicht immer verfügbar ist); v0 hat nur `serde`/`serde_json`/`tiny_http` zum Lesen von Manifesten hinzugefügt. Die echte `bevy`-Abhängigkeit (plus ein Physik-Backend und der gRPC/WebSocket-Client für HIL-BRIDGE) wird hinzugefügt, wenn die echte Rendering-/Engine-Arbeit beginnt.

### Integration der 3 Kinder (`docker-compose.blueprint.yml`)

Als Integrations-Elternteil dokumentiert `docker-compose.blueprint.yml`, wie diese Engine ihre 3 Kinder zu einem Stack zusammensetzt: **PHYSICS-REPLICA** (Solver, bei jedem Physik-Tick aufgerufen), **HIL-BRIDGE** (Real-vs-Virtual-Befehlssynchronisation) und **SYNTHETIC-DATA-GEN** (Offline-Batch-Datensatzexport). Keines der 4 Projekte hat in dieser Skelett-Phase bereits ein `Dockerfile`, daher ist `docker compose up` heute nicht ausführbar; die Datei ist die bestätigte Referenz für Topologie, Ports und Abhängigkeiten künftiger Dockerfiles.

## 📂 Struktur des Repositorys

<p align="center">
  <img src="images/repository-structure.svg" alt="Repository structure of HYDRA-UMC-TWIN" width="100%">
</p>

<details>
<summary>Textversion des Baums</summary>

```text
HYDRA-UMC-TWIN/
├── src/                             Quellcode
│   ├── manifest.rs                  Echter, defensiver Reader für das eigene Manifest eines Geschwisters
│   ├── family.rs                    Echter Bereitschaftscheck + kombiniertes Sync-Ergebnis
│   ├── contract.rs                  Echter Zustands-Sync-Vertrag (Reife + Versionsobergrenze)
│   ├── certificate.rs               Ed25519-Verriegelungszertifikate: der signierte Text, die Signatur, die Nonces, die Schlüsselerzeugung
│   ├── health.rs                    Aktive Sonden der Kinder: startet die Binärdatei von PHYSICS-REPLICA, ruft die HIL-Brücke auf
│   ├── collision.rs                 Kollisionsvorhersage (`POST /predict/collision`, standardmäßig aus): fragt PHYSICS-REPLICA, nur Information
│   ├── server.rs                    Einfache JSON/HTTP-Oberfläche (tiny_http, blockierend, ohne Async-Runtime)
│   └── main.rs                      Einstiegspunkt + echte `family-status`/`family-sync`-Subbefehle
├── vendor/                          tiny_http mit Grenzen für Clients
├── schemas/                         mitgelieferte JSON-Schemas der SDK-Verträge
├── docs/                            Dokumentation und Physikanpassung
├── images/                          README-Banner und Screenshots
├── systemd/                         Dienst-Unit
├── tests/                           cli_modes.rs: die Familienprüfungen, die Zustandsprüfung, die Startverweigerungen von serve und die Schlüsselerzeugung aus Sicht des Aufrufers
├── tools/                           Projektwerkzeuge und CI-Prüfungen
├── .github/                         CI-Workflow und Issue-Vorlagen
├── Cargo.toml                       Crate-Metadaten
├── bump_version.py                  ausdrückliche Versionserhöhung
├── build.sh / build.bat             Validiert und baut (Bauen ändert nie die Version)
├── build-test.sh / build-test.bat   Nicht-versionierender Build-Check
├── run.sh / run.bat                 Führt die kompilierte Release-Binärdatei aus (leitet Argumente weiter)
├── docker-compose.blueprint.yml     Integrations-Blueprint für die 3 Kinder unten
├── CHANGELOG.md                     was sich in jeder Version geändert hat
├── bump_manifest_version.py         gleicht die Manifest-Version an
├── hydra-umc.project.json           Manifest: Version, Reifegrad, Familie
└── test.sh                          führt die Tests aus
```

</details>

## 🗺️ Roadmap und bekannte Grenzen

**Bekannte Grenzen heute**

* **Phase 1:** Digital-Twin-Synchronisation mit Echtzeit-Hardware-Telemetrie und Sub-10ms-Latenz.
* **Phase 2:** Physics Replica-Integration mit industriellen Simulatoren (Isaac Sim) und Unterstützung für verformbare Körper.
* **Phase 3:** Automatisierte Wiederherstellungsmuster von Node Healing für dezentrales Failover und frühzeitige Erkennung von Sensordegradation.
* **Phase 4:** Fotorealistisches Rendering für die Erzeugung synthetischer Daten und HIL-Bridge-Unterstützung für Full-Scale Vehicle-in-the-Loop.

## 🌍 Sprachen

Diese README und die Dokumente des Repositorys gibt es in acht Sprachen: Englisch, Spanisch, Deutsch, Französisch, Italienisch, Japanisch, Chinesisch und Portugiesisch (Portugal). Sie entstehen gemeinsam, und die CI prüft, dass die acht Dateien dieselben Abschnitte und dieselben Links haben. Dieses Repository hat weder eine eigene Oberfläche noch einen eigenen Meldungskatalog, es gibt also keine Oberflächentexte zu übersetzen.

## 🔗 Verwandte Projekte

Dieses Projekt ist Teil des HYDRA-UMC-Robotik-Ökosystems desselben Autors (JuanenRac / Electro Hobby 3D). Gut zu wissen, da eine Anfrage eigentlich eines dieser Projekte betreffen könnte statt dieses Repositorys.

**Untergeordnete Projekte** — jedes davon setzt an der eigenen Simulations-/Render-Engine dieses Zwillings an
- **[HYDRA-UMC-PHYSICS-REPLICA](https://github.com/JuanenRac/HYDRA-UMC-PHYSICS-REPLICA)** — echte Vorwärtskinematik und Gelenkgrenzenvalidierung über eine echte URDF-Teilmenge.
- **[HYDRA-UMC-HIL-BRIDGE](https://github.com/JuanenRac/HYDRA-UMC-HIL-BRIDGE)** — Hardware-in-the-Loop-Router mit einer Software-Kollisionsverriegelung zwischen Simulation und echter Hardware (ohne echte Hardware getestet).
- **[HYDRA-UMC-SYNTHETIC-DATA-GEN](https://github.com/JuanenRac/HYDRA-UMC-SYNTHETIC-DATA-GEN)** — echter prozeduraler 2D-Szenengenerator mit YOLO/COCO-Annotationsexport.

**Direkt verwandt**
- **[HYDRA-UMC-EDITOR-URDF](https://github.com/JuanenRac/HYDRA-UMC-EDITOR-URDF)** — grafischer Desktop-URDF-Ersteller/-Editor, der fertige Modelle in STUDIOs eigenen Katalog überträgt; das Werkzeug, mit dem die von diesem Zwilling konsumierten URDF-Modelle erstellt werden.
- **[HYDRA-UMC-EDITOR-STL](https://github.com/JuanenRac/HYDRA-UMC-EDITOR-STL)** — Desktop-STL-Modelleditor, der echte Teile im selben Modellkatalog transformiert/ersetzt/entfernt/hinzufügt, den auch HYDRA-UMC-EDITOR-URDF bearbeitet.
- **[HYDRA-UMC-SUITE](https://github.com/JuanenRac/HYDRA-UMC-SUITE)** — Desktop-Schwarmleitstand (PySide6) für mehrere Server gleichzeitig, verpackt als eigenständige ausführbare Datei; soll diesen Zwilling über HIL-BRIDGE steuern, als wäre er echte Hardware (geplant).
- **[HYDRA-UMC-ANDROID-CONTROL](https://github.com/JuanenRac/HYDRA-UMC-ANDROID-CONTROL)** — native Android-Steuerungs-App mit biometrischem Login und einer gekoppelten Wear-OS-Begleit-App; soll diesen Zwilling über HIL-BRIDGE steuern, als wäre er echte Hardware (geplant).
- **[HYDRA-UMC-IOS-CONTROL](https://github.com/JuanenRac/HYDRA-UMC-IOS-CONTROL)** — iOS/iPadOS-Steuerungs-App (SwiftUI) mit Echtzeit-WebSocket-Synchronisierung; soll diesen Zwilling über HIL-BRIDGE steuern, als wäre er echte Hardware (geplant).

**Ebenfalls Teil des Ökosystems**

*Kern-Hardware & Plattform*
- **[HYDRA-UMC](https://github.com/JuanenRac/HYDRA-UMC)** — der Entwurf des Motherboards des Roboterarms: NVIDIA-Jetson-Orin-NX-Host + Dual-Core-STM32H757 (die CM5 bleibt der Pilot-Prüfstand), gedacht zur Koordination von bis zu 8 Werkzeugarmen über CAN-OTA/SPI-OTA (Firmware in einer frühen Phase; noch keine bestückte Platine).
- **[HYDRA-UMC-OS](https://github.com/JuanenRac/HYDRA-UMC-OS)** — reproduzierbare Raspberry-Pi-OS-Produktschicht für den CM5: schreibgeschützter Agent, validierte Konfiguration/Profile, WiFi-Ersteinrichtung.
- **[HYDRA-UMC-SDK](https://github.com/JuanenRac/HYDRA-UMC-SDK)** — der gemeinsame JSON-Schema-Vertrag und die Software-Auftragsschranke, gegen die jede Bridge ihre Befehle validiert (keine zertifizierte Sicherheitsfunktion).
- **[HYDRA-UMC-CONNECTOR-HUB](https://github.com/JuanenRac/HYDRA-UMC-CONNECTOR-HUB)** — deklaratives Adapter-Manifest-Register und Validator für Konnektoren externer Maschinen; erweitert die eigene Vertragsidee des SDK auf externe Maschinen, ohne die Industrie-Gateway-Projekte zu ersetzen.

*Kern-Backend & Clients*
- **[HYDRA-UMC-SERVER](https://github.com/JuanenRac/HYDRA-UMC-SERVER)** — das reale Headless-Backend (REST/WebSocket), mit dem jeder Steuerungsclient tatsächlich spricht.
- **[HYDRA-UMC-STUDIO](https://github.com/JuanenRac/HYDRA-UMC-STUDIO)** — Web-Steuerungs-Dashboard mit Echtzeit-3D-Visualisierung mehrerer Roboter.
- **[HYDRA-UMC-DSI](https://github.com/JuanenRac/HYDRA-UMC-DSI)** — native Touch-UI für das eingebaute 7"-DSI-Touchscreen, direkt auf dem CM5 eingebettet.
- **[HYDRA-UMC-BRIDGE-AMR](https://github.com/JuanenRac/HYDRA-UMC-BRIDGE-AMR)** — Koordinationsschranke für AGV-/AMR-Flotten über einen VDA-5050-MQTT-Publisher (nur gegen eine emulierte Flotte getestet).
- **[HYDRA-UMC-BRIDGE-CNC](https://github.com/JuanenRac/HYDRA-UMC-BRIDGE-CNC)** — High-Level-Koordinator für CNC-Zellen mit GRBL-Status-/Steuerbyte-Zugriff (nur gegen einen Emulator getestet).
- **[HYDRA-UMC-BRIDGE-DROIDS](https://github.com/JuanenRac/HYDRA-UMC-BRIDGE-DROIDS)** — Koordinationsschranke für laufende/humanoide Droiden, mit einem Boston-Dynamics-Spot-Befehlssender (nur gegen einen Emulator getestet).
- **[HYDRA-UMC-BRIDGE-LASER](https://github.com/JuanenRac/HYDRA-UMC-BRIDGE-LASER)** — Koordinator für Laserzellen, liest 3 Schlüssel-/Gehäuse-/Verriegelungs-GPIO-Signale (nur gegen einen simulierten Chip getestet; kann keinen Laser scharfschalten oder auslösen).
- **[HYDRA-UMC-BRIDGE-OPENPNP](https://github.com/JuanenRac/HYDRA-UMC-BRIDGE-OPENPNP)** — sicherer High-Level-Koordinator für den Leiterplattenfluss von OpenPnP Pick-and-Place.
- **[HYDRA-UMC-BRIDGE-PRINTER3D](https://github.com/JuanenRac/HYDRA-UMC-BRIDGE-PRINTER3D)** — sichere Koordinationsschranke für Moonraker/Klipper-3D-Drucker, mit echten gesicherten Job-Befehlen.
- **[HYDRA-UMC-BRIDGE-ROS2](https://github.com/JuanenRac/HYDRA-UMC-BRIDGE-ROS2)** — Koordinator mit einem träge importierten rclpy-ROS-2-Transport (noch nicht gegen eine ROS-2-Installation ausgeführt).
- **[HYDRA-UMC-BRIDGE-UAV](https://github.com/JuanenRac/HYDRA-UMC-BRIDGE-UAV)** — Koordinationsschranke für kameraausgestattete UAVs, mit einem MAVLink-Befehlssender (nur gegen einen Emulator getestet).

*URTC-Werkzeugplattform*
- **[URTC](https://github.com/JuanenRac/URTC)** — Firmware für die physische Universal-Robot-Tool-Controller-Platine, 25+ Werkzeugprofile über CAN-Bus.
- **[URTC-FLASHER](https://github.com/JuanenRac/URTC-FLASHER)** — Desktop-GUI-Flash-Tool für URTC-Platinen, CAN-OTA plus Full-Chip-SWD/JTAG.
- **[URTC-TESTER](https://github.com/JuanenRac/URTC-TESTER)** — Desktop-Live-CAN-Bus-Diagnosetool für URTC-Platinen, ein Panel pro Werkzeugprofil.
- **[URTC-WEB-STUDIO](https://github.com/JuanenRac/URTC-WEB-STUDIO)** — browserbasierte Alternative zu URTC-TESTER über die Web-Serial-API, ohne lokale Installation.
- **[URTC-GATEWAY](https://github.com/JuanenRac/URTC-GATEWAY)** — Gateway vor dem CAN-Bus von URTC: Liste erlaubter Kennungen, Ratenbegrenzung und Sitzungsschlüssel; Software auf dem Computer getestet, noch nicht an einem echten Bus.

*Vision-KI-Knoten (Hailo-8)*
- **[HYDRA-UMC-VISION-NODE](https://github.com/JuanenRac/HYDRA-UMC-VISION-NODE)** — Integrationsknoten für die Hailo-8-Vision-Pipeline, mit einer echten stufenweisen Hardware-Bereitschaftsprüfung.
- **[HYDRA-UMC-DETECTION-HEF](https://github.com/JuanenRac/HYDRA-UMC-DETECTION-HEF)** — echte Registry für kompilierte Modelle mit Hailo-Architektur-/Prüfsummen-Safe-Load-Verifizierung.
- **[HYDRA-UMC-VISION-STREAMER](https://github.com/JuanenRac/HYDRA-UMC-VISION-STREAMER)** — echter GStreamer-Pipeline- + MediaMTX-Konfigurationsgenerator mit einer echten HailoRT-Integrationsschranke.
- **[HYDRA-UMC-VISUAL-SERVOING-API](https://github.com/JuanenRac/HYDRA-UMC-VISUAL-SERVOING-API)** — Position-Based-Visual-Servoing-Korrekturgesetz mit Freigabe abhängig vom Zonenstatus; noch keine Posenschätzung per Kamera.
- **[HYDRA-UMC-SAFETY-ZONES](https://github.com/JuanenRac/HYDRA-UMC-SAFETY-ZONES)** — v0-Logik für Zonenverletzung, Kalibrierungsaktualität und E-STOP-Anforderung, die Objektpositionen aus einer Datei nimmt; kein Detektor speist sie, und noch kein physischer E-STOP ist angeschlossen.

*Kognitiver KI-Knoten (Hailo-10)*
- **[HYDRA-UMC-COGNITIVE-NODE](https://github.com/JuanenRac/HYDRA-UMC-COGNITIVE-NODE)** — Integrationsknoten für die Hailo-10-Cognitive-Pipeline (LLM-/VLA-/Sprach-Orchestrierung).
- **[HYDRA-UMC-VLA-ENGINE](https://github.com/JuanenRac/HYDRA-UMC-VLA-ENGINE)** — echte Aktions-Token-Kodierung/-Dekodierung und Trajektoriengenerierung für ein Vision-Language-Action-Modell.
- **[HYDRA-UMC-VOICE-UI](https://github.com/JuanenRac/HYDRA-UMC-VOICE-UI)** — echtes Sprach-Frontend (VAD + Intent-Parser) mit einem begrenzten, bestätigungsgesicherten Watch-Relay.
- **[HYDRA-UMC-SEMANTIC-PLANNER](https://github.com/JuanenRac/HYDRA-UMC-SEMANTIC-PLANNER)** — echte regelbasierte Aufgabenzerlegung und semantische Fehlerbehebung über MCU-Fehlercodes.
- **[HYDRA-UMC-DOCS-QA](https://github.com/JuanenRac/HYDRA-UMC-DOCS-QA)** — echte, nur auf der Standardbibliothek basierende TF-IDF-Dokumentensuche über die eigenen Markdown-Dokumente dieses Ökosystems.
- **[HYDRA-UMC-LOCAL-TECHNICIAN](https://github.com/JuanenRac/HYDRA-UMC-LOCAL-TECHNICIAN)** — lokaler, richtlinien-gesteuerter KI-Wartungstechniker für das Ökosystem selbst - beobachtet, diagnostiziert und schlägt Korrekturen vor; die zwei höchsten Risikostufen sind absichtlich noch nicht implementiert.

*Orchestrierung & Schwarm*
- **[HYDRA-UMC-ORCHESTRATOR](https://github.com/JuanenRac/HYDRA-UMC-ORCHESTRATOR)** — Integrationsknoten mit einem echten gRPC/Protobuf-Health-Report-Vertrag und einer Missions-Zustandsmaschine.
- **[HYDRA-UMC-JOB-DISPATCHER](https://github.com/JuanenRac/HYDRA-UMC-JOB-DISPATCHER)** — echte prioritätsbasierte Job-Queue mit Deduplizierung, über eine echte HTTP-API.
- **[HYDRA-UMC-NODE-HEALING](https://github.com/JuanenRac/HYDRA-UMC-NODE-HEALING)** — echter gRPC-basierter Flotten-Health-Watchdog mit Retry/Backoff und Identitäts-Mismatch-Erkennung.
- **[HYDRA-UMC-PATH-PLANNER-3D](https://github.com/JuanenRac/HYDRA-UMC-PATH-PLANNER-3D)** — echter RRT-basierter 3D-Pfadplaner mit echter Hindernis-/Arbeitsraum-Kollisionsvalidierung.
- **[HYDRA-UMC-SWARM-SYNC](https://github.com/JuanenRac/HYDRA-UMC-SWARM-SYNC)** — echte CRDT-LWW-Element-Map-Zustandssynchronisation, eigenschaftsgetestet auf Multi-Zellen-Konvergenz.

*Daten & Analytik*
- **[HYDRA-UMC-DATALAKE](https://github.com/JuanenRac/HYDRA-UMC-DATALAKE)** — echter sqlite3-gestützter Zeitreihenspeicher mit einer echten Ingest-/Abfrage-HTTP-API.
- **[HYDRA-UMC-ANOMALY-DETECTOR](https://github.com/JuanenRac/HYDRA-UMC-ANOMALY-DETECTOR)** — echter FFT- + statistischer Basislinien-Anomaliedetektor mit Drift-Überwachung.
- **[HYDRA-UMC-PRODUCTION-REPORTS](https://github.com/JuanenRac/HYDRA-UMC-PRODUCTION-REPORTS)** — echte OEE-/Verfügbarkeitsberechnung über den DATALAKE-Verlauf, mit reproduzierbarem CSV-Export.
- **[HYDRA-UMC-TELEMETRY-COLLECTOR](https://github.com/JuanenRac/HYDRA-UMC-TELEMETRY-COLLECTOR)** — echte CAN/WebSocket-Ingestion-Pipeline in DATALAKE, mit Sequenz-Deduplizierung.

*Industrie-Gateway*
- **[HYDRA-UMC-GATEWAY-INDUSTRIAL](https://github.com/JuanenRac/HYDRA-UMC-GATEWAY-INDUSTRIAL)** — Integrationsknoten, der zu Industrieprotokollen weiterleitet, mit einer echten Befehls-Allowlist-/Backpressure-Schicht.
- **[HYDRA-UMC-OPCUA-SERVER](https://github.com/JuanenRac/HYDRA-UMC-OPCUA-SERVER)** — echter OPC-UA-Adressraum, verifiziert mit einer echten Binärprotokoll-Client-Session.
- **[HYDRA-UMC-MQTT-BROKER](https://github.com/JuanenRac/HYDRA-UMC-MQTT-BROKER)** — echter MQTT-Broker mit optionaler Pro-Client-Authentifizierung und Topic-ACLs.
- **[HYDRA-UMC-MTCONNECT-ADAPTER](https://github.com/JuanenRac/HYDRA-UMC-MTCONNECT-ADAPTER)** — echte MTConnect-`/probe`- und `/current`-XML-Endpunkte mit Degraded-Mode-Ausgabe.

*Ergänzende Tools & Ökosystembetrieb*
- **[HYDRA-UMC-DASHBOARD-AI](https://github.com/JuanenRac/HYDRA-UMC-DASHBOARD-AI)** — Smart-Summaries- und Anomaly-Highlighting-Panels über DATALAKE/ANOMALY-DETECTOR, mit einem ehrlichen statistischen Fallback.
- **[HYDRA-UMC-TOOL-CLI](https://github.com/JuanenRac/HYDRA-UMC-TOOL-CLI)** — Flotten-CLI mit einem echten, stabilen Exit-Code-Vertrag, ein echter Live-Client der eigenen API von HYDRA-UMC-SERVER.
- **[HYDRA-UMC-WATCH](https://github.com/JuanenRac/HYDRA-UMC-WATCH)** — WearOS-Begleit-App mit haptischen Alarmmustern und einem Sprach-Relay zum gekoppelten Telefon (noch nicht auf einer physischen Uhr ausgeführt).
- **[URTC-SMART-RACK](https://github.com/JuanenRac/URTC-SMART-RACK)** — Firmware für ein Platinenmontagegestell mit echter Werkzeug-ID-Dekodierung und Smart-Idle-Vorheizlogik.
- **[URTC-VISION-TOOL](https://github.com/JuanenRac/URTC-VISION-TOOL)** — Firmware plus ein echter Python-Vision-Begleiter für einen Thermal-/RGB-Inspektionswerkzeugkopf.
- **[HYDRA-UMC-UPDATER](https://github.com/JuanenRac/HYDRA-UMC-UPDATER)** — administratives Desktop-Tool, das jedes Repository in diesem Ökosystem entdeckt, klont und aktualisiert.
- **[HYDRA-UMC-OS-REBUILDER](https://github.com/JuanenRac/HYDRA-UMC-OS-REBUILDER)** — Windows/Linux-Desktop-Tool, das ein flashbereites CM5-Image baut, vorgeladen mit den aktuellsten Versionen des Ökosystems, mit Ersteinrichtungs-Konfiguration für WLAN/Benutzer/SSH im Stil von Raspberry Pi Imager.
- **[HYDRA-UMC-OPS-AGENT](https://github.com/JuanenRac/HYDRA-UMC-OPS-AGENT)** — Wartungsvorfall-Koordinator: eine Edge-Rolle mit niedrigem Privileg sammelt einen bereinigten Inventar-/Gesundheits-Snapshot, eine Control-Plane-Rolle rendert ihn schreibgeschützt und bittet einen KI-Anbieter um einen Diagnosevorschlag - wendet nie einen Patch an und stellt nie etwas bereit.
- **[HYDRA-UMC-DEV-SERVER](https://github.com/JuanenRac/HYDRA-UMC-DEV-SERVER)** — reproduzierbarer Entwicklungshost (Raspberry Pi 5 / CM5), der den Quellcode des Ökosystems vorhält und begrenzte Build-/Test-Aufgaben über eine dauerhafte Warteschlange ausführt; eine dedizierte Entwicklerrolle, ausdrücklich kein operativer CM5.

## 📚 Dokumentation

Hier steht mehr:

* **[docs/CLI_REFERENCE.md](docs/CLI_REFERENCE.md)** — jeder `family-status`/`family-sync`/`serve`-Aufruf, echte Ausgabe aus einer gebauten Release-Binärdatei, die Exit-Code-Tabelle, und der `GET /family-status`/`GET /family-sync`/`GET /stats` HTTP-JSON-Vertrag.
* **[docs/COLLISION_PREDICTION.md](docs/COLLISION_PREDICTION.md)** — die Route der Kollisionsvorhersage: die Schalter, Anfrage und Antwort, die Statuscodes und die Grenzen.
* [Sicherheitsgrundlage des Ökosystems](https://github.com/JuanenRac/HYDRA-UMC-DOCS/blob/main/docs/SECURITY_BASELINE.md)
* [Bedrohungsmodell des Ökosystems](https://github.com/JuanenRac/HYDRA-UMC-DOCS/blob/main/docs/THREAT_MODEL.md)
* [Änderungsprotokoll dieses Repositorys](CHANGELOG.md)
* [Lizenz dieses Repositorys](LICENSE.md)

## 🤝 Mitwirken und Community

* Führe vor einem Pull Request `HYDRA_UMC_CI=1 py -3 tools/ci_validate.py` (oder `HYDRA_UMC_CI=1 python3 tools/ci_validate.py`) aus: Es muss `CI_VALIDATION=PASS` ausgeben. Führe dafür nicht `build.sh` oder `build.bat` aus; Bauen ist keine Prüfung.
* Die acht READMEs entstehen aus einer einzigen Quelle in HYDRA-UMC-DOCS; bearbeite sie nicht von Hand. Ändere die Quelle und schreibe sie mit `tools/make_readmes.py` neu.
* Behaupte in einer README nichts, was nicht gelaufen ist: Schreibe „simuliert“ oder „nicht auf Hardware erprobt“, wo das stimmt.
* Siehe [CONTRIBUTING.md](CONTRIBUTING.md), den [Verhaltenskodex](CODE_OF_CONDUCT.md), [SECURITY.md](SECURITY.md) und [SUPPORT.md](SUPPORT.md).

## 👤 AUTOR

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 LIZENZ

GPL-3.0-or-later - [LICENSE](LICENSE).
