// For the Downloads workflow: `packages <tag>` reads the release's files' names, one a line,
// and lists its four packages' names, under whichever name it was released; `latest <tag>`
// prints latest.json for the tag. For the Release workflow: `msix <tag>` prints the tag's
// Microsoft Store version, or fails for a tag that has none.
import { readFileSync } from "node:fs";
import { latestJson, msixVersion, releasePackages } from "../lib/release.js";

const [command, tag] = process.argv.slice(2);
if (command === "packages") {
  const assets = readFileSync(0, "utf8").split("\n").map((line) => line.trim()).filter(Boolean);
  console.log(releasePackages(tag, assets).join("\n"));
} else if (command === "latest") {
  console.log(latestJson(tag));
} else if (command === "msix") {
  console.log(msixVersion(tag));
} else {
  throw new Error("usage: release.mjs packages|latest|msix <tag>");
}
