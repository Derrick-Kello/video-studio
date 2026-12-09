# Video Studio context

Desktop AI video studio (Rust + Tauri 2, plain HTML/CSS/JS UI). Signed-in agent CLIs (Claude Code, OpenCode, Codex, Gemini, Cursor, Qwen) or local Ollama make videos in a Remotion workspace at `~/VideoStudio` with ~49 skills. No API keys (user rule). Apple futuristic UI (pinned). Repo: github.com/Derrick-Kello/video-studio (private), releases v0.1.0 to v0.4.1 (Clips in v0.4.0; Chat plan mode, YouTube skills, Creative Commons footage and the startup fix in v0.4.1) built by `.github/workflows/release.yml` on `v*` tags.

## Current work

**Goal.** Chat plan mode with the YouTube agent skill and research skills. v0.4.0 (Clips from ClipForge) is released.

**Done (uncommitted).** Skill sources added in `workspace.rs`: `jakeschincariol/youtube-agent-skill` (`skills/*`, the eleven yt-* skills) and `gupsammy/claudest` (`search-youtube` via yt-dlp, `extract-frames`). Chat redesigned: header switch "Edit a Video / Plan a Video" (gliding thumb); Edit shows the player, versions and the Library/Import row; Plan shows a plan sheet with a research tracker (`planTrack` in `app.js` lights Search YouTube, Study videos, Check licenses, Write plan from real log lines), the plan rendered from Markdown by `planDom` (text nodes only), Copy and Use in Create. The composer has the agent chip and a send button that turns blue only with text. Problems (no agent, no video) show as a note in the conversation instead of only in the log. Fixed: a saved Create mode that no longer exists (`clips`) made `createMode()` throw at startup, so `boot()` never ran and Send did nothing; `createMode()` and `createModeSaved()` fall back to New Video. Plan mode calls `chat_send` with `plan: true` -> `chat_plan` in `lib.rs`: installs skills if `yt-viral` is missing, ensures yt-dlp, runs the agent on `providers::plan_brief` (research with `PLAN_SKILLS`, references downloaded to `chats/<id>/refs/`, plan written to `chats/<id>/plan-<N>.md`, no video). The reply carries the plan; "Use in Create" pastes it into Create's idea. Plan mode works without a video. Not yet run with a real agent. Real YouTube footage: `providers::REUSE_RULES` (in the Create, Chat and Plan briefs) lets agents find videos with YouTube's Creative Commons search filter, require yt-dlp's `license` field to say Creative Commons (titles saying "no copyright" do not count), download into `public/footage/`, and credit `Footage: TITLE by UPLOADER (URL), CC BY`. `run_agent` ensures yt-dlp before every agent run. Commands checked by hand.

**Next.** ClipForge slices 2 to 4: YouTube OAuth posting, TikTok, scheduling queue. Ask before commit, push or release.

## Files

- `src-tauri/src/lib.rs` Tauri commands, generate/run_job/job_continue, footage pause cutting, skills commands, chat edit and plan modes, Clips
- `src-tauri/src/jobs.rs` saved jobs, continuation brief, recovery from Claude transcripts
- `src-tauri/src/agent_log.rs` stream-json to readable lines, usage-limit detection
- `src-tauri/src/workspace.rs` studio files, skill sources and installer, your-own-skills, earshot venv, agent PATH
- `src-tauri/src/providers.rs` agent CLIs, flags, accounts, models, agent, chat and plan briefs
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
