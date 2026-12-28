// The page of `freemapper share` on the desktop: code, address and what came back.

import { get } from "../suite/api.js";
import { loadTexts, t } from "../suite/texts.js";
import { returnItem } from "./returns.js";

const EVERY_MS = 1000;
const byId = (id) => document.getElementById(id);
let shown = "";

function show(state) {
  byId("folder").textContent = state.folder;
  byId("address").textContent = state.address;
  byId("code").textContent = `${state.code.slice(0, 3)} ${state.code.slice(3)}`;
  byId("locked").hidden = !state.locked;
  byId("connected").textContent = state.connected
    ? t("share-connected", { time: state.connected, count: state.files_sent })
    : t("share-not-connected");
  byId("close-map").hidden = !state.returns.some((r) => r.replaced_map);
  byId("returns").replaceChildren(...state.returns.map(returnItem).reverse());
}

async function refresh() {
  let answer;
  try {
    answer = await get("api/state");
  } catch {
    answer = { ok: false };
  }
  byId("stopped").hidden = answer.ok;
  // Written only on a change, or a screen reader would read the list again every second.
  const now = JSON.stringify(answer.data);
  if (answer.ok && now !== shown) {
    shown = now;
    show(answer.data);
  }
  setTimeout(refresh, EVERY_MS);
}

await loadTexts();
byId("qr").alt = t(byId("qr").dataset.alt);
refresh();
