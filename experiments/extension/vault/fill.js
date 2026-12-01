const api = globalThis.browser ?? globalThis.chrome;
const field = document.querySelector("input[type=password]");
if (field) {
  const button = document.createElement("button");
  button.type = "button";
  button.id = "vault-fill";
  button.textContent = "Fill from Test Vault";
  button.addEventListener("click", async () => {
    const saved = await api.runtime.sendMessage("login");
    document.querySelector("input[name=user]").value = saved?.user ?? "";
    field.value = saved?.secret ?? "";
    document.title = saved?.user ? "vault-filled:" + saved.user : "vault-empty";
  });
  field.after(button);
  document.documentElement.dataset.vault = "ready";
}
