// Standalone dev entry for the chart gallery (open /src/components/charts/gallery.html on the vite dev server).
// ?dark toggles dark mode. Used when the '#/_gallery' route is not available.
import { createApp } from "vue";
import "../../style.css";
import Gallery from "./Gallery.vue";
import { state } from "../../lib/store";

const dark = new URLSearchParams(location.search).has("dark");
state.dark = dark;
document.documentElement.classList.toggle("dark", dark);
(window as any).__setDark = (v: boolean) => {
  document.documentElement.classList.toggle("dark", v);
  state.dark = v;
};
const root = document.getElementById("app")!;
root.style.cssText = "height:100vh;overflow:auto";
createApp(Gallery).mount(root);
