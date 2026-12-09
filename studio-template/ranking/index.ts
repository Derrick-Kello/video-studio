// App-owned entry for Ranking videos. Video Studio rewrites this folder before every ranking render.
import { registerRoot } from "remotion";
import { RankingRoot } from "./Ranking";

registerRoot(RankingRoot);
