---
name: commons-attribution-fields
description: What a screen or pack must show for a Commons photo beyond author and license name. Open since the phase-0b records review; check at steps 7, 8, 10, 11 and 12.
metadata:
  type: project
---

`Photo` in beta-core has typed fields only for the author (`Artist`) and the license (`LicenseShortName`). The rest of what CC BY / CC BY-SA needs stays in `info.original`. Reported 2026-12-23 as "fix before release", because nothing shows photos yet.

**Why:** CC licenses also ask for the license link (`LicenseUrl`), a link to the source, a note if the image was changed (we resize), and the credit text that the author asks for (`Attribution`, which can differ from `Artist`). Public-domain files can lack `LicenseUrl`. Description text on Commons file pages is CC BY-SA 4.0 even if the photo is CC0.

**How to apply:** Check that API responses and region packs do not drop `original` or these values, and that the photo credit in the UI uses them. `Artist` is HTML and can be markup without text, so check it for emptiness after converting to plain text. Related: [[shipped-license-notices-gap]].
