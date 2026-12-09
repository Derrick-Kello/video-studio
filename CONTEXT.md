# Video Studio context

Desktop AI video studio (Rust + Tauri 2, plain HTML/CSS/JS UI). Signed-in agent CLIs (Claude Code, OpenCode, Codex, Gemini, Cursor, Qwen) or local Ollama make videos in a Remotion workspace at `~/VideoStudio` with ~49 skills. No API keys (user rule). Apple futuristic UI (pinned). Repo: github.com/Derrick-Kello/video-studio (private), releases v0.1.0 and v0.2.0 built by `.github/workflows/release.yml` on `v*` tags.

## Current work

**Goal.** (1) In-app updates, (2) install and sign-in guides for agents, (3) Antigravity CLI as an agent, (4) fold the ClipForge app (`~/Developer/Clipper`, Swift, 60 files, ~11k lines) into Video Studio without changing existing features.

**Done (uncommitted, with Chat, Ranking, yt-dlp, Pocket TTS, earshot).**
- Antigravity: `providers.rs` agent `antigravity` (`agy -p ... --dangerously-skip-permissions --output-format stream-json`), `agent_log.rs` reads its `{"event": ...}` stream. Tested.
- `setup.rs`: fixed installer catalogue per agent (unix/windows command, sign-in command, docs), `install_command`, `terminal_command`. Commands `installers`, `install_agent`, `signin_agent` in `lib.rs`; Setup "Coding Agents" list now has Install / Get It / Sign In / Docs. Antigravity's unix install URL `https://antigravity.google/cli/install.sh` is unverified.
- Updates: `tauri-plugin-updater` + `tauri-plugin-process`, `createUpdaterArtifacts`, pubkey and endpoint `releases/latest/download/latest.json` in `tauri.conf.json`, capabilities, workflow env + `includeUpdaterJson`. Key at `~/.tauri/video-studio.key` (no password), GitHub secret `TAURI_SIGNING_PRIVATE_KEY` set. Sidebar `#update-card` from `checkForUpdate()`. Repo is private, so updates only work once releases are public.
- Signed release build running; install it to /Applications when it finishes.

**ClipForge port plan (not started).** Map: VideoIngestion -> `ytdlp_download`/import; AudioExtraction + Transcription (Apple SpeechAnalyzer) -> whisper.cpp via Remotion's installer or ffmpeg + a local model; MomentDetection/ClipScoring/ClipSelection/QualityControl (~740 lines of pure logic) -> new `clips.rs` with tests; VideoRendering/ClipExporter -> `ffmpeg::fit_args` + Remotion captions; MetadataGeneration -> `export::Meta`; YouTube OAuth/upload/library and TikTok Content Posting API -> new `youtube.rs`/`tiktok.rs` (client ids from the user's own apps, tokens in the OS keychain); PostingStore queue/schedule -> `jobs`-style JSON store. UI: a new "Clips" sidebar page (new job, progress, review with scores, library, posting). Ship in slices: clipping first, then YouTube posting, then TikTok, then scheduling. Ask the user whether to delegate slices to helpers.

**Next.** Install the signed build; ask the user to approve commit, push and a v0.3.0 release (the first release with `latest.json`); start the ClipForge port.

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
- `src-tauri/src/workspace.rs` also installs Pocket TTS and earshot (python3.13 + extras) for agents
- `src-tauri/src/{export,clipforge,series,resources,timeline,ffmpeg,proc}.rs` export, ClipForge hand-off, series, attachments, timeline render, edits, process runner
- `studio-template/prompts/*.md` long-form, short-form, thumbnail, series, footage-edit templates
- `ui/index.html`, `ui/app.js`, `ui/style.css` the app UI
- `.github/workflows/release.yml` multi-platform release build
