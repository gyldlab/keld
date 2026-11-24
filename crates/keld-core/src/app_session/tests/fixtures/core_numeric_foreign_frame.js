// Would-be child-frame native message. The *actual* frozen parent CSP must
// prevent this document from executing; no privilege or native Source exists.
(() => {
  window.chrome?.webview?.postMessage(
    JSON.stringify({
      v: 2,
      kind: "invoke",
      document: "00000000000000000000000000000000",
      request: 919,
      channel: 1,
      payload: [1, 2, 3],
    }),
  );
})();
