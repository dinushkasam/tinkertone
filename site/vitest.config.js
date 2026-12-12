import { buildPagesASSETSBinding, cloudflareTest, readD1Migrations } from "@cloudflare/vitest-plugin";
import { defineConfig } from "vitest/config";

// The Functions run in the Workers runtime with local R2 and D1, each test file on its own.
// The tests call no static pages, so the pages' sources stand in for the built site.
export default defineConfig({
  plugins: [
    cloudflareTest(async () => ({
      wrangler: { configPath: "./wrangler.toml" },
      miniflare: {
        // Vitest itself needs node:inspector.
        compatibilityFlags: ["nodejs_compat"],
        bindings: {
          TEST_MIGRATIONS: await readD1Migrations("migrations"),
          REPORTS_GITHUB_TOKEN: "test-token",
        },
        serviceBindings: { ASSETS: await buildPagesASSETSBinding("src") },
      },
    })),
  ],
  test: { setupFiles: ["test/setup.js"] },
});
