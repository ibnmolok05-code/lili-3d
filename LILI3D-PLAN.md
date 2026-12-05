# Lili3D build plan and state (for continuation across runs)

Task: todo-01M91WFCXHCXXTVR4XBKMHK8WZ. Parent: agent-01M8P9H440CB7P0DR7AA881AFT (report via tools agent_message send).
Wake: wakeschedule-01M91X4CW65HB4TQQGT8PQJP1H (every 30 min) — delete when done.

## Ground rules / environment
- Workspace box: 1 CPU, 1.9 GB RAM, bash calls capped at ~120 s, no background processes survive a call.
  Build in chunks: `cd ~/lili-3d && export PATH="$HOME/.cargo/bin:$PATH" && timeout 112 cargo check -p sketcraft-cli > ~/build-logs/check.log 2>&1; echo exit=$?; tail -2 ~/build-logs/check.log`
  exit=124 means still compiling; SIGKILL means OOM (mitigated by .cargo/config.toml profile overrides, DO NOT COMMIT that file).
- Rust 1.100.1 at ~/.cargo/bin. wasm32 target installed. wasm-bindgen-cli 0.2.129 needed for web build (try cargo-binstall prebuilt).
- Git: repo ~/lili-3d, branch main. Push: `git push https://github.com/ibnmolok05-code/lili-3d.git main`
  Auth: credential helper already configured in repo local config, reads /home/sandbox/.vault/github-liliapps-token-df5812/password (vault write-file for 'GitHub Liliapps token'; re-fetch if file gone; NEVER print the token). gh CLI does NOT work with this token; use git/curl with auth header.
  Safety rule: do NOT add/remove/rename git remotes; push/fetch by explicit URL only.
- Family sources downloaded at ~/family/ (lili-interop, lilikeys, lili-bim, lilicad, lilibuilding, lili-photo; tarballs *.tgz).

## Key facts
- Upstream: NakaSato/sketcraft dev 1e989de, MIT OR Apache-2.0. Private repo main = a1d91fe seeded from it.
- lili-interop (~/family/lili-interop): argv contract, exit codes, handoff envelopes, .lili project (Kind::Model fits), fonts.index.json (families/weights/axes/embedding rights), license check_key_for, presets, sig/hash. Pin: git tag v0.1.4 (README) — check latest tag.
- LiliKeys (~/family/lilikeys/products.json): add lili3d entry. APPROVED: prefix L3D1, tiers personal/studio/edu, status placeholder until first release.
- Lili BIM (~/family/lili-bim): reads+writes IFC (crates/core/src/ifc.rs + ifc/ dir; IFC2X3 + IFC4X3). Assistant crate pattern at lili-bim/crates/assistant (chat + tools + seal).
- sketcraft io: crates/io/src/formats.rs registry (add a row = UI/CLI/web pickers update); export dispatcher crates/io/src/lib.rs `export_with_parts` match on Format; export_mesh_at(body, quality) -> Mesh for mesh exports; STEP/IGES via kernel.
- Curic Studio (proprietary, DO NOT COPY): equivalents to build: Chalkline, Trowel, DIO 2 (draw in object), Stretch, Extend, Section, Section View, Make2D. Behavior research: curic.io catalog + forums.sketchup.com doc threads (DIO 2: forums.sketchup.com/t/curic-dio-2-documentation/310864).
- MCP assistant requirement: edits made on a COPY, applied to original only after approval. Mirror lili-bim assistant conventions. Build this LAST.

## Decisions made
- LiliKeys prefix L3D1 approved by parent (2026-12-05).
- IFC bridge is the priority integration (parent): Lili3D writes IFC, Lili BIM reads it; prove end to end.
- Windows verification impossible locally; use GitHub Actions CI (to set up) for windows/linux/web builds + artifacts/screenshots. Check Actions quota on account.

## Plan order
1. [IN PROGRESS] cargo check -p sketcraft-cli green locally (deps rebuilding at O0 after .cargo/config.toml override).
2. IFC writer crate (crates/ifc or in io): IFC2X3+IFC4 Part 21 writer, solids -> IfcFacetedBrep/IfcExtrudedAreaSolid, IfcBuildingElementProxy + storey/container hooks; Format::Ifc row in formats.rs; export command; unit tests parse-back; validate against lili-bim reader expectations (fixtures from ~/family/lili-bim/crates/core/tests ifc_*).
3. lili-interop adapter crate (thin): argv (--open/--project/--handoff/--lang/--theme...), exit codes, .lili sidecar, license gate check_key_for("L3D1"), fonts.index.json consumption.
4. Branding: sketcraft -> Lili3D user-visible rename (keep sketcraft crate names? decide: user-visible strings, window title, app id, .sc format stays for compat + .lili sidecar).
5. Font pickers family/weight + OpenType features + variable axes + VF marker in Text/Dimension tools, reading LILIFONTS index.
6. Curic equivalents: engine commands + UI tools.
7. MCP assistant copy-then-approve flow.
8. build.cmd (CRLF) + .gitattributes (`*.cmd text eol=crlf` + working-tree-encoding for it).
9. CI workflow (GitHub Actions): linux+windows check/build/test, wasm web build, artifacts; use for Windows + web verification screenshots.
10. Live shared model (Revit-style links): evaluate design_link.rs/component_link.rs; design on .lili assets + IFC round trip.
11. Defect list; push all; final report.

