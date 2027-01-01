// @ts-check
const eslint = require('@eslint/js');
const { defineConfig } = require('eslint/config');
const tseslint = require('typescript-eslint');
const angular = require('angular-eslint');

/** The only file that may import each package, and what the others use in its place. */
const OWNERS = [
  {
    file: 'src/app/core/beta-core.ts',
    use: 'the BetaCore service',
    group: ['**/wasm/beta-core/**'],
    pattern: 'wasm.beta-core',
  },
  {
    file: 'src/app/core/pack-reader.ts',
    use: 'the PackReaders service',
    group: ['**/wasm/beta-pack/**'],
    pattern: 'wasm.beta-pack',
  },
  {
    file: 'src/app/map/map-view.ts',
    use: 'MAP_VIEW',
    group: ['maplibre-gl', 'maplibre-gl/**'],
    pattern: '^maplibre-gl',
  },
  {
    file: 'src/app/map/map-tiles.ts',
    use: 'the MapTiles service',
    group: ['pmtiles', 'pmtiles/**'],
    pattern: '^pmtiles',
  },
  {
    file: 'src/app/map/map-style.ts',
    use: 'mapStyle',
    group: ['@protomaps/basemaps', '@protomaps/basemaps/**'],
    pattern: '^@protomaps.basemaps',
  },
];

/** @param {typeof OWNERS} packages */
function forbidPackages(packages) {
  const message = (/** @type {typeof OWNERS[number]} */ { use, file }) =>
    `Use ${use} (${file}) instead.`;
  const patterns = packages.map((owner) => ({ group: owner.group, message: message(owner) }));
  // `no-restricted-imports` does not see `import()`.
  const dynamic = packages.map((owner) => ({
    selector: `ImportExpression[source.value=/${owner.pattern}/]`,
    message: message(owner),
  }));
  return {
    'no-restricted-imports': ['error', { patterns }],
    'no-restricted-syntax': ['error', ...dynamic],
  };
}

module.exports = defineConfig([
  {
    // Generated files. `eslint .` reads every folder.
    ignores: [
      'src/wasm/**',
      'android/**',
      'dist/**',
      '.angular/**',
      'playwright-report/**',
      'test-results/**',
    ],
  },
  {
    files: ['**/*.ts'],
    extends: [
      eslint.configs.recommended,
      tseslint.configs.recommended,
      tseslint.configs.stylistic,
      angular.configs.tsRecommended,
    ],
    processor: angular.processInlineTemplates,
    rules: {
      '@angular-eslint/directive-selector': [
        'error',
        {
          type: 'attribute',
          prefix: 'app',
          style: 'camelCase',
        },
      ],
      '@angular-eslint/component-selector': [
        'error',
        {
          type: 'element',
          prefix: 'app',
          style: 'kebab-case',
        },
      ],
    },
  },
  { files: ['src/**/*.ts'], rules: forbidPackages(OWNERS) },
  // These replace the rules above, so each owner must still forbid all other packages.
  ...OWNERS.map((owner) => ({
    files: [owner.file],
    rules: forbidPackages(OWNERS.filter((other) => other !== owner)),
  })),
  {
    files: ['**/*.html'],
    extends: [angular.configs.templateRecommended, angular.configs.templateAccessibility],
    rules: {},
  },
]);
