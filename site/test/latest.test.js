import { createPagesEventContext } from "cloudflare:test";
import { env } from "cloudflare:workers";
import { describe, expect, it } from "vitest";
import { onRequestGet } from "../functions/latest.json.js";
import { latestJson } from "../lib/release.js";

const get = () =>
  onRequestGet(createPagesEventContext({ request: new Request("https://site/latest.json") }));

describe("latest.json", () => {
  it("is the tag without its v", () => {
    expect(JSON.parse(latestJson("v0.2.0"))).toEqual({ version: "0.2.0" });
    expect(JSON.parse(latestJson("v1.10.3-rc.1"))).toEqual({ version: "1.10.3-rc.1" });
  });

  it("takes only release tags", () => {
    for (const tag of ["0.2.0", "v0.2", "v0.2.0/x", "v0.2.0-", "latest"]) {
      expect(() => latestJson(tag), tag).toThrow();
    }
  });

  it("is served from the bucket as JSON", async () => {
    await env.DOWNLOADS.put("latest.json", latestJson("v0.2.0"));
    const response = await get();
    expect(response.status).toBe(200);
    expect(response.headers.get("content-type")).toBe("application/json");
    expect(await response.json()).toEqual({ version: "0.2.0" });
  });

  it("is missing before the first release", async () => {
    await env.DOWNLOADS.delete("latest.json");
    const response = await get();
    expect(response.status).toBe(404);
    // Never kept, so the first release shows at once.
    expect(response.headers.get("cache-control")).toBe("no-store");
  });
});
