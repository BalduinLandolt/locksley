import { action } from "datastar";
import * as menu from "./actions/menu.js";
import * as press from "./actions/press.js";

for (const module of [menu, press]) {
  for (const [name, apply] of Object.entries(module)) action({ name, apply });
}
