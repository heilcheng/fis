const api = globalThis.browser ?? globalThis.chrome;
console.info("click probe background started");
api.browserAction.onClicked.addListener((tab) => {
  console.info("click probe received a click for tab " + (tab && tab.id));
  api.tabs.create({ url: api.runtime.getURL("landed.html") });
});
