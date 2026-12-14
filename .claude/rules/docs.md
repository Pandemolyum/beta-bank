---
paths:
  - "docs/**"
---

# Writing docs

- Link to other files and sections whenever you mention them: relative Markdown links (`[FEATURES.md §5](../FEATURES.md#5-core-data-model-sketch)`), not bare names like "FEATURES.md §5".
- Section anchors follow GitHub's slug rules: lowercase, punctuation dropped, spaces to hyphens (`### 2.3 Data strategy` → `#23-data-strategy`). If you rename a heading, update the links that point to it.
- Link feature IDs (B1, T7, …) to their table in FEATURES.md §3 (`#3-features`) and open questions to §6.
- Link external sources rather than paraphrasing them without a URL.
- Bump "Last updated" when you change a doc.
