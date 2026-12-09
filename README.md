# Video Studio

A desktop app (Rust + Tauri 2) for making animated YouTube videos with your own AI models, editing them with FFmpeg and uploading them to your channel.

## What it does

- **Create.** Pick a model and your platforms (YouTube, YouTube Shorts, TikTok, Instagram Reels), describe the video and the style you want, press Generate. The video is made once: with YouTube ticked it is a 16:9 long-form master, the agent marks its best 20 to 60 second moment, and FFmpeg fits that into one 9:16 cut (blurred fill, nothing cropped) shared by every vertical platform. With only vertical platforms ticked it is a single 9:16 short. The thumbnail comes from the same agent, a frame of the video, or another agent with its own model and Claude account.
- **Prompt templates.** `~/VideoStudio/prompts/long-form.md`, `short-form.md`, `thumbnail.md` and `series.md` are the first instructions each agent gets (structure, pacing, safe zones, loudness, thumbnail rules). Edit them and the next video follows your version. Every installed skill is offered to the agent at once with a one-line summary, and it picks and combines the ones that fit.
  - No API keys. The studio uses the AI tools already set up and signed in on your Mac.
  - Coding agents it finds (Claude Code, OpenCode, Codex CLI, Gemini CLI, Cursor CLI, Qwen Code) run inside the studio folder with every installed skill, on their own accounts, and render the MP4 themselves.
  - Models on a running Ollama write one Remotion scene, which the studio renders.
  - **Claude accounts.** Pick which Claude Code login to run on: your default `~/.claude` login or any Codeship account folder. The studio passes that folder as `CLAUDE_CONFIG_DIR`, so the job uses that account's subscription.
  - **Models.** Claude Code offers fable, opus, sonnet and haiku. OpenCode lists every model from `opencode models`, grouped by provider. Other agents take a model name typed in. Your choice is remembered per agent.
