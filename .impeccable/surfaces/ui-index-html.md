---
version: 1
slug: "ui-index-html"
primary_target: "ui/index.html"
related_targets: []
---

Scope: the whole Video Studio app UI (Create, Library, Publish, Setup, activity log) plus the app icon. Mode: operate.
Audience and job: a solo YouTube creator on a Mac turning ideas into animated videos with their own AI models, watching long jobs, trimming, publishing.
Constraints: plain HTML/CSS/JS, no build step, Tauri WebKit webview on macOS, native sidebar vibrancy, WCAG AA, keyboard, reduced motion, light and dark following the system. Keep every element id used by app.js.
Chosen direction: Apple futuristic, pinned by the user ("I want an apple futuristic Ui", 2026-12-07). Replaces the rolled Marquee direction, which the user rejected ("I hate the colors and styles"). Memorable moment: the status island lighting up with the multicolour glow while a video generates.
Unresolved: none.

## Direction contract

THESIS: A Mac-native studio from the Liquid Glass era. Familiar macOS structure, and the one futuristic moment is the job itself: a floating glass status island that glows while your AI directs a video. Refuses web-dashboard chrome and themed costumes.
OWN-WORLD: Native sidebar material, SF Pro system type at macOS sizes (13px body, 28px bold titles), System Settings-style grouped rows, capsule buttons, macOS segmented control and switches, system blue #0071e3 only on primary actions and focus, green/red only for status, black rounded cinema screen, Apple Intelligence-style conic glow (blue, violet, pink, orange, cyan) only on live jobs. Light and dark both.
STORY: The creator sees which agents were found, picks one, writes an idea, presses Generate, watches the island glow and count time, previews on the screen, then edits in Library or publishes.
FIRST VIEWPORT: Sidebar left with traffic lights, Studio and Machine sections, agent status at the foot. Content: status island centred in the toolbar; large title; grouped Model/Override rows, format segmented control, idea field and blue Generate capsule on 5 columns; black screen on 7 columns with scene controls under it. Activity log collapsed at the bottom, opens when a job starts.
FORM: seed:5da263db261bd68f (the earlier roll; its Marquee world was replaced by the user pin "I want an apple futuristic Ui"; the island concept is the builder's first-surface choice within that pin)
FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
