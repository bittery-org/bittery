import { openWindow } from "./window";

openWindow(chrome.runtime.connect({ name: "popup" }));
