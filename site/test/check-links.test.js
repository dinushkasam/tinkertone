import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { check } from "../scripts/check-links.mjs";
import download from "../functions/download/[name].js?raw";
import latest from "../functions/latest.json.js?raw";
import report from "../functions/api/report.js?raw";

// A built site whose one page links `links`, with the site's own Functions, in the Workers
// runtime's own file system: its broken links.
function brokenOf(links) {
  const dir = mkdtempSync("/tmp/check-links-");
  const files = {
    "book/index.html": links.map((link) => `<a href="${link}">x</a>`).join(""),
    "book/download/index.html": "",
    "functions/download/[name].js": download,
    "functions/latest.json.js": latest,
    "functions/api/report.js": report,
  };
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(dirname(join(dir, name)), { recursive: true });
    writeFileSync(join(dir, name), text);
  }
  return check(join(dir, "book"), join(dir, "functions"), join(dir, "SUMMARY.md")).broken;
}

describe("the link check", () => {
  it("takes a path a Function answers to GET", () => {
    expect(
      brokenOf([
        "/download/",
        "/download/tinkertone-linux-x86_64.tar.gz",
        "/download/audio-synth-v0.2.0-beta.1-windows-x86_64.zip",
        "/latest.json",
      ]),
    ).toEqual([]);
  });

  it("refuses a path only a POST answers", () => {
    expect(brokenOf(["/api/report"])).toEqual(["index.html: href /api/report names no file"]);
  });

  it("refuses a download that is neither a package nor a file", () => {
    expect(brokenOf(["/download/missing.html"])).toEqual([
      "index.html: href /download/missing.html names no file",
    ]);
  });
});
