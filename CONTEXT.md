# Video Studio context

Desktop AI video studio (Rust + Tauri 2, plain HTML/CSS/JS UI). Signed-in agent CLIs (Claude Code, OpenCode, Codex, Gemini, Cursor, Qwen) or local Ollama make videos in a Remotion workspace at `~/VideoStudio` with ~49 skills. No API keys (user rule). Apple futuristic UI (pinned). Repo: github.com/Derrick-Kello/video-studio (private), releases v0.1.0 to v0.4.0 built by `.github/workflows/release.yml` on `v*` tags.

## Current work

**Goal.** Fold the ClipForge app (`~/Developer/Clipper`, Swift) into Video Studio without changing existing features. v0.3.0 (updates, agent setup, Antigravity) is released.

**Done, slice 1: clipping (uncommitted).** Its own sidebar page, Clips (`#view-clips`, user asked for it apart from Create): link or file, goal, count, length, framing; results list with score, moment and rationale, last run kept in localStorage. `find_clips` in `lib.rs` downloads (yt-dlp) or reads the file, extracts 16 kHz mono audio, installs `@remotion/install-whisper-cpp` at the Remotion version (saved), runs `scripts-app/transcribe.mjs` (whisper.cpp in `.tools/whisper`, word-level), then `clips::sentences` -> `detect` -> `select`, cuts each clip with ffmpeg, renders `src/clips/index.ts` `Clip` at 9:16 with word-timed captions, checks the length, and writes `.youtube.json` metadata. Unlike ClipForge, loudness is not measured. Tests pass; the Clip composition rendered correctly by hand. The full `find_clips` run has not been tried inside the app yet.

**Next.** Rebuild the signed app and install it (check it is idle first). Try Clips end to end. Then slice 2 (YouTube OAuth posting from ClipForge YouTubeAuth/Uploader, tokens in the keychain), slice 3 (TikTok), slice 4 (scheduling queue). Ask before commit, push or release.

## Files

- `src-tauri/src/lib.rs` Tauri commands, generate/run_job/job_continue, footage pause cutting, skills commands
- `src-tauri/src/jobs.rs` saved jobs, continuation brief, recovery from Claude transcripts
- `src-tauri/src/agent_log.rs` stream-json to readable lines, usage-limit detection
- `src-tauri/src/workspace.rs` studio files, skill sources and installer, your-own-skills, earshot venv, agent PATH
- `src-tauri/src/providers.rs` agent CLIs, flags, accounts, models, agent brief
- `src-tauri/src/footage.rs` silence detection and keep ranges
- `src-tauri/src/setup.rs` agent installer catalogue, install and sign-in terminal commands
- `src-tauri/src/ranking.rs` ranking videos: validation, voice lines, clip windows, yt-dlp output, countdown props
- `studio-template/ranking/{index.ts,Ranking.tsx}` app-owned Remotion composition for ranking videos
- `src-tauri/src/clips.rs` Clips (ported from ClipForge): request validation, transcript sentences, moment scoring and selection, caption chunks, metadata
- `studio-template/clips/{index.ts,Clip.tsx,transcribe.mjs}` app-owned 9:16 captioned clip composition and the whisper.cpp transcriber
- `src-tauri/src/workspace.rs` also installs Pocket TTS and earshot (python3.13 + extras) for agents
- `src-tauri/src/{export,clipforge,series,resources,timeline,ffmpeg,proc}.rs` export, ClipForge hand-off, series, attachments, timeline render, edits, process runner
- `studio-template/prompts/*.md` long-form, short-form, thumbnail, series, footage-edit templates
- `ui/index.html`, `ui/app.js`, `ui/style.css` the app UI
- `.github/workflows/release.yml` multi-platform release build
