import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    environment: 'jsdom',
    // Used with `vitest run --coverage` (CI's SonarCloud report). Every source file is
    // listed, so files no test loads count as uncovered rather than missing.
    coverage: {
      provider: 'v8',
      include: ['src/**/*.ts', 'dag/**/*.ts', 'compose-html.mjs'],
      exclude: ['**/*.test.*', '**/*.d.ts'],
      reporter: ['text-summary', 'lcov'],
    },
  },
});
