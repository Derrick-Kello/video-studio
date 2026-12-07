# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(Tauri 2 desktop app on macOS. The UI is plain HTML, CSS and JS in a WebKit webview.)

## Users
A solo YouTube creator on their own Mac who already has AI coding tools signed in on their Mac (Claude Code, OpenCode, Codex and similar) and wants to turn ideas into animated videos without a video editor. Inferred from the original request; not confirmed in an interview.

## Product Purpose
Connect the creator's own AI models to a local Remotion workspace with video skills, render animated videos, edit them with FFmpeg and export them ready for a YouTube upload, from one app. Success is a finished, uploaded video without leaving the app.

## Positioning
Bring-your-own-model and local-first: it detects the coding agents already installed on the machine and runs them inside a Remotion project with curated free video skills, instead of selling a hosted video-generation model.

## Operating Context
Long-running jobs (agent runs and renders take minutes) streamed to a log. The creator alternates between writing a prompt, watching the job, previewing the MP4, trimming or reframing it, and publishing. Files live in ~/VideoStudio.

## Capabilities and Constraints
- Create: provider (a detected agent CLI or a local Ollama model; never API keys, decided by the user 2026-12-07), optional model override, format 16:9 or 9:16, idea (the agent picks and combines skills itself from an index of every installed skill; decided by the user 2026-12-07); generate, render current scene, open Remotion Studio.
- Library: import, preview, trim, reframe, join, soundtrack, subtitles track, thumbnail, reveal in folder.
- Publish: export for a manual YouTube Studio upload (MP4, thumbnail, upload sheet, metadata.json). Agents write title, description with chapters, tags and a thumbnail per video. Direct OAuth upload was removed 2026-12-07 because the user's connection did not work.
- Setup: detected agents, tools and local models, skill install/update.
- No cancel for running jobs yet. No build step for the UI.

## Brand Commitments
Name "Video Studio". App icon: gradient play mark (cyan, blue, violet, pink, orange) inside a faint ring on a dark navy glass squircle; source src-tauri/icons/icon-source.svg, rendered with qlmanage and expanded by `tauri icon`. The user rejected the first two looks (2026-12-07) and pinned the style as "apple futuristic".

## Evidence on Hand
No users, testimonials or metrics. Real content is the user's own renders in ~/VideoStudio/renders.

## Product Principles
1. The job in progress is always visible: what is running, what it produced.
2. The video is the hero; chrome stays out of its way.
3. Show what was detected on this machine rather than asking the user to configure it.
4. Use the AI tools already set up on the machine; never ask for API keys.

## Accessibility & Inclusion
WCAG AA contrast, full keyboard use, visible focus, reduced-motion respected. No product-specific needs established.
