# licensing-reviewer memory

Index of what this reviewer has learned. One line per entry; details in sibling files if needed.

<!-- Add entries like: - Camptocamp license confirmed CC BY-SA 4.0 on YYYY-MM-DD (see FEATURES.md §2.1) -->

- [Shipped license notices gap](shipped-license-notices-gap.md) — the build ships only the notice of the sandbag tables; npm, Rust and Android notices are missing
- [Commons attribution fields](commons-attribution-fields.md) — author and license name are not enough for CC BY photos; check when photos are served or shown
- [Fixture data decisions](fixture-data-decisions.md) — horosvaz.cz tags, first-ascent names and mapper IDs in the test records: already judged
- [OSM table license decision](osm-table-license-decision.md) — `osm_object` has no license column on purpose; what to check when other sources, an API or exports arrive
- [OpenBeta import decisions](openbeta-import-decisions.md) — table licenses, matches are ODbL; what to check when user records, manual joins or OSM write-back arrive
- [Read API decisions](read-api-decisions.md) — answers and `tree_link` are ODbL; pitch times fixed; what to check for user records, write-back, a public server
- [App screens decisions](app-screens-decisions.md) — attribution and sources on the pages, `fixtures/api/` is MIT; low finding about pitch links; what to check for photos, user records, packs
