import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
export const desktop = isTauri();
export const panel = new URLSearchParams(location.search).get("panel");
const channel = !desktop && new BroadcastChannel("optica");
export function subscribe(update) {
  if (desktop) return listen("changed", update);
  channel.onmessage = update;
  return Promise.resolve(() => channel.close());
}
const popups = {};
export async function request(cmd, args = {}) {
  if (desktop) return invoke(cmd, args);
  if (cmd === "panel") {
    if (!args.open) {
      window.close();
      return;
    }
    const p = window.open(
      "?panel=" + args.name,
      args.name,
      "popup,width=" + (args.name === "analysis" ? 1024 : 340) + ",height=650",
    );
    if (!p) throw "error";
    popups[args.name] = p;
    const timer = setInterval(() => {
      if (p.closed) {
        clearInterval(timer);
        delete popups[args.name];
        window.dispatchEvent(new Event("refresh"));
      }
    }, 350);
    return;
  }
  if (cmd === "file") {
    if (args.kind === "open") {
      const input = document.createElement("input");
      input.type = "file";
      input.accept = ".json";
      const file = await new Promise((resolve) => {
        input.onchange = () => resolve(input.files[0]);
        input.oncancel = () => resolve(null);
        input.click();
      });
      if (!file) return false;
      await request("dispatch", {
        action: { type: "load", doc: JSON.parse(await file.text()) },
      });
    } else {
      const data = await request("export", args),
        a = document.createElement("a");
      a.href = URL.createObjectURL(new Blob([data]));
      a.download = "Optica." + args.kind;
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 5000);
    }
    return true;
  }
  const response = await fetch("/__studio", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ cmd, ...args }),
  });
  const { result, error } = await response.json();
  if (error) throw error;
  if (cmd === "dispatch") channel.postMessage("refresh");
  if (cmd === "snapshot") result.floating = Object.keys(popups);
  return result;
}
