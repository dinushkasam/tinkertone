import { createPagesEventContext } from "cloudflare:test";
import { env } from "cloudflare:workers";
import { beforeAll, describe, expect, it } from "vitest";
import { onRequest } from "../functions/download/[name].js";
import { latestJson, msixVersion, releasePackages } from "../lib/release.js";

// A release from before the rename, named audio-synth-…, as v0.2.0-beta.1 is in the bucket.
const PACKAGE = "audio-synth-v0.2.0-linux-x86_64.tar.gz";
// A release named tinkertone-….
const RENAMED = "tinkertone-v0.3.0-linux-x86_64.tar.gz";
const BYTES = new Uint8Array(1000).map((_, i) => i % 251);
// What the site's own files answer, standing in for Pages' static files behind next().
const SITE_FILE = "the site's own file";

// An error answer that no browser or edge may keep: a stable link opened before a release
// would otherwise answer 404 for hours after it.
async function expectRefused(response, status, label) {
  const answer = await response;
  expect(answer.status, label).toBe(status);
  expect(answer.headers.get("cache-control"), label).toBe("no-store");
}

function download(name, init) {
  const request = new Request(`https://site/download/${name}`, init);
  const next = () => new Response(SITE_FILE);
  return onRequest(createPagesEventContext({ request, params: { name }, next }));
}

beforeAll(async () => {
  await env.DOWNLOADS.put("latest.json", latestJson("v0.2.0"));
  await env.DOWNLOADS.put(PACKAGE, BYTES);
  await env.DOWNLOADS.put("audio-synth-v0.2.0-windows-x86_64.zip", "zip");
  await env.DOWNLOADS.put("audio-synth-notes-linux-x86_64.tar.gz", "not a release");
  await env.DOWNLOADS.put(RENAMED, "renamed");
});

describe("downloads", () => {
  it("send the newest version's package from the stable link", async () => {
    const response = await download("audio-synth-linux-x86_64.tar.gz");
    expect(response.status).toBe(302);
    expect(response.headers.get("location")).toBe(`https://site/download/${PACKAGE}`);
    // The newest version changes, so the redirect is never kept either.
    expect(response.headers.get("cache-control")).toBe("no-store");
  });

  it("send the newest version's package from either name's stable link, under its own name", async () => {
    // The newest released before the rename: both stable links lead to its audio-synth-… file.
    for (const name of ["tinkertone-linux-x86_64.tar.gz", "audio-synth-linux-x86_64.tar.gz"]) {
      const response = await download(name);
      expect(response.status, name).toBe(302);
      expect(response.headers.get("location"), name).toBe(`https://site/download/${PACKAGE}`);
    }
    // The newest released after it: both lead to its tinkertone-… file.
    await env.DOWNLOADS.put("latest.json", latestJson("v0.3.0"));
    for (const name of ["tinkertone-linux-x86_64.tar.gz", "audio-synth-linux-x86_64.tar.gz"]) {
      const response = await download(name);
      expect(response.status, name).toBe(302);
      expect(response.headers.get("location"), name).toBe(`https://site/download/${RENAMED}`);
    }
    // A package the newest release hasn't, under either name.
    await expectRefused(download("tinkertone-windows-x86_64.zip"), 404);
    await env.DOWNLOADS.put("latest.json", latestJson("v0.2.0"));
  });

  it("serve a version's package under either name", async () => {
    const response = await download(RENAMED);
    expect(response.status).toBe(200);
    expect(response.headers.get("content-disposition")).toBe(`attachment; filename="${RENAMED}"`);
    expect(new TextDecoder().decode(await response.arrayBuffer())).toBe("renamed");
    // A name the bucket hasn't, though its version is there under the other name.
    await expectRefused(download("tinkertone-v0.2.0-linux-x86_64.tar.gz"), 404);
  });

  it("serve a version's package whole", async () => {
    const response = await download(PACKAGE);
    expect(response.status).toBe(200);
    expect(response.headers.get("content-type")).toBe("application/gzip");
    expect(response.headers.get("content-length")).toBe("1000");
    expect(response.headers.get("content-disposition")).toBe(`attachment; filename="${PACKAGE}"`);
    expect(response.headers.get("accept-ranges")).toBe("bytes");
    expect(new Uint8Array(await response.arrayBuffer())).toEqual(BYTES);
  });

  it("type each kind of package", async () => {
    const response = await download("audio-synth-v0.2.0-windows-x86_64.zip");
    expect(response.headers.get("content-type")).toBe("application/zip");
    expect(new TextDecoder().decode(await response.arrayBuffer())).toBe("zip");
  });

  it("answer HEAD with the size and no body", async () => {
    const response = await download(PACKAGE, { method: "HEAD" });
    expect(response.status).toBe(200);
    expect(response.headers.get("content-length")).toBe("1000");
    expect(response.headers.get("content-type")).toBe("application/gzip");
    expect(response.body).toBeNull();
  });

  it("serve a range, for resuming", async () => {
    for (const [range, start, end] of [
      ["bytes=100-199", 100, 199],
      ["bytes=900-", 900, 999],
      ["bytes=-50", 950, 999],
      ["bytes=990-2000", 990, 999],
    ]) {
      const response = await download(PACKAGE, { headers: { range } });
      expect(response.status, range).toBe(206);
      expect(response.headers.get("content-range"), range).toBe(`bytes ${start}-${end}/1000`);
      expect(response.headers.get("content-length"), range).toBe(String(end - start + 1));
      expect(new Uint8Array(await response.arrayBuffer()), range).toEqual(BYTES.slice(start, end + 1));
    }
  });

  it("refuse a range past the end", async () => {
    for (const range of ["bytes=1000-", "bytes=5000-6000", "bytes=-0"]) {
      const response = await download(PACKAGE, { headers: { range } });
      await expectRefused(response, 416, range);
      expect(response.headers.get("content-range"), range).toBe("bytes */1000");
    }
  });

  it("send the whole file for a range they can't read", async () => {
    for (const range of ["junk", "bytes=5-2", "bytes=0-1,5-9", "bytes=-", "items=0-5"]) {
      const response = await download(PACKAGE, { headers: { range } });
      expect(response.status, range).toBe(200);
      expect(response.headers.get("content-range"), range).toBeNull();
      expect((await response.arrayBuffer()).byteLength, range).toBe(1000);
    }
  });

  it("answer HEAD with a range as GET would", async () => {
    const response = await download(PACKAGE, { method: "HEAD", headers: { range: "bytes=10-19" } });
    expect(response.status).toBe(206);
    expect(response.headers.get("content-range")).toBe("bytes 10-19/1000");
    expect(response.headers.get("content-length")).toBe("10");
  });

  it("are missing for a file the bucket hasn't", async () => {
    for (const name of [
      "audio-synth-v0.1.0-linux-x86_64.tar.gz",
      "audio-synth-v0.2.0-linux-x86_64.flatpak",
      "audio-synth-v0.2.0-macos-arm64.tar.gz",
    ]) {
      await expectRefused(download(name), 404, name);
    }
    await expectRefused(download("audio-synth-v0.1.0-linux-x86_64.tar.gz", { method: "HEAD" }), 404);
  });

  it("leave every other name to the site's own files", async () => {
    // index.html is the download page, which every page links to (#281); a name that isn't a
    // package is never served from the bucket, even one it holds (the "notes" file).
    for (const name of [
      "index.html",
      "latest.json",
      "audio-synth-notes-linux-x86_64.tar.gz",
      "audio-synth-v0.2.0-linux-x86_64.exe",
      "synth-v0.3.0-linux-x86_64.tar.gz",
      "tinkertone-linux-x86_64.exe",
    ]) {
      expect(await (await download(name)).text(), name).toBe(SITE_FILE);
    }
  });

  it("take only GET and HEAD", async () => {
    await expectRefused(download(PACKAGE, { method: "DELETE" }), 405);
    expect(await env.DOWNLOADS.head(PACKAGE)).not.toBeNull();
  });

  it("have no stable links before the first release", async () => {
    await env.DOWNLOADS.delete("latest.json");
    await expectRefused(download("audio-synth-linux-x86_64.tar.gz"), 404);
    await expectRefused(download("tinkertone-linux-x86_64.tar.gz"), 404);
  });
});

