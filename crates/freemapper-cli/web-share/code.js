// The page at the bare address: the six digits from the desktop's screen open the project's page.

const byId = (id) => document.getElementById(id);
const { lang, texts } = await (await fetch("code-texts")).json();

document.documentElement.lang = lang;
byId("heading").textContent = texts["share-heading"];
byId("label").textContent = texts["share-code-enter"];
byId("button").textContent = texts["share-code-button"];

byId("form").addEventListener("submit", async (event) => {
  event.preventDefault();
  byId("error").textContent = "";
  const code = byId("code").value.replaceAll(/\s/g, "");
  try {
    const response = await fetch("code", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ code }),
    });
    const answer = await response.json();
    if (response.ok) {
      location.assign(`/${answer.token}/`);
    } else {
      byId("error").textContent = answer.error;
    }
  } catch {
    byId("error").textContent = texts["share-send-broken"];
  }
});
