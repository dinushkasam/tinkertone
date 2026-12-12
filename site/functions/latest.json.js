// GET /latest.json: the newest release's version, for the app's update check. The Downloads
// workflow keeps it in the bucket beside the packages.
export async function onRequestGet({ env }) {
  const latest = await env.DOWNLOADS.get("latest.json");
  // The 404 is never kept, so the first release shows at once (see download/[name].js).
  if (!latest) {
    return new Response("No release yet.\n", { status: 404, headers: { "cache-control": "no-store" } });
  }
  return new Response(latest.body, {
    headers: { "content-type": "application/json", "cache-control": "public, max-age=300" },
  });
}
