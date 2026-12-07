import { Composition } from "remotion";
import { Generated, durationInFrames } from "./Generated";

// The studio renders "Generated". Agents and models rewrite src/Generated.tsx.
// Use --width 1080 --height 1920 on the CLI for Shorts.
export const Root: React.FC = () => (
  <Composition
    id="Generated"
    component={Generated}
    durationInFrames={durationInFrames}
    fps={30}
    width={1920}
    height={1080}
  />
);
