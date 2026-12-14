import type { CapacitorConfig } from '@capacitor/cli';

const config: CapacitorConfig = {
  // Placeholder. Choose the real ID before the first Google Play upload, see "Open Questions" in
  // docs/designs/phase-0a-skeleton-wasm-ci.md.
  appId: 'dev.local.betabank',
  appName: 'Beta Bank',
  webDir: 'dist/app/browser',
  android: {
    // The lowest Chrome version that Angular 22.3 supports.
    minWebViewVersion: 119,
  },
  server: {
    // Shown on an older WebView, and for other page load errors.
    errorPath: 'webview-outdated.html',
  },
};

export default config;
