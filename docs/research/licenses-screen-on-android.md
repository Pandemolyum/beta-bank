# Licenses Screen: Links to Files Inside the App on Android

*   **Last updated:** 2026-12-26
*   **Status:** Research for a later step. Read in the source of Capacitor 9.2.1, and not tried on a phone.

The [build plan](../designs/PLAN-OVERVIEW.md#phase-0-foundations-no-user-facing-features) asks for a screen with all license notices before the first web deployment or release. It must work offline. The build already contains one notice as a text file, `wasm/sandbag-LICENSE.txt`, for the [grade tables](../../crates/beta-core/data/sandbag/README.md).

**A normal link to such a file probably replaces the whole app with a bare text page:**

*   Capacitor opens a link outside the app only if it leads to another origin ([`Bridge.launchIntent`](https://github.com/ionic-team/capacitor/blob/main/android/capacitor/src/main/java/com/getcapacitor/Bridge.java)). A file of the app has the app's own origin, so it opens in the same WebView.
*   Each new page in the WebView removes the listeners of all plugins ([`BridgeWebViewClient.onPageStarted`](https://github.com/ionic-team/capacitor/blob/main/android/capacitor/src/main/java/com/getcapacitor/BridgeWebViewClient.java)), including our listener for the [back button](../designs/phase-1d-area-and-climb-screens.md#the-back-button).
*   Going back would then start the app again. What it keeps only in memory is lost, such as the answers of the server.

**So the screen should load the text and show it inside a page of the app,** as plain text. Links to web pages are not affected, because they have another origin.

For this reason, the settings page of [Phase 1e](../designs/phase-1e-grade-system-and-units.md#the-settings-page) names the origin of the grade tables without a link to the license.
