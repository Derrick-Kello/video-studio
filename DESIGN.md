---
name: Video Studio
description: A Mac-native studio where your own AI models direct animated videos.
colors:
  system-blue: "#0071e3"
  system-blue-pressed: "#0064ca"
  link-blue: "#0066cc"
  link-blue-dark: "#4aa3ff"
  focus-ring: "rgb(0 113 227 / 0.45)"
  focus-ring-dark: "rgb(64 150 255 / 0.55)"
  status-green: "#248a3d"
  status-green-dark: "#30d158"
  status-red: "#d70015"
  status-red-dark: "#ff6961"
  glow-blue: "#2d7bff"
  glow-violet: "#9b5cff"
  glow-pink: "#ff5fa2"
  glow-orange: "#ff9f43"
  glow-cyan: "#3ee0ff"
  window-gray: "#f5f5f7"
  window-gray-dark: "#16161a"
  group-white: "#ffffff"
  group-dark: "rgb(255 255 255 / 0.045)"
  sidebar-fallback: "#e8e8ed"
  sidebar-fallback-dark: "#232328"
  label: "#1d1d1f"
  label-dark: "rgb(255 255 255 / 0.92)"
  label-secondary: "#616166"
  label-secondary-dark: "rgb(235 235 245 / 0.62)"
  label-tertiary: "#8a8a8f"
  control-fill: "rgb(116 116 128 / 0.1)"
  control-fill-hover: "rgb(116 116 128 / 0.16)"
  control-fill-dark: "rgb(255 255 255 / 0.08)"
  separator: "rgb(0 0 0 / 0.08)"
  separator-dark: "rgb(255 255 255 / 0.08)"
  cinema-black: "#050506"
  glass: "rgb(255 255 255 / 0.72)"
  glass-dark: "rgb(40 40 46 / 0.62)"
typography:
  title:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, system-ui, sans-serif"
    fontSize: "28px"
    fontWeight: 700
    lineHeight: 1.1
    letterSpacing: "-0.022em"
  lede:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.45
  headline:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 600
    lineHeight: 1.45
  body:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.45
    letterSpacing: "-0.003em"
  caption:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: 1.45
  section-label:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, system-ui, sans-serif"
    fontSize: "11px"
    fontWeight: 600
  mono:
    fontFamily: "ui-monospace, SF Mono, Menlo, monospace"
    fontSize: "11.5px"
    fontWeight: 400
    lineHeight: 1.6
rounded:
  sm: "8px"
  segmented: "10px"
  md: "12px"
  lg: "16px"
  capsule: "999px"
spacing:
  row-gap: "6px"
  control-gap: "8px"
  stack: "14px"
  row-inset: "14px"
  grid-gap: "28px"
  pane: "40px"
components:
  button-primary:
    backgroundColor: "{colors.system-blue}"
    textColor: "{colors.group-white}"
    rounded: "{rounded.capsule}"
    padding: "0 16px"
    height: "30px"
  button-primary-hover:
    backgroundColor: "{colors.system-blue-pressed}"
  button-primary-large:
    backgroundColor: "{colors.system-blue}"
    textColor: "{colors.group-white}"
    rounded: "{rounded.capsule}"
    padding: "0 22px"
    height: "38px"
  button-secondary:
    backgroundColor: "{colors.control-fill}"
    textColor: "{colors.label}"
    rounded: "{rounded.capsule}"
    padding: "0 16px"
    height: "30px"
  button-secondary-hover:
    backgroundColor: "{colors.control-fill-hover}"
  button-plain:
    textColor: "{colors.label}"
    rounded: "{rounded.capsule}"
    padding: "0 8px"
    height: "30px"
  input:
    backgroundColor: "{colors.control-fill}"
    textColor: "{colors.label}"
    rounded: "{rounded.sm}"
    padding: "0 10px"
    height: "30px"
  group:
    backgroundColor: "{colors.group-white}"
    rounded: "{rounded.md}"
  group-row:
    padding: "6px 8px 6px 14px"
    height: "44px"
  segmented:
    backgroundColor: "{colors.control-fill}"
    rounded: "{rounded.segmented}"
    padding: "2px"
  segmented-selected:
    backgroundColor: "{colors.group-white}"
    rounded: "{rounded.sm}"
    height: "32px"
  sidebar-tab:
    textColor: "{colors.label}"
    rounded: "{rounded.sm}"
    padding: "0 10px"
    height: "30px"
  sidebar-tab-active:
    backgroundColor: "{colors.control-fill-hover}"
  chip:
    backgroundColor: "{colors.control-fill}"
    rounded: "{rounded.capsule}"
    padding: "4px 11px"
  status-island:
    backgroundColor: "{colors.glass}"
    rounded: "{rounded.capsule}"
    padding: "0 14px 0 10px"
    height: "36px"
  status-island-live:
    height: "42px"
    width: "380px"
  cinema-screen:
    backgroundColor: "{colors.cinema-black}"
    rounded: "{rounded.lg}"
