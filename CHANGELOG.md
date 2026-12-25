# Changelog

## [0.7.1](https://github.com/nimble-123/kirigami/compare/v0.7.0...v0.7.1) (2026-12-25)


### Fixes

* **cli:** warn about an unusable cache folder and share rule helpers ([#169](https://github.com/nimble-123/kirigami/issues/169)) ([1576a9d](https://github.com/nimble-123/kirigami/commit/1576a9d0d63b2c304acd97ce959e3569effc46c3985288de3bd82b5ab2d1c76d))

## [0.7.0](https://github.com/nimble-123/kirigami/compare/v0.6.0...v0.7.0) (2026-12-18)


### Features

* **engine:** reference static member access and list every AUTHORITY-CHECK in the model ([#163](https://github.com/nimble-123/kirigami/issues/163)) ([7f3ddcb](https://github.com/nimble-123/kirigami/commit/7f3ddcbbbaef41a3ed86d9c1daf685180de82366e5868d8800a6feab9f9a8dca))


### Fixes

* **engine:** find more database writes, DCL rule kinds and dynamic RFC destinations ([#159](https://github.com/nimble-123/kirigami/issues/159)) ([51b4707](https://github.com/nimble-123/kirigami/commit/51b4707413a2449d384ee17747ad77026e6c67f283fd1c9546db4da9680b3127))

## [0.6.0](https://github.com/nimble-123/kirigami/compare/v0.5.0...v0.6.0) (2026-12-18)


### Features

* **engine:** check object_naming for every object type abaplint knows ([#154](https://github.com/nimble-123/kirigami/issues/154)) ([a538c1d](https://github.com/nimble-123/kirigami/commit/a538c1d4d8b73b084775b2498817098f1b5df6b26fac763d6237a7b21e807c23))

## [0.5.0](https://github.com/nimble-123/kirigami/compare/v0.4.0...v0.5.0) (2026-12-17)


### Features

* kirigami model, a machine-readable project model ([#151](https://github.com/nimble-123/kirigami/issues/151)) ([13c3df1](https://github.com/nimble-123/kirigami/commit/13c3df17c558c9faccad218391b244aeba453522395a8b3b02d6d0e090e69dba))


### Fixes

* close the gaps found when switching from abaplint ([#139](https://github.com/nimble-123/kirigami/issues/139)) ([4086585](https://github.com/nimble-123/kirigami/commit/4086585300cdeed9220f5136088b6ebd4018cfc93005db7c0c59ffee6616f08a))

## [0.4.0](https://github.com/nimble-123/kirigami/compare/v0.3.0...v0.4.0) (2026-12-16)


### Features

* **parser:** expand macros like abaplint ([#122](https://github.com/nimble-123/kirigami/issues/122)) ([09ce79b](https://github.com/nimble-123/kirigami/commit/09ce79b7f8b8865dca2030507b62b390d6d0f00588ab57fb4ebd9d44b58b16df))
* **vscode:** show the logo in the status bar and lint the whole workspace on demand ([#119](https://github.com/nimble-123/kirigami/issues/119)) ([0983f4d](https://github.com/nimble-123/kirigami/commit/0983f4d295ed50c905a7286368140049c7d32d64f5cf901e6ec89cf5ab8c8bdb))


### Fixes

* **parser:** accept all COMMIT ENTITIES forms and CONVERT KEY OF ([#120](https://github.com/nimble-123/kirigami/issues/120)) ([fa154e5](https://github.com/nimble-123/kirigami/commit/fa154e5f65f3157c9de99b8574d1cfe4ab2424ff58bf8177c870275ee17a1990))
* **parser:** close gaps found in the ABAP keyword documentation examples ([#123](https://github.com/nimble-123/kirigami/issues/123)) ([590a30a](https://github.com/nimble-123/kirigami/commit/590a30a5c1e268de5612224db54aca546f2260a0460e27a4af8903ddd63e2c4c))

## [0.3.0](https://github.com/nimble-123/kirigami/compare/v0.2.0...v0.3.0) (2026-12-16)


### Features

* **rules:** add 7bit_ascii, ABAP Doc and test attribute rules (wave 6a) ([#111](https://github.com/nimble-123/kirigami/issues/111)) ([4b25350](https://github.com/nimble-123/kirigami/commit/4b25350682a2bd8eeb791992e2accd674bb443d2e6e1ac8b56374ece83dfe592))
* **rules:** add check_subrc, chain and structure rules (wave 6b) ([#113](https://github.com/nimble-123/kirigami/issues/113)) ([9c5ed42](https://github.com/nimble-123/kirigami/commit/9c5ed4224678f1fede6478f0bf45cec813ec6d20d7c2ac177027e877c46b4d8a))
* **rules:** add constant_classes, no_prefixes and expand_macros (wave 3e) ([#98](https://github.com/nimble-123/kirigami/issues/98)) ([0c1cfbb](https://github.com/nimble-123/kirigami/commit/0c1cfbb98459e8b82d0bceb00dfed0e7c8f6bd6fdc71963618a1a85bdb955e21))
* **rules:** add definition, move and configurable rules (wave 6c) ([#114](https://github.com/nimble-123/kirigami/issues/114)) ([805f58b](https://github.com/nimble-123/kirigami/commit/805f58bfc3e45ef39c1e62ac4fb83daf94a69788300f4829d466611d13bed54c))
* **rules:** add eight styleguide rules (wave 3c) ([#96](https://github.com/nimble-123/kirigami/issues/96)) ([3221391](https://github.com/nimble-123/kirigami/commit/3221391e105f9d2096bc9436c5397cd46e660008f2fdc682faa2e0d99f089387))
* **rules:** add event, typing and duplicate rules (wave 6d) ([#115](https://github.com/nimble-123/kirigami/issues/115)) ([9c3cf04](https://github.com/nimble-123/kirigami/commit/9c3cf04199d715d9e3bafba9a4e9647fea6eafe5ef2255211fffdac54b937f85))
* **rules:** add five styleguide rules (wave 3d) ([#97](https://github.com/nimble-123/kirigami/issues/97)) ([5ef09ee](https://github.com/nimble-123/kirigami/commit/5ef09eeb38498a58756e31dbccc987bd3a51d3d8cda325d16f404f3bf4c362e5))
* **rules:** add keep_single_parameter_on_one_line and align_parameters (wave 3g) ([#102](https://github.com/nimble-123/kirigami/issues/102)) ([709347c](https://github.com/nimble-123/kirigami/commit/709347c55dd633aa17018851e7ed4cc341d221d24d92153674d06b4878810493))
* **rules:** add nine whitespace rules (wave 4a) ([#107](https://github.com/nimble-123/kirigami/issues/107)) ([42f9ff4](https://github.com/nimble-123/kirigami/commit/42f9ff4ca1ebd56514b9814b3dddb75133d1ecfed445ddc34590f3b42c372f98))
* **rules:** add parser_missing_space and bdef_check_syntax (wave 2b) ([#92](https://github.com/nimble-123/kirigami/issues/92)) ([3d2d412](https://github.com/nimble-123/kirigami/commit/3d2d412eed78fc5618eba2697f3c3d169eb434b00a250d5dbcf1153ad1452ec2))
* **rules:** add performance, security and upport rules (wave 5) ([#110](https://github.com/nimble-123/kirigami/issues/110)) ([9513b95](https://github.com/nimble-123/kirigami/commit/9513b95dad32d4dfcb6c8aea7f9a66f50f175df3337a0cc3ebff55cbdfc1018f))
* **rules:** add prefix_is_current_class and keyword_case (wave 3f) ([#99](https://github.com/nimble-123/kirigami/issues/99)) ([0a6c626](https://github.com/nimble-123/kirigami/commit/0a6c626e14350f0587a6010390bfeb4041bb9367d3b06cec119e4db33b2b8f19))
* **rules:** add seven styleguide rules (wave 3b) ([#95](https://github.com/nimble-123/kirigami/issues/95)) ([47535fe](https://github.com/nimble-123/kirigami/commit/47535fe6672a455a70858b8d2d5fdc0a3aee529565d450c723365dfe152a47b3))
* **rules:** add symbol table with unused_variables and unused_types ([#117](https://github.com/nimble-123/kirigami/issues/117)) ([08c3cb9](https://github.com/nimble-123/kirigami/commit/08c3cb906c7d409ca61d72b55f76476dfffd61b018641c810f0bf9d89978b2d3))
* **rules:** add ten styleguide rules (wave 3a) ([#94](https://github.com/nimble-123/kirigami/issues/94)) ([d980a29](https://github.com/nimble-123/kirigami/commit/d980a29582ffbb4a98653952714b882fbbd7f0391de9fea239e7134d77653078))
* **rules:** add the last three whitespace rules (wave 4c) ([#109](https://github.com/nimble-123/kirigami/issues/109)) ([f240c24](https://github.com/nimble-123/kirigami/commit/f240c248cc8159f73b65df4a4a901d007e91928dfa0b5a615393770e4d2974a3))
* **rules:** add the twelve naming rules (wave 4b) ([#108](https://github.com/nimble-123/kirigami/issues/108)) ([77877fa](https://github.com/nimble-123/kirigami/commit/77877fa1b12a57ecdbc6fa026cd221eaeb19d7a0fb16adefa91af4f8352dc51d))
* **rules:** add twelve syntax rules (wave 2a) ([#90](https://github.com/nimble-123/kirigami/issues/90)) ([d04801d](https://github.com/nimble-123/kirigami/commit/d04801d5c37a278a4c6c3ecb76c8d60340911698ef711ea9bc22ee0ea02808b0))
* **rules:** add type analysis, data flow and the remaining rules ([#118](https://github.com/nimble-123/kirigami/issues/118)) ([af5eb88](https://github.com/nimble-123/kirigami/commit/af5eb88f419812c9b1e660ca54479070712f630531b67f36dfef8fe63d5fdf18))
* **rules:** add xml_consistency (wave 2c) ([#93](https://github.com/nimble-123/kirigami/issues/93)) ([aa8c527](https://github.com/nimble-123/kirigami/commit/aa8c52785586bfa301ad16946d91af7e066ee0e93b0a204d1f4f2f9ba0f4bb45))
* **rules:** port the remaining rules without type analysis ([#116](https://github.com/nimble-123/kirigami/issues/116)) ([7d42b9c](https://github.com/nimble-123/kirigami/commit/7d42b9cf58ff94dbc6ac1e60ef4dc36a267664a5bc7ded31ff63351fbbf71a3b))
* **vscode:** status bar item with hover, unit and end-to-end tests ([#106](https://github.com/nimble-123/kirigami/issues/106)) ([b5f2f7b](https://github.com/nimble-123/kirigami/commit/b5f2f7b3d039e9d190cd3bf47c36182b64624cdf89bc6e5abf7e1b3f71c65e8f))


### Fixes

* **vscode:** start the language server without the rejected --stdio argument ([#104](https://github.com/nimble-123/kirigami/issues/104)) ([6ed333b](https://github.com/nimble-123/kirigami/commit/6ed333bd2a79a07880c12950a4ffc22c614052e317edc1adfd2f8d6c4115179c))

## [0.2.0](https://github.com/nimble-123/kirigami/compare/v0.1.0...v0.2.0) (2026-12-15)


### Features

* **rules:** add all rules of the clean profile (wave 1) ([#88](https://github.com/nimble-123/kirigami/issues/88)) ([7486584](https://github.com/nimble-123/kirigami/commit/74865849e006f0109d7ca71da67cab207324e6b2fbabc37338c3f93376ccdb5e))
* **site:** website on GitHub Pages with a WebAssembly playground ([#81](https://github.com/nimble-123/kirigami/issues/81)) ([c3e34c5](https://github.com/nimble-123/kirigami/commit/c3e34c5d341abdf96524c4239b2ab05a54789bff9d75f5bd6b10488d855dd66b))
* **xtask:** run parity also with every rule at abaplint's defaults ([#89](https://github.com/nimble-123/kirigami/issues/89)) ([38510c9](https://github.com/nimble-123/kirigami/commit/38510c99ce66a14a216d4757aa4a4e5092955ec5e155ca5430a252f34a11fa59))


### Fixes

* **vscode:** unique display name for the Marketplace ([#85](https://github.com/nimble-123/kirigami/issues/85)) ([174d724](https://github.com/nimble-123/kirigami/commit/174d724e4fff6813f022786a51ef86f5c39b13054eeb7623355342a432f3aa5c))

## 0.1.0 (2026-12-15)


### Features

* **action:** GitHub Action mit Annotationen ([#55](https://github.com/nimble-123/kirigami/issues/55)) ([b429e60](https://github.com/nimble-123/kirigami/commit/b429e60c86eb3938953262bf72575b03f50964d25860bfcb07882e444b56e058))
* **cli:** kirigami fix und Ausgaben github und agent ([#47](https://github.com/nimble-123/kirigami/issues/47)) ([55d8a19](https://github.com/nimble-123/kirigami/commit/55d8a19ec0d075a9395e34941d66a6e53a877b6c16efc8b07c0f9322582ed6d4))
* **engine:** Engine, Konfiguration, Profile und Ausgaben ([#34](https://github.com/nimble-123/kirigami/issues/34)) ([b0a84d7](https://github.com/nimble-123/kirigami/commit/b0a84d743991d9876b5b52ea833909cd77d93dee46348f32add6c97f1c8a43f5))
* **engine:** kirigami import und Git-Abhängigkeiten ([#48](https://github.com/nimble-123/kirigami/issues/48)) ([414b0cf](https://github.com/nimble-123/kirigami/commit/414b0cf96d3298ccc2f078834acaa841c30428e65e44caab8917c387624e3f87))
* **lsp:** Language Server kirigami --lsp ([#49](https://github.com/nimble-123/kirigami/issues/49)) ([8db8d86](https://github.com/nimble-123/kirigami/commit/8db8d860d3f4c7c62a07dd73d1895004f2519c261b9a02da2ebc17921f1b17dc))
* **mcp:** MCP-Server kirigami --mcp ([#51](https://github.com/nimble-123/kirigami/issues/51)) ([06520b3](https://github.com/nimble-123/kirigami/commit/06520b37cc4f51b147840c5d8961e67400691a7b9bc7f189d00c7e6df9c2aa83))
* **parser:** ABAP-Parser mit verlustfreiem Syntaxbaum ([#22](https://github.com/nimble-123/kirigami/issues/22)) ([96ccdf3](https://github.com/nimble-123/kirigami/commit/96ccdf306a083611c8ab902bbae81ca045b8c4e34d977ea20227d363371f6629))
* **parser:** Parser für die CDS-Familie ([#23](https://github.com/nimble-123/kirigami/issues/23)) ([c2eccb3](https://github.com/nimble-123/kirigami/commit/c2eccb3f0c44e70632d714fd26084a91f5a948ae34d87299257e9dab00cb0b53))
* **parser:** typisierte Knoten für Regeln ([#24](https://github.com/nimble-123/kirigami/issues/24)) ([443d6f9](https://github.com/nimble-123/kirigami/commit/443d6f9fae43ffe8251d2b1ce90be601e7bfe0cfac92a244eb44cde06eb0b975))
* **rules:** implement_methods und unreachable_code ([#36](https://github.com/nimble-123/kirigami/issues/36)) ([b24e19a](https://github.com/nimble-123/kirigami/commit/b24e19a205b760daede40a30295b8f9c79dc2cf985921270f5531502158d72f1))
* **rules:** Syntax-, Stil- und Clean-ABAP-Regeln der ersten Version ([#35](https://github.com/nimble-123/kirigami/issues/35)) ([645d5f1](https://github.com/nimble-123/kirigami/commit/645d5f15053d55a6c02f666c882c10e05d3ec812d4847eea4cd871c152117146))
* **syntax:** Workspace und abap-syntax mit verlustfreien Lexern für ABAP und CDS ([#10](https://github.com/nimble-123/kirigami/issues/10)) ([46eb37f](https://github.com/nimble-123/kirigami/commit/46eb37f4296926b5001b92fbf117bfb665e4e3b7eb95d9bc3bd65c3d9b996975))
* **vscode:** VS Code Extension auf Basis des Language Servers ([#50](https://github.com/nimble-123/kirigami/issues/50)) ([886e5d5](https://github.com/nimble-123/kirigami/commit/886e5d569d1d01b8d50253b9ef757a893ce135ce56aa9d5aa21527a67e5ed647))
* **xtask:** corpus lint mit Profil all in der CI ([#37](https://github.com/nimble-123/kirigami/issues/37)) ([c0e1134](https://github.com/nimble-123/kirigami/commit/c0e1134a6e95fbb515493fbe4eba3a6b4032fa185506d3ba8ad04026423c18dc))
* **xtask:** Paritätstest gegen abaplint ([#64](https://github.com/nimble-123/kirigami/issues/64)) ([e1386d5](https://github.com/nimble-123/kirigami/commit/e1386d5b002cef20201897352d2afc1fdaff0be8e2b5859e975a71a162357635))


### Fixes

* **parser:** Lücken aus den Regeltests ([#65](https://github.com/nimble-123/kirigami/issues/65)) ([af648e7](https://github.com/nimble-123/kirigami/commit/af648e7ff95c902ebd1b6e2a92d4e0fb5a9706d0323d5f85cafbcbd0f7edfc74))


### Performance

* performance baseline with cargo xtask bench ([#66](https://github.com/nimble-123/kirigami/issues/66)) ([df0f99a](https://github.com/nimble-123/kirigami/commit/df0f99a3f1b334c443dad8f89e19c3f6a113ca6f9d0ae32a4f5952d56327a51b))
