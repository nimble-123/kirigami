# Konfiguration des Paritätstests

`abaplint.json` ist das Profil „clean“ aus
[mbtools/abaplint-clean-code](https://github.com/mbtools/abaplint-clean-code/blob/a4011b0f54c2b2c86c9c6753c2b600d4ca61d436/configs/clean/abaplint.json)
(Commit `a4011b0`, MIT), unverändert. `cargo xtask parity` setzt die
Sprachversion auf `v816` und behält nur die Regeln, die kirigami kennt;
abaplint liest das Ergebnis direkt, kirigami über `kirigami import`.
Ablauf und Ausnahmen: DESIGN Kap. 11.
