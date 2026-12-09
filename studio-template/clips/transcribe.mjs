// App-owned: transcribes a 16 kHz mono WAV on this computer with whisper.cpp (installed once into
// .tools/whisper by Remotion's installer) and writes timestamped segments as JSON.
// Usage: node scripts-app/transcribe.mjs <input.wav> <output.json> [model]
import { downloadWhisperModel, installWhisperCpp, transcribe } from "@remotion/install-whisper-cpp";
import fs from "node:fs";
import path from "node:path";

const [, , input, output, model = "base"] = process.argv;
const whisperPath = path.join(process.cwd(), ".tools", "whisper");
const version = "1.5.5";

await installWhisperCpp({ to: whisperPath, version, printOutput: false });
await downloadWhisperModel({ model, folder: whisperPath, printOutput: false });
const result = await transcribe({ inputPath: input, whisperPath, whisperCppVersion: version, model, tokenLevelTimestamps: false, printOutput: false });
const segments = result.transcription
  .map((t) => ({ start: t.offsets.from / 1000, end: t.offsets.to / 1000, text: t.text.trim() }))
  .filter((s) => s.text && s.end > s.start);
fs.writeFileSync(output, JSON.stringify(segments));
console.log(`transcribed ${segments.length} segments`);
