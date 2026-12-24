import { defineConfig } from "vitest/config";

// The unit tests render nothing, so they skip the app's React and Tailwind
// plugins, and share one module graph instead of loading it once per file.
export default defineConfig({
  test: { include: ["src/**/*.test.ts"], isolate: false },
});
