// @ts-check
const eslint = require('@eslint/js');
const { defineConfig } = require('eslint/config');
const tseslint = require('typescript-eslint');
const angular = require('angular-eslint');

/** The service that owns each WASM package. */
const OWNERS = {
  'beta-core': 'the BetaCore service (src/app/core/beta-core.ts)',
  'beta-pack': 'the PackReaders service (src/app/core/pack-reader.ts)',
};

/** @param {(keyof typeof OWNERS)[]} packages */
function forbidPackages(...packages) {
  const message = (/** @type {keyof typeof OWNERS} */ name) => `Use ${OWNERS[name]} instead.`;
  const patterns = packages.map((name) => ({
    group: [`**/wasm/${name}/**`],
    message: message(name),
  }));
  // `no-restricted-imports` does not see `import()`.
  const dynamic = packages.map((name) => ({
    selector: `ImportExpression[source.value=/wasm.${name}/]`,
    message: message(name),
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
  // Each WASM package has one file that imports it.
  {
    files: ['src/**/*.ts'],
    rules: forbidPackages('beta-core', 'beta-pack'),
  },
  { files: ['src/app/core/beta-core.ts'], rules: forbidPackages('beta-pack') },
  { files: ['src/app/core/pack-reader.ts'], rules: forbidPackages('beta-core') },
  {
    files: ['**/*.html'],
    extends: [angular.configs.templateRecommended, angular.configs.templateAccessibility],
    rules: {},
  },
]);