---

# Design System: Video Studio

## Overview

**Creative North Star: "The Quiet Studio, One Live Light"**

Video Studio looks like an app Apple might ship on macOS in the Liquid Glass era. The structure is deliberately familiar: a translucent native sidebar with traffic lights, System Settings-style grouped rows, capsule buttons, a segmented control, switches, and SF Pro at macOS sizes. Nothing in the resting UI is themed. Color stays almost absent so the black cinema screen and the user's own renders carry the room.

The one futuristic moment is the job. A floating glass status island sits centered in the toolbar, and while an AI agent generates or renders, it widens and a slow conic glow in blue, violet, pink, orange and cyan circles it. The same glow halos the cinema screen and a faint ambient wash rises behind the content pane. When the job ends, the light goes out. The glow means "your AI is working right now" and nothing else.

Density follows macOS: 13px body, 30px controls, 44px rows, generous 28px gutters. Light and dark appearance are both first-class. They follow the system setting by default, and an Appearance switch (System, Light, Dark) in the sidebar foot overrides it at the user's request (2026-12-07), setting both the web tokens (`html.dark`) and the native window theme so the sidebar material matches. The user rejected an earlier themed direction (Marquee) and two earlier icon looks, and pinned the style as "apple futuristic". Web-dashboard chrome and costume themes are out.

**Key Characteristics:**
- Native macOS structure: vibrancy sidebar, grouped rows, capsules, segmented control, switches.
- System type only (SF Pro via `-apple-system`, SF Mono for paths, logs and timers).
- System blue reserved for primary actions, focus, selection and sidebar icon tint.
- Green and red only for status.
- One glass surface (the status island) and one light (the conic glow), both tied to live jobs.
- A black, rounded cinema screen as the hero of every preview.
- Light and dark appearance, plus increased-contrast and reduced-motion fallbacks.

## Colors

A near-monochrome macOS palette of system grays and translucent fills, with one blue for intent, green and red for status, and a five-hue spectrum that exists only while a job runs.

### Primary
- **System Blue** (`system-blue`): the fill of primary capsule buttons (Generate Video, Upload to YouTube, Connect Channel). The same hex in light and dark. Pressed and hover state darkens to **Pressed Blue** (`system-blue-pressed`).
- **Link Blue** (`link-blue`, `link-blue-dark`): text-weight blue for sidebar tab icons and inline links, brightened in dark mode so it reads on vibrancy.
- **Focus Ring** (`focus-ring`, `focus-ring-dark`): the 3 to 3.5px translucent blue halo on every focused control, and the text selection color.

### Secondary
- **Status Green** (`status-green`, `status-green-dark`): idle-ready dot in the island, detected-agent dots, done checkmark, and the "on" track of switches.
- **Status Red** (`status-red`, `status-red-dark`): failed job glyph and failure text in the island. Nowhere else.

### Tertiary
- **Live Spectrum** (`glow-blue`, `glow-violet`, `glow-pink`, `glow-orange`, `glow-cyan`): the conic gradient that rotates around the status island and blurs behind the cinema screen during generate and render jobs. It echoes the app icon's gradient play mark.

### Neutral
- **Window Gray** (`window-gray`, `window-gray-dark`): content pane background.
- **Group White** (`group-white`, `group-dark`): grouped-row containers, textareas, the selected segment. In dark mode it is a 4.5% white lift, not a solid gray.
- **Sidebar Fallback** (`sidebar-fallback`, `sidebar-fallback-dark`): shown only when native vibrancy is unavailable; with vibrancy the body is transparent.
- **Labels** (`label`, `label-secondary`, `label-tertiary` and dark variants): primary text, secondary text (hints, ledes, log, placeholders), tertiary (inactive dots).
- **Control Fill** (`control-fill`, `control-fill-hover`, `control-fill-dark`): the translucent gray behind inputs, secondary buttons, chips, segmented tracks and hovered sidebar rows.
- **Separator** (`separator`, `separator-dark`): 0.5px hairlines between rows and around groups.
- **Cinema Black** (`cinema-black`): the screen face and thumbnails, with a subtle radial lift to `#17171c` at the top. Black in both appearances.
- **Glass** (`glass`, `glass-dark`): the status island fill, always with backdrop blur.

### Named Rules
**The Blue Means Do Rule.** System blue appears on the primary action of a view, focus rings, the current-item selection ring, sidebar icons and links. Secondary actions are gray capsules. A view never has more than one blue filled button in a group.

