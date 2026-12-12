// The names packages have gone by, newest first: release.yml names them
// tinkertone-<tag>-<package>; releases before the rename (v0.2.0-beta.1) audio-synth-<tag>-…,
// which the bucket keeps (design §12, Site).
export const PREFIXES = ["tinkertone", "audio-synth"];

// The packages each release carries.
export const PACKAGES = [
  "linux-x86_64.tar.gz",
  "linux-x86_64.flatpak",
  "macos-arm64.tar.gz",
  "windows-x86_64.zip",
];

// A release tag: v and a semantic version, with an optional pre-release part.
export const TAG = /^v(\d+\.\d+\.\d+(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?)$/;

// latest.json for the app's update check: the tag without its v.
export function latestJson(tag) {
  const version = TAG.exec(tag)?.[1];
  if (!version) throw new Error(`${tag} isn't a release tag such as v0.2.0.`);
  return JSON.stringify({ version });
}

// A version's package `name`, <prefix>-<tag>-<package>, as { prefix, tag, pkg }, or null.
export function parsePackage(name) {
  const prefix = PREFIXES.find((p) => name.startsWith(`${p}-`));
  const pkg = PACKAGES.find((p) => name.endsWith(`-${p}`));
  if (!prefix || !pkg) return null;
  const tag = name.slice(prefix.length + 1, -pkg.length - 1);
  return TAG.test(tag) ? { prefix, tag, pkg } : null;
}

// A stable link's `name`, <prefix>-<package>, as its package, or null.
export function stablePackage(name) {
  return PACKAGES.find((p) => PREFIXES.some((prefix) => name === `${prefix}-${p}`)) ?? null;
}

// The release `tag`'s packages among `assets`, its files' names, one for each package, under
// whichever name it was released: for the Downloads workflow. Throws if one is missing.
export function releasePackages(tag, assets) {
  latestJson(tag); // checks the tag
  return PACKAGES.map((pkg) => {
    const name = PREFIXES.map((prefix) => `${prefix}-${tag}-${pkg}`).find((n) => assets.includes(n));
    if (!name) throw new Error(`The release ${tag} has no ${pkg} package.`);
    return name;
  });
}
