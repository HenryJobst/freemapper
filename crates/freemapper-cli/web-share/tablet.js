// The way without the app: the project as one ZIP, and files back one by one.

import { get, postBytes } from "../suite/api.js";
import { loadTexts, t } from "../suite/texts.js";
import { returnItem } from "./returns.js";

const byId = (id) => document.getElementById(id);

async function send(file) {
  try {
    const answer = await postBytes(`upload?name=${encodeURIComponent(file.name)}`, file);
    if (answer.ok) return answer.data;
    return { time: "", lines: [`${file.name}: ${answer.data.error ?? answer.status}`] };
  } catch {
    return { time: "", lines: [`${file.name}: ${t("share-send-broken")}`] };
  }
}

byId("send").addEventListener("submit", async (event) => {
  event.preventDefault();
  byId("send-button").disabled = true;
  for (const file of byId("files").files) {
    byId("sending").textContent = t("share-sending", { name: file.name });
    byId("returns").prepend(returnItem(await send(file)));
  }
  byId("sending").textContent = "";
  byId("send").reset();
  byId("send-button").disabled = false;
});

await loadTexts();
const info = await get("info");
if (info.ok) byId("project").textContent = info.data.project.name;