describe("a release's packages, for the Downloads workflow", () => {
  const packages = ["linux-x86_64.tar.gz", "linux-x86_64.flatpak", "macos-arm64.tar.gz", "windows-x86_64.zip"];

  it("are found under either name", () => {
    for (const prefix of ["tinkertone", "audio-synth"]) {
      const names = packages.map((p) => `${prefix}-v0.3.0-${p}`);
      expect(releasePackages("v0.3.0", ["notes.txt", ...names]), prefix).toEqual(names);
    }
  });

  it("are the new name's where a release has both", () => {
    const names = (prefix) => packages.map((p) => `${prefix}-v0.3.0-${p}`);
    const both = [...names("audio-synth"), ...names("tinkertone")];
    expect(releasePackages("v0.3.0", both)).toEqual(names("tinkertone"));
  });

  it("must all be there", () => {
    const three = packages.slice(1).map((p) => `tinkertone-v0.3.0-${p}`);
    expect(() => releasePackages("v0.3.0", three)).toThrow("has no linux-x86_64.tar.gz package");
    expect(() => releasePackages("0.3.0", [])).toThrow();
  });
});

describe("a release's Microsoft Store version, for the Release workflow", () => {
  it("rises from each beta to its release, and on to the next", () => {
    const tags = ["v0.2.0-beta.1", "v0.3.0-beta.1", "v0.3.0-beta.98", "v0.3.0", "v0.3.1-beta.2", "v0.3.1", "v0.4.0-beta.1", "v1.0.0"];
    const versions = tags.map(msixVersion);
    expect(versions).toEqual(["1.2.1.0", "1.3.1.0", "1.3.98.0", "1.3.99.0", "1.3.102.0", "1.3.199.0", "1.4.1.0", "2.0.99.0"]);
    const order = (v) => v.split(".").reduce((sum, n) => sum * 65536 + Number(n), 0);
    for (let i = 1; i < versions.length; i++) expect(order(versions[i]), tags[i]).toBeGreaterThan(order(versions[i - 1]));
  });

  it("is refused for a tag that doesn't map", () => {
    for (const tag of ["0.3.0", "v0.3.0-rc.1", "v0.3.0-beta", "v0.3.0-beta.99", "v0.3.0-beta.1.2", "v0.3.0+1", "v0.3.655", "v0.3.655-beta.1", "v0.65536.0", "v65535.0.0"]) {
      expect(() => msixVersion(tag), tag).toThrow("has no Microsoft Store version");
    }
    expect(msixVersion("v65534.65535.654")).toBe("65535.65535.65499.0");
  });
});
