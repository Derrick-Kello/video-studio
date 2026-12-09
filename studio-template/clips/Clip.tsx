// App-owned: one short clip cut from a long video, framed for 9:16 with word-timed captions.
// Video Studio writes the props and rewrites this file before each render, so edits here do not last.
import React from "react";
import { AbsoluteFill, Composition, OffthreadVideo, spring, staticFile, useCurrentFrame, useVideoConfig } from "remotion";

const FPS = 30;
type Props = { src: string; seconds: number; vertical: boolean; framing: "fill" | "fit"; captions: [number, number, string][] };

const Captions: React.FC<{ captions: Props["captions"] }> = ({ captions }) => {
  const frame = useCurrentFrame();
  const { fps, width } = useVideoConfig();
  const t = frame / fps;
  const line = captions.find(([a, b]) => t >= a && t < b);
  if (!line) return null;
  const pop = spring({ frame: frame - Math.round(line[0] * fps), fps, config: { damping: 14, stiffness: 220 } });
  const u = width / 1080;
  return (
    <AbsoluteFill style={{ justifyContent: "flex-end", alignItems: "center", paddingBottom: "34%" }}>
      <div
        style={{
          maxWidth: 900 * u, textAlign: "center", fontFamily: "'Arial Black', Impact, 'Helvetica Neue', sans-serif", fontWeight: 900,
          fontSize: 78 * u, lineHeight: 1.08, color: "#fff", textTransform: "uppercase", WebkitTextStroke: `${10 * u}px #000`,
          paintOrder: "stroke fill", textShadow: "0 6px 0 rgba(0,0,0,.35)", transform: `scale(${0.88 + 0.12 * pop})`,
        }}
      >
        {line[2]}
      </div>
    </AbsoluteFill>
  );
};

export const Clip: React.FC<Props> = (p) => {
  const src = staticFile(p.src);
  return (
    <AbsoluteFill style={{ backgroundColor: "#000" }}>
      {p.framing === "fit" ? (
        <>
          <OffthreadVideo src={src} muted style={{ width: "100%", height: "100%", objectFit: "cover", filter: "blur(38px) brightness(0.5)", transform: "scale(1.15)" }} />
          <AbsoluteFill style={{ justifyContent: "center" }}>
            <OffthreadVideo src={src} style={{ width: "100%", height: "100%", objectFit: "contain" }} />
          </AbsoluteFill>
        </>
      ) : (
        <OffthreadVideo src={src} style={{ width: "100%", height: "100%", objectFit: "cover" }} />
      )}
      <Captions captions={p.captions} />
    </AbsoluteFill>
  );
};

const sample: Props = { src: "", seconds: 1, vertical: true, framing: "fill", captions: [] };

export const ClipRoot: React.FC = () => (
  <Composition
    id="Clip"
    component={Clip as unknown as React.FC<Record<string, unknown>>}
    fps={FPS}
    width={1080}
    height={1920}
    durationInFrames={30}
    defaultProps={sample as unknown as Record<string, unknown>}
    calculateMetadata={({ props }) => {
      const p = props as unknown as Props;
      return { durationInFrames: Math.max(1, Math.round(p.seconds * FPS)), width: p.vertical ? 1080 : 1920, height: p.vertical ? 1920 : 1080 };
    }}
  />
);