- **Remotion inside.** The studio is a Remotion project at `~/VideoStudio`. "Open Remotion Studio" starts the live editor; "Render current scene" renders `src/Generated.tsx`.
- **Library.** Import footage, preview, then trim, reframe (9:16, 1:1, 4:5, 16:9), join, replace the soundtrack, add an .srt subtitle track or grab a thumbnail. Each edit writes a new file and never touches the original.
- **Chat.** Import a video (or pick one from the Library) and tell the agent what to do: "cut the first 10 seconds", "add captions", "make it vertical for TikTok", "what happens at 0:30?". It uses the agent, model and account picked on Create, replies in the chat, and saves each change as a new version (`renders/chat-<id>-vN.mp4`) without touching the original. Click any version to see it or to keep working from it. The conversation is kept between sessions; its transcript is in `~/VideoStudio/chats/<id>/`.
- **Ranking videos.** The trending "Ranking the funniest..." countdown. Switch Create to Ranking, give it a title, pick a Pocket TTS voice and list 2 to 10 clips best first, each a TikTok/YouTube link or a file with an optional label and start/end (8 seconds by default). The studio downloads links with yt-dlp, trims each clip, voices "Ranking ..." and "Number 3. Label." and renders its own Remotion composition (`studio-template/ranking/`): title bar, a rank list down the left filling in as each rank is revealed, a popping rank badge, the clip over a blurred copy of itself, and each creator's handle on screen and in the description. No agent runs, so it costs no AI usage. Only repost clips you have the right to; YouTube does not monetise compilations of other people's videos without real commentary.
- **Download from a link.** Library has a box that downloads any TikTok, YouTube or other yt-dlp-supported video into the studio. yt-dlp's standalone build is installed into `~/VideoStudio/.tools/yt-dlp` and refreshed by Install or Update All.
- **Edit my footage.** Switch Create to Edit My Footage, add or drop your raw recordings, and choose what to do: cut pauses and silences (Natural or Tight), captions, motion graphics, music and sound effects, plus free-form notes for the editor. FFmpeg finds the silences and keeps only the talking with a little air around each cut; when that is all you asked for, no agent runs and no AI usage is spent. Otherwise the tightened clips go to the agent with `prompts/footage-edit.md`, which keeps your words and face as recorded and builds captions, graphics and sound on layers above them.
- **Your own skills.** Setup lists every skill with an on/off switch; switched-off skills move to `.claude/skills-off`, so no agent sees them. Add your own from a GitHub repo (`owner/name`, a URL, or a link to a folder inside it) or from a folder on your Mac; they are remembered in `~/VideoStudio/my-skills.json` and updated with the rest by Install or Update All. Skills you added can be removed.
- **Continue on another model.** Every generation is saved as a job in `~/VideoStudio/jobs/<id>/` (the full brief, its settings and a transcript of what each agent did). When an agent hits a usage, rate or credit limit, crashes, or the app closes mid-run, the job shows under Unfinished on Create. Pick any agent, model or Claude account and press Continue: the new model gets the original brief plus a handoff (who stopped and why, every file changed since the job began, the last 40 steps) and finishes the work instead of starting over. If the video already exists, only the finishing steps run (series note, thumbnail, vertical cut).
- **Resources.** Attach files to a video on Create with Add Files or by dropping them on the window: product shots, logos, footage, music, documents or style examples. Mark each as "Use in video" or "Reference only" and add a note. They are copied into `public/resources/<video>/` (Remotion's `staticFile()` loads them), reference videos get frames pulled so agents can look at them, and the prompt tells the agent what each file is with firm rules: assets appear as provided (cropped, scaled and animated, never redrawn or recoloured), references only guide look and pacing. The thumbnail agent gets the same files.
- **Series.** Create a series with a bible (premise, audience, tone, characters, look, an episode pattern and rules) in `~/VideoStudio/series/<name>/`. Pick it on Create and every episode prompt carries the Series Context Protocol from `prompts/series.md`: the bible, every earlier episode's notes (older ones shortened to their logline), the rules, and the episode number. The agent follows the pattern beat by beat, keeps characters, look and skills consistent, reuses `assets/`, and writes `episodes/NN.md` (summary, characters, new canon, open threads, next hook, look, skills used) for the next episode to build on. If it skips the note, a short one is saved so the chain never breaks.
- **Activity log.** Agents stream their work: the skills on offer, each skill they open, every command and file write, their messages, the time and cost, and a closing list of skills used. Expand makes the log tall.
- **Edit.** A timeline you control: add renders or footage, split at the playhead, set a segment's start and end, drag segments to reorder (or use the arrow keys), delete parts, play the whole timeline, and export a new 16:9 or 9:16 file. Clips of different sizes are letterboxed and silent clips get silence, so anything joins cleanly. The timeline is saved between sessions. For changes inside an animation (moving a title, retiming a scene), use Open Remotion Studio.
- **Export for YouTube.** Pick a video and a folder. You get the MP4 named after its title, `thumbnail.jpg`, `metadata.json` and `upload-sheet.txt` with the title, description (with chapters), tags, audience, altered content answer and visibility, in the order YouTube Studio asks. Agents write that metadata and the thumbnail when they make the video, so the form is already filled in.
- **Appearance.** System, Light or Dark from the switch at the bottom of the sidebar. The native sidebar material follows the choice too.
- **Agent setup.** Setup lists every supported tool (Claude Code, OpenCode, Codex, Gemini CLI, Antigravity CLI, Cursor CLI, Qwen Code, Ollama) with an Install button that runs its official installer, a Sign In button that opens a terminal on its login command, and its docs. The commands live in `src-tauri/src/setup.rs`; the app runs nothing else.
- **Setup.** Shows the agents, tools and Ollama models it found, and installs or updates the video skills.

## Updates

The app checks GitHub for a newer release when it starts and shows an "Update and Restart" card in the sidebar. Releases are signed with the key in `~/.tauri/video-studio.key` (stored in the repo as the `TAURI_SIGNING_PRIVATE_KEY` secret); the app only installs updates that match the public key in `tauri.conf.json`. Keep a backup of that key: without it, released apps can never update again. Updates are read from the latest release's `latest.json`, so the repository (or at least its releases) must be public for other people's apps to see them.

Local release builds need the key too: `TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.tauri/video-studio.key)" npx tauri build`.

## Download

Installers for macOS (Apple Silicon and Intel), Windows and Linux are on the [Releases](../../releases) page. They are built by `.github/workflows/release.yml` whenever a version tag is pushed:

```sh
git tag v0.1.1 && git push origin v0.1.1   # bump "version" in src-tauri/tauri.conf.json first
```

The builds are not code-signed yet: on macOS right-click the app and choose Open the first time, and on Windows confirm the SmartScreen prompt.

## Run it

Needs Rust, Node 18+, git and FFmpeg (`brew install ffmpeg`).

```sh
npm install
npm run dev      # development
npm run build    # .app / .dmg in src-tauri/target/release/bundle
cd src-tauri && cargo test
```

On first launch the app creates `~/VideoStudio`, installs the Remotion packages when first needed and downloads the skills below.

## Video skills

All free, no MCP servers. They go into `~/VideoStudio/.claude/skills` (Claude Code, OpenCode) with `.agents/skills` linked to it (Codex).

| Skill | Source | What it adds | License |
|---|---|---|---|
| remotion-* (10 skills) | [remotion-dev/skills](https://github.com/remotion-dev/skills) | Official Remotion know-how: create, render, captions, media, maps | Remotion license (free for individuals and teams of 3 or fewer) |
| hyperframes and 7 more | [heygen-com/hyperframes](https://github.com/heygen-com/hyperframes) | HTML-to-video rendering, slideshows, captions, style sampling, re-creating a reference video | see repo |
| lemo-opuscar | [lemomo-ai/lemo-opuscar](https://github.com/lemomo-ai/lemo-opuscar) | 98 film styles (cel anime, rubber hose, newsreel, ukiyo-e...) built in code; clones its library to `~/lemo-opuscar` on first use | MIT |
| onetake | [feitangyuan/onetake](https://github.com/feitangyuan/onetake) | One continuous camera move that carries objects between scenes | PolyForm Noncommercial |
| anything2explainer | [Vincentwei1021/anything2explainer](https://github.com/Vincentwei1021/anything2explainer) | Topic or document to narrated motion-graphics explainer (Remotion, TTS, subtitles, chapters) | PolyForm Noncommercial |
| manim-video | [browser-use/video-use](https://github.com/browser-use/video-use) | 3Blue1Brown-style math and technical animation with Manim | MIT |
| claude-shorts | [AgriciDaniel/claude-shorts](https://github.com/AgriciDaniel/claude-shorts) | Long video to vertical Shorts with Remotion | MIT |
| claude-animated-shorts | [mromidev/claude-animated-shorts](https://github.com/mromidev/claude-animated-shorts) | Animated story Shorts: 2D characters in a 3D world (three.js) | MIT |
| 21 editing skills (reel-style-clone, hook-splitter, edl-tighten, video-qa, sound-design...) | [mrpaidsocial/mrpaidsocial-video-editor-agent](https://github.com/mrpaidsocial/mrpaidsocial-video-editor-agent) | Short-form editing end to end: style cloning, hooks, b-roll, captions, sound design, frame-level QA | No license file; several skills call paid services (ElevenLabs, Arcads, OpenArt) and are skipped unless those are set up |
| earshot, real-sound | [Leonxlnx/earshot](https://github.com/Leonxlnx/earshot) | Makes sounds from words and listens for the agent (loudness, sync, realness). Its `earshot` command is installed in `~/VideoStudio/.tools/earshot` with its listening, measuring and image extras (on a Python that PyTorch supports, so the first install downloads PyTorch) and put on PATH for agents | MIT |
| Pocket TTS (tool) | [kyutai-labs/pocket-tts](https://github.com/kyutai-labs/pocket-tts) | The narration voice for every video: natural, human-sounding speech on the CPU with no API key, 20+ voices and voice cloning from a sample. The installer downloads its standalone binary into `~/VideoStudio/.tools/pocket-tts` and agents get it on PATH; briefs and templates tell them to narrate with it | MIT (each voice has its own licence) |
| foley | [ekcheungAI/foley-skill](https://github.com/ekcheungAI/foley-skill) | Sound effects from the free Openverse API (CC0), placed on the frame and checked with earshot | MIT |
| real-sfx | [Clipwing/skills](https://github.com/Clipwing/skills) | Real recorded sound effects placed on the exact frame, plus 78 CC0 UI sounds | Scripts MIT, bundled sounds CC0 |

Onetake and anything2explainer are noncommercial. A monetized channel counts as commercial use, so ask their authors first or pick another skill for those videos. anything2explainer narration needs `pip install edge-tts kokoro soundfile` and `brew install espeak-ng`; manim-video needs `pip install manim`.

## Uploading to YouTube

1. On the Publish page, check the filled-in title, description and tags, then press Export for YouTube and choose a folder.
2. Press Open YouTube Studio, then Create > Upload videos, and drop in the exported MP4.
3. Copy each field from `upload-sheet.txt`, upload `thumbnail.jpg`, and set the audience, altered content and visibility it lists.

## Layout

```
src-tauri/src/
  lib.rs        Tauri commands
  providers.rs  agent CLI detection and flags, Ollama discovery and chat
  workspace.rs  ~/VideoStudio template, skill installer, media listing
  ffmpeg.rs     edits as ffmpeg argument lists
  export.rs     YouTube export: upload sheet, thumbnail, metadata checks
  proc.rs       process runner that streams output to the log panel
studio-template/  Remotion project copied into ~/VideoStudio
ui/               plain HTML, CSS and JS (no build step)
```
