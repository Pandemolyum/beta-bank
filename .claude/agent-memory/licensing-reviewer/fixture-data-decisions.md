---
name: fixture-data-decisions
description: Judgments on third-party content inside the real test records (horosvaz.cz tags, first-ascent names, OpenBeta descriptions), so they are not re-argued each review.
metadata:
  type: project
---

Reviewed 2026-12-23 in commit 2bffd25. None of these blocked the merge.

- OSM node 13894159167 has `source=horosvaz.cz`, `website` and `ref:chs`. We took it from OSM under the ODbL, and horosvaz.cz is not on the banned list. Whether that import into OSM had permission was not checked.
- First-ascent names in OpenBeta records are names of real people. They are public route facts under CC0, and the tests use one of them.
- Mapper `user`, `uid` and `changeset` are absent from `fixtures/osm/`.

**Why:** the reviewer cannot reach the network, so upstream permissions stay unverified unless someone checks them.

**How to apply:** Do not raise these again for the same records. Do check new fixtures for mapper identities, and never accept a fixture fetched directly from horosvaz.cz without a license check.