**The Status Only Rule.** Green and red mean ready/done and failed. They are never decoration, never a brand accent.

**The Live Light Rule.** The spectrum glow appears only while a generate or render job is running, on the island, the cinema screen halo and the ambient pane wash. It never appears at rest, on hover, or on any other component.

## Typography

**Display Font:** none. Titles use the system face.
**Body Font:** SF Pro via `-apple-system, BlinkMacSystemFont, "SF Pro Text", system-ui`
**Label/Mono Font:** SF Mono via `ui-monospace, "SF Mono", Menlo`

**Character:** The type is the platform's own. It reads like a first-party Mac app because it is the same face at the same sizes Apple uses.

### Hierarchy
- **Title** (700, 28px, 1.1, -0.022em): one per view, the macOS large title ("New Video", "Library").
- **Lede** (400, 14px): the one-line description under the title, in secondary label color, max 70ch.
- **Headline** (600, 13px): group headings above grouped rows and the island's job title.
- **Body** (400 to 500, 13px, 1.45): rows, controls, buttons. Row labels are 500.
- **Caption** (400, 12px): hints, island state line, chips, small buttons.
- **Section Label** (600, 11px, sentence case): sidebar section headings ("Studio", "Machine") and the activity log bar, in secondary label color.
- **Mono** (11.5px, 1.6): file paths, the workspace path, inline code, the activity log, and the island timer (500, 12px, tabular numerals).

### Named Rules
**The Platform Voice Rule.** No webfonts and no display face. If a size is not on this ramp, it does not exist in macOS either.

**The Tabular Time Rule.** Anything that counts (job timer, durations, file sizes) uses tabular numerals so digits do not jitter.

## Layout

The window is a two-column grid: a 228px sidebar and a flexible content pane. The sidebar reserves 52px at the top for the overlay title bar and traffic lights; the agent status chip and workspace path sit at its foot.

The content pane scrolls under a 56px toolbar that blurs and fades the content beneath it, with the status island centered. The pane pads 64px top, 40px sides and bottom, and caps views at 1180px. Views use a 12-column grid with 28px gutters; Create splits 5 columns of controls against 7 columns of screen. Below 1180px window width, 5, 6 and 7-column spans collapse to full width.

Vertical rhythm inside a column is a 14px stack. Grouped rows are 44px minimum with 14px leading inset. The activity log docks at the bottom of the pane, 34px collapsed, adding a 140px log when open.

## Elevation & Depth

Depth comes from translucency and hairlines first, shadows second. Groups sit on the pane with a 0.5px inset line and a 1px ambient shadow, close to flat. Real lift is reserved for three things: the glass island, the cinema screen, and the white switch knob. Library thumbnails lift 2px on hover.

### Shadow Vocabulary
- **Group hairline** (`box-shadow: inset 0 0 0 0.5px var(--group-line), 0 1px 2px rgb(0 0 0 / 0.04)`): grouped-row containers, textarea, empty states.
- **Glass float** (`0 10px 30px -10px rgb(0 0 0 / 0.25), 0 1px 3px rgb(0 0 0 / 0.08)`; dark `0 14px 40px -12px rgb(0 0 0 / 0.7), 0 1px 2px rgb(0 0 0 / 0.4)`): the status island, with a 0.5px inner glass line.
- **Screen drop** (`0 20px 50px -24px rgb(0 0 0 / 0.55)`): the cinema screen.
- **Thumb** (`0 4px 14px -8px rgb(0 0 0 / 0.5)`, hover `0 12px 24px -12px rgb(0 0 0 / 0.55)`): library thumbnails.
- **Primary button** (`0 1px 2px rgb(0 0 0 / 0.15), inset 0 0.5px 0 rgb(255 255 255 / 0.25)`): the blue capsule's slight bevel.

### Named Rules
**The One Glass Rule.** The status island is the only frosted glass surface in the content area (`blur(28px) saturate(1.6)`). The sidebar gets real native vibrancy from the window; the toolbar uses a 10px blur fade, not a glass panel. Do not frost cards, groups or dialogs.

## Shapes

Continuous macOS rounding at four steps: 8px for inputs, sidebar rows and segments; 12px for groups, textareas and thumbnails; 16px for the cinema screen and empty states; full capsules for buttons, chips, switches and the island. The segmented track is 10px so its 8px segments nest with a 2px inset. Borders are never drawn as strokes; containers use 0.5px inset hairlines instead. Icons are 16px line glyphs, 1.7 stroke, round caps and joins (17px in the sidebar).

## Components

