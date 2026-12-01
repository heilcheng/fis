const api = globalThis.browser ?? globalThis.chrome;
api.storage.local.get(["user", "secret"]).then((saved) => {
  document.getElementById("user").value = saved.user ?? "";
  document.getElementById("secret").value = saved.secret ?? "";
  document.getElementById("state").textContent = saved.user ? "saved" : "empty";
});
document.getElementById("save").addEventListener("click", async () => {
  await api.storage.local.set({ user: document.getElementById("user").value, secret: document.getElementById("secret").value });
  document.getElementById("state").textContent = "saved";
});