## Log
- 03:18-03:36 run 1: repo verified+cloned; vault token ok; family repos studied; prefix approved; deps fetched; OOM found+mitigated; plan written.

## Run 1 additions
- CI is OFF at account level (Actions disabled, HTTP 422). Write workflows anyway as UNTESTED; verify self-contained crates locally; full app build unverified locally (cadmpeg-ir, 185k lines, cannot compile in 120 s windows; also OOM at opt-level 2).
- Curic research saved: ~/research/curic-dio2-doc.txt (DIO2 + OI + Trowel + Chalkline details), ~/research/curic-stretch-doc.txt (full Stretch doc). Stretch thread 318128, DIO2 thread 310864.
- Curic behavior summary:
  * DIO 2: draw (line/rect/circle/arc/polyline) inside objects across group/component boundaries; SnapDims offsets; 2D/3D mode; Get Object (CTRL+click); Object Info overlay.
  * Trowel: push/pull + solid ops in one, any context: pick face -> push/pull with union/subtract (TAB reverses), Create New Object, Create Thickness, Enable Offset, Select Border/Hole (SHIFT+click), Filter Face/Loop on edges.
  * Chalkline: from an edge, draw parallel offset line(s) on the face; double-line mode (CTRL), angle mode (click-drag from a point), multiply/divide VCB input.
  * Stretch: move-based stretch disregarding group hierarchy; Select / Face Bounds / Box Bounds tools; filters for groups/faces/edges/vertices; Make Unique option; preselection support.
  * Extend, Section, Section View, Make2D: no detailed public doc found yet - propose behavior: Extend = extend edges/faces along their direction to meet nearest face; Section = live section-cut planes generating section geometry (fill/edges) through solids; Section View = align camera to a section plane, parallel projection, manage per-section scenes; Make2D = hidden-line flatten of model from current view to 2D edges on a plane. Confirm against curic.io pages when reachable.
- IFC writer: design ready. Slot: crates/io/src/formats.rs registry row + Format enum + export_with_parts match + engine command (see how STL/STEP are wired). New self-contained crate crates/ifc (no heavy deps) so it checks fast locally.

## Run 2 log
- crates/ifc written + 9 tests green. Pushed 47cbc76 (IFC crate, io wiring, build.cmd, .gitattributes, Cargo.lock).
- LiliKeys: lili3d registered in lilikeys products.json (commit fc10c25, prefix L3D1, placeholder, tiers personal/studio/edu).
- Verified against Lili BIM reader (~/family/lili-bim/crates/core/src/import.rs): it reads IFCFACETEDBREP + IFCTRIANGULATEDFACESET + IFCBUILDINGELEMENTPROXY - our exact output vocabulary. Fixed 2x3 proxy to write .ELEMENT. composition type (BIM fixture style).
- io/engine wiring (Format::Ifc4/Ifc2x3, formats.rs row, file.export docs) is written but NOT locally verifiable (cadmpeg-ir). Review carefully.
- Next: sample IFC file eyeball; interop adapter crate; fonts pickers; Curic commands; MCP assistant; CI workflow files (untested); branding; defect list.
- Run 2 continued: vendor/lili-interop v0.1.13 (28 files, sync tool digest) + crates/lili adapter (11 tests) + crates/studio geometry cores (16 tests: chalkline/stretch/extend/section/make2d). Pushed 7890b4a.
- PARENT FONT DECISION (received run 2, applies): bundle Cairo (default Arabic fallback) + Noto Naskh Arabic (serif/body), both OFL, with license + provenance files, registered in the family font catalog (NOT a private assets folder). Reference implementation: lilidocument (harfrust + unicode-bidi + script fallback; ~/family snapshot lacks it - fetched to /tmp/ldoc). lilidocument pattern: assets/fonts/<Family>/<File>.ttf + OFL.txt per family + ATTRIBUTION.md table. NEXT RUN: fetch Cairo + Noto Naskh Arabic (Google Fonts OFL), add with OFL.txt + ATTRIBUTION row, register in interop FontIndex path, wire egui fallback chain (Arabic script fallback), verify Arabic rendering on Linux + web.

## Run 3 log
- lili-ui-text crate (bidi for widgets) built, 11 tests green, pushed 3078c981 then 96cc0289.
- Found ui-egui/src/bidi.rs already had a proven bidi module (visual/screen_order/visual_template/has_rtl, mirroring, placeholders, 6 tests, 18 call sites) - absorbed it into lili-ui-text and made ui-egui/src/bidi.rs a re-export; unicode-bidi dep dropped from ui-egui.
- Widget rule in crate docs: visual() returns display order (runs reordered, letters reading order), never reorder again; screen_order() for painters with no shaper.
- egui probe in ~/egui-arabic-probe proves egui shapes Arabic but does not reorder (picture sent).
- BLOCKED locally: cannot build ui-egui/app (cadmpeg-ir), so in-app proof of the wiring must happen where the app builds.
- NEXT: parent decision on moving crate into lili-interop as crates/lili-ui-text; then Arabic font bundling (Cairo + Noto Naskh Arabic, OFL, catalog), then Trowel + DIO 2 kernel commands, then studio->UI wiring, MCP last.
