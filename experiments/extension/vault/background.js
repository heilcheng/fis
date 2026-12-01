const api = globalThis.browser ?? globalThis.chrome;
api.runtime.onMessage.addListener((message, sender, reply) => {
  if (message !== "login") return false;
  api.storage.local.get(["user", "secret"]).then((saved) => reply({ ...saved, tab: sender.tab?.id ?? null }));
  return true;
});
