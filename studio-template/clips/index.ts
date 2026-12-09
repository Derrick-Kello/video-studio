// App-owned entry for Clips (from ClipForge). Video Studio rewrites this folder before every clip render.
import { registerRoot } from "remotion";
import { ClipRoot } from "./Clip";

registerRoot(ClipRoot);
