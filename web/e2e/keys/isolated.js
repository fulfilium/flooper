// A service worker that serves the page beside it with the two headers for shared memory and for a clock with steps of 5 µs,
// which `serve.mjs` does not send. Without them the browser's clock has steps of 100 µs.

addEventListener("fetch", asked =>
  asked.respondWith(
    fetch(asked.request).then(({ body, status, headers }) => {
      const more = { "cross-origin-opener-policy": "same-origin", "cross-origin-embedder-policy": "require-corp" }
      return new Response(body, { status, headers: { ...Object.fromEntries(headers), ...more } })
    }),
  ),
)
