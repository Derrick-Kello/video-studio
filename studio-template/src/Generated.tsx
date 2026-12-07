import { AbsoluteFill, interpolate, spring, useCurrentFrame, useVideoConfig } from "remotion";

export const durationInFrames = 150;

export const Generated: React.FC = () => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const pop = spring({ frame, fps, config: { damping: 14 } });
  const fade = interpolate(frame, [110, 150], [1, 0], { extrapolateLeft: "clamp" });
  const size = Math.min(width, height) * 0.09;

  return (
    <AbsoluteFill style={{ background: "#0e0f13", alignItems: "center", justifyContent: "center", opacity: fade }}>
      <div style={{ width: size * 3, height: size * 3, borderRadius: size, background: "#ff4d2e", transform: `scale(${pop})` }} />
      <h1 style={{ color: "#f4f1ea", fontFamily: "system-ui, sans-serif", fontSize: size * 0.8, marginTop: size }}>
        Video Studio
      </h1>
    </AbsoluteFill>
  );
};
