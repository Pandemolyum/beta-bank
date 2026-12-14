---
name: check-source-license
description: Research a candidate climbing data source's current data license and API terms, then record the findings in docs/FEATURES.md §2. Use before writing any importer for a new or unverified source.
argument-hint: "<source name or URL>"
---

Verify the licensing of `$ARGUMENTS` as a data source for Beta Bank.

1. Read `docs/FEATURES.md` §2 to see what's already recorded about it.
2. Find primary sources: the site's own license/terms/API pages, and its open-source repo if any. Don't rely on third-party summaries.
3. Determine separately: data license (and exact CC variant/version), photo license, code license, API access terms (keys, rate limits, bulk use, caching), and attribution requirements.
4. Assess compatibility with our ODbL route database and write-back to OSM. Flag NC, ND, or share-alike conflicts.
5. Update the source's row in FEATURES.md §2.1 or §2.2 with findings, links, and today's date. Remove "Not verified" only if confirmed from a primary source.
6. Summarize: usable / usable with conditions / do not use, and why.
