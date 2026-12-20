import { action } from "datastar";
import * as menu from "./actions/menu.js?v=1";
import * as typo from "./actions/mnu.js";

for (const module of [menu, typo]) {
  for (const [name, apply] of Object.entries(module)) action({ name, apply });
}
