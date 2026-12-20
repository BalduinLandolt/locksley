import { action } from "datastar";
import * as menu from "./actions/menu.js";

for (const [name, apply] of Object.entries(menu)) action({ name, apply });
