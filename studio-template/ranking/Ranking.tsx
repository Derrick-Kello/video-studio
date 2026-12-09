// App-owned: the trending "Ranking the funniest..." countdown. Video Studio writes the props and
// rewrites this file before each render, so edits here do not last.
import React from "react";
import {
  AbsoluteFill, Audio, Composition, OffthreadVideo, Series, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig,
} from "remotion";

const FPS = 30;

type Clip = { rank: number; src: string; seconds: number; label: string; credit: string; voice: string; voiceSeconds: number };
type Props = { title: string; vertical: boolean; count: number; introVoice: string; introSeconds: number; clips: Clip[] };

const frames = (s: number) => Math.max(1, Math.round(s * FPS));
const introFrames = (p: Props) => frames(Math.max(1.3, p.introSeconds + 0.35));
const DISPLAY = "Impact, 'Arial Black', 'Helvetica Neue', sans-serif";
const outline = (w: number): React.CSSProperties => ({ WebkitTextStroke: `${w}px #000`, paintOrder: "stroke fill", textShadow: "0 4px 0 rgba(0,0,0,.35)" });

const Title: React.FC<{ title: string; big?: boolean }> = ({ title, big }) => {
  const { width } = useVideoConfig();
  const u = width / 1080;
  return (
    <div style={{ position: "absolute", top: 120 * u, left: 40 * u, right: 40 * u, textAlign: "center", fontFamily: DISPLAY, color: "#fff", textTransform: "uppercase", lineHeight: 1.02 }}>
      <div style={{ fontSize: (big ? 70 : 46) * u, color: "#ffd60a", ...outline(9 * u) }}>Ranking</div>
      <div style={{ fontSize: (big ? 96 : 64) * u, ...outline(12 * u) }}>{title}</div>
    </div>
  );
};

// The left-hand list: every rank, its label shown once it has been revealed, the current one lit.
const RankList: React.FC<{ p: Props; current: number | null }> = ({ p, current }) => {
  const { width, height } = useVideoConfig();
  const u = width / 1080;
  const byRank = new Map(p.clips.map((c) => [c.rank, c]));
  return (
    <div style={{ position: "absolute", left: 34 * u, top: height * 0.24, display: "flex", flexDirection: "column", gap: 18 * u, fontFamily: DISPLAY, textTransform: "uppercase" }}>
      {Array.from({ length: p.count }, (_, i) => i + 1).map((rank) => {
        const shown = current !== null && rank >= current;
        const lit = rank === current;
        const label = byRank.get(rank)?.label;
        return (
          <div key={rank} style={{ display: "flex", alignItems: "baseline", gap: 14 * u, color: lit ? "#ffd60a" : "#fff", fontSize: (lit ? 58 : 46) * u, ...outline(8 * u), opacity: shown || lit ? 1 : 0.85 }}>
            <span>{rank}.</span>
            <span style={{ fontSize: 34 * u, maxWidth: 520 * u, whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>{shown && label ? label : ""}</span>
          </div>
        );
      })}
    </div>
  );
};

const ClipScene: React.FC<{ p: Props; clip: Clip }> = ({ p, clip }) => {
  const frame = useCurrentFrame();
  const { fps, width } = useVideoConfig();
  const u = width / 1080;
  const pop = spring({ frame, fps, config: { damping: 11, stiffness: 180 } });
  const badgeOut = interpolate(frame, [frames(1.6), frames(2.0)], [1, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const voiceEnd = frames(clip.voiceSeconds + 0.15);
  const src = staticFile(clip.src);
  return (
    <AbsoluteFill style={{ backgroundColor: "#000" }}>
      <OffthreadVideo src={src} muted style={{ width: "100%", height: "100%", objectFit: "cover", filter: "blur(38px) brightness(0.45)", transform: "scale(1.15)" }} />
      <AbsoluteFill style={{ justifyContent: "center", alignItems: "center" }}>
        <OffthreadVideo src={src} volume={(f) => (f < voiceEnd ? 0.3 : 1)} style={{ width: "100%", height: p.vertical ? "62%" : "100%", objectFit: "contain" }} />
      </AbsoluteFill>
      <Title title={p.title} />
      <RankList p={p} current={clip.rank} />
      {/* The rank pops in above the clip, clear of faces in the middle of the frame. */}
      <div style={{ position: "absolute", right: 50 * u, top: p.vertical ? "17%" : "8%", fontFamily: DISPLAY, color: "#ffd60a", fontSize: 220 * u, lineHeight: 1, ...outline(16 * u),
        transform: `scale(${0.6 + 0.4 * pop}) rotate(-6deg)`, transformOrigin: "center", opacity: Math.min(pop, badgeOut) }}>#{clip.rank}</div>
      {clip.credit ? (
        <div style={{ position: "absolute", left: 40 * u, bottom: (p.vertical ? 300 : 50) * u, fontFamily: "Helvetica Neue, Arial, sans-serif", fontWeight: 700, fontSize: 30 * u, color: "#fff", textShadow: "0 2px 6px rgba(0,0,0,.8)" }}>
          {clip.credit}
        </div>
      ) : null}
      <Audio src={staticFile(clip.voice)} />
    </AbsoluteFill>
  );
};

const Intro: React.FC<{ p: Props }> = ({ p }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const s = spring({ frame, fps, config: { damping: 12 } });
  return (
    <AbsoluteFill style={{ backgroundColor: "#000" }}>
      {p.clips.length ? <OffthreadVideo src={staticFile(p.clips[0].src)} muted style={{ width: "100%", height: "100%", objectFit: "cover", filter: "blur(38px) brightness(0.4)" }} /> : null}
      <AbsoluteFill style={{ transform: `scale(${0.85 + 0.15 * s})`, opacity: s }}><Title title={p.title} big /></AbsoluteFill>
      <RankList p={p} current={null} />
      <Audio src={staticFile(p.introVoice)} />
    </AbsoluteFill>
  );
};

export const Ranking: React.FC<Props> = (p) => (
  <AbsoluteFill style={{ backgroundColor: "#000" }}>
    <Series>
      <Series.Sequence durationInFrames={introFrames(p)}><Intro p={p} /></Series.Sequence>
      {p.clips.map((c) => (
        <Series.Sequence key={c.rank} durationInFrames={frames(c.seconds)}><ClipScene p={p} clip={c} /></Series.Sequence>
      ))}
    </Series>
  </AbsoluteFill>
);

const sample: Props = { title: "Sample", vertical: true, count: 0, introVoice: "", introSeconds: 1, clips: [] };

export const RankingRoot: React.FC = () => (
  <Composition
    id="Ranking"
    component={Ranking as unknown as React.FC<Record<string, unknown>>}
    fps={FPS}
    width={1080}
    height={1920}
    durationInFrames={60}
    defaultProps={sample as unknown as Record<string, unknown>}
    calculateMetadata={({ props }) => {
      const p = props as unknown as Props;
      return {
        durationInFrames: introFrames(p) + p.clips.reduce((n, c) => n + frames(c.seconds), 0),
        width: p.vertical ? 1080 : 1920,
        height: p.vertical ? 1920 : 1080,
      };
    }}
  />
);
