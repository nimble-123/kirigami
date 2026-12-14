# Öffentlicher Test-Korpus: Kandidaten

Stand 2026-12-14. Grundlage für das spätere `corpus/manifest.toml` (gepinnte Commits, SPDX-Lizenz je Repo, nie eingecheckt; Vorbild origami). Kundencode gehört nicht hierher, siehe DESIGN Kap. 11.

Spalte **Art**: *modern* = RAP, CDS, ABAP Cloud; *klassisch* = Reports, Dynpros, Funktionsgruppen, älteres OO.

## Aus origamis Korpus (gesetzt)
| Repo | Lizenz | Art |
|---|---|---|
| abapGit/abapGit | MIT | klassisch |
| SAP-samples/abap-platform-refscen-flight (Branch ABAP-platform-cloud) | Apache-2.0 | modern |
| SAP-samples/abap-cheat-sheets | Apache-2.0 | modern |
| open-abap/open-abap | MIT | klassisch |
| sbcgua/ajson | MIT | klassisch |
| abap2xlsx/abap2xlsx | Apache-2.0 | klassisch |
| abap2xlsx/demos | Apache-2.0 | klassisch |
| ABAP-SDK-for-Azure (siehe origami-Manifest) | siehe Manifest | klassisch |

## SAP-samples (RAP und CDS), von Nils genannt
| Repo | Lizenz | Art |
|---|---|---|
| SAP-samples/cloud-abap-rap | Apache-2.0 | modern |
| SAP-samples/abap-platform-rap110 | Apache-2.0 | modern |
| SAP-samples/abap-platform-rap-opensap | Apache-2.0 | modern |

## Weitere SAP-samples (alle Apache-2.0)
abap-platform-rap100, abap-platform-rap630, abap-platform-rap630-ext, abap-platform-rap640, abap-platform-rap-workshops, abap-platform-application-jobs, abap-platform-reuse-services, abap-platform-bgpf-appl-log-events-side-effects, abap-partner-reference-application, abap-platform-refscen-flight-soap-client, abap-platform-refscen-flight-soap-server, gateway-odata-v4, abap-oo-basics, abap-file-uploader, abap-alv-google-upload-sheet (klassisch, ALV), abap-platform-jak, abap-platform-yy, s4hana-gcts-badi.

## Aus abaplints Regressionslauf (Auswahl, Lizenz je Repo noch prüfen)
Diese Repos bringen meist eine eigene `abaplint.json` mit und eignen sich deshalb für den Paritätstest (G1) und den Import-Befehl (FR-04a): abap2UI5/abap2UI5, ABAP-Logger/ABAP-Logger, abap-openapi/abap-openapi, SAP/abap-file-formats, larshp/abapOpenChecks, heliconialabs/abap-opentelemetry, open-abap/open-abap-core, open-abap/open-abap-rap, open-abap/open-abap-cds, Marc-Bernard-Tools/MBT-Base, exercism/abap. Die vollständige Liste (rund 70 Repos) steht in abaplints `.github/regression/run.js`.

## Kriterien für die Aufnahme
- Lizenz erlaubt Nutzung und Weitergabe von Testergebnissen (MIT, Apache-2.0, BSD).
- abapGit-Format.
- Ausgewogen zwischen modern und klassisch; CDS-, BDEF- und Dynpro-Anteile ausdrücklich abdecken.