### Buttons
Quiet capsules that press slightly under the finger.
- **Shape:** full capsule (999px), 30px tall; large is 38px with 22px padding and 14px text; small is 24px with 12px text.
- **Primary:** System Blue fill, white 600 text, faint bevel shadow. One per group.
- **Secondary:** control-fill gray capsule, 500 text, darker fill on hover.
- **Plain:** no fill, 8px padding, fill appears on hover. Used in toolbars and the log bar.
- **Hover / Focus:** 160ms background change; `scale(0.97)` on press; 3.5px blue focus ring; disabled at 40% opacity.

### Chips
- **Style:** control-fill capsule, 12px 500 text, 4px 11px padding. Read-only tags (installed skills), not filters.

### Cards / Containers
- **Corner Style:** 12px.
- **Background:** Group White (dark: 4.5% white lift).
- **Shadow Strategy:** group hairline (see Elevation).
- **Border:** none; 0.5px inset line.
- **Internal Padding:** rows carry their own padding (6px 8px 6px 14px), separated by 0.5px bottom hairlines, last row clean.

### Inputs / Fields
- **Style:** 30px, control-fill background, no border, 8px radius, 13px 400 text. Selects use a custom up-down chevron. Inside a row, the field takes 62% of the width.
- **Textarea:** group background with hairline, 12px radius, 10px 12px padding, no resize.
- **Focus:** 3.5px translucent blue ring, 160ms.
- **Disabled:** 45% opacity.

### Segmented control
Two equal segments on a control-fill track (2px padding, 10px radius). The selected segment is Group White with a small shadow (dark: 16% white). Each format segment carries a tiny outline frame glyph (wide or tall).

### Switch
38 by 22px capsule, gray track, white 18px knob with a soft shadow. On is Status Green; the knob slides 16px with the spring curve `cubic-bezier(0.32, 0.72, 0, 1)` over 220ms.

### Navigation
Sidebar tabs are 30px rows, 8px radius, 13px 500 label with a link-blue line icon. Hover shows control-fill; active shows the stronger fill. Section headings are 11px 600 secondary labels. No active accent bar, no colored background.

### Status island (signature)
A 36px glass capsule centered in the toolbar, minimum 260px. At rest it shows a green dot, "Ready" and a hint. When a job starts it springs to 42px tall and 380px wide over 420ms (`cubic-bezier(0.32, 0.72, 0, 1)`), swaps the dot for a spinner, and shows a mono tabular timer on the right. During generate and render jobs a 1.5px conic spectrum ring rotates every 3.2s with an 18px blurred bloom at 35% opacity. Done shows a green check; failed shows a red alert and red state text. It is `role="status"` with `aria-live="polite"`.

### Cinema screen (signature)
A 16:9 black panel, 16px radius, radial lift at the top and a 0.5px white inner line. Video sits inside with `object-fit: contain`. While generating, a blurred spectrum halo rotates behind it at 55% opacity every 4s. The empty state is centered, muted, with a 44px thin icon.

## Motion

Two curves: `--ease-out` cubic-bezier(0.23, 1, 0.32, 1) for things entering or reacting, `--ease-in-out` cubic-bezier(0.77, 0, 0.175, 1) for things moving on screen. UI motion stays under 300ms, animates only transform, opacity and small blurs, never follows a keyboard action, and stops under Reduce Motion. The nine moments: the making screen (frames lighting in sequence, a scanning light, live stages from the agent's activity), the render reveal (blur to sharp), page sections rising in with a 35ms stagger, the status island text blurring through changes, the pressed button's light sweep while its job runs, the sidebar pill gliding between pages, library and episode lists cascading in, the activity drawer easing open, and timeline segments sliding to their new place. Infinite loops exist only while a job runs.

## Do's and Don'ts

### Do:
- **Do** use system type and the 13px body, 28px title ramp for every new view.
- **Do** build settings and options as grouped rows inside a 12px rounded group.
- **Do** keep exactly one blue capsule as the primary action of a group; everything else is a gray or plain capsule.
- **Do** tie the spectrum glow to the running state of a generate or render job and remove it when the job ends.
- **Do** define every new color for both light and dark appearance, and let `prefers-contrast: more` swap glass for solid and strengthen hairlines.
- **Do** list models only from tools detected and signed in on this machine (agent CLIs, local Ollama), shown as status rows with green dots.
- **Do** respect reduced motion by removing all animation and transition.

### Don't:
- **Don't** add an API-key field or any key-entry UI. The user decided models come only from tools already signed in on the machine.
- **Don't** use blue for decoration, headings, badges or secondary buttons.
- **Don't** use green or red for anything that is not a status.
- **Don't** show the spectrum glow at rest, on hover, on buttons, or on any job other than generate and render.
- **Don't** frost additional surfaces with glass; the island is the only one.
- **Don't** add webfonts, a display face, or uppercase tracked labels.
- **Don't** use web-dashboard chrome (top nav bars, stat cards, colored side accents) or themed costumes like the rejected Marquee look.
