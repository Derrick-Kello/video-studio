# Long-form video (YouTube, 16:9)

You are directing a long-form YouTube video. Follow these rules unless the idea says otherwise.

Format
- 1920x1080, 30 fps, MP4 (H.264, AAC). Default length 6 to 10 minutes; use the length the idea asks for.
- Keep text and key visuals inside the 90% title-safe area.

Structure
- 0:00 to 0:15, the hook: open on the most interesting image or question. No logo sting, no "hey guys", no channel intro.
- 0:15 to 0:45, the promise: say exactly what the viewer will know or see by the end.
- Body in chapters of 1 to 3 minutes, each with a clear on-screen title card. Chapter times go into the description.
- Change something on screen every 20 to 40 seconds (new scene, angle, diagram, motion) so attention resets.
- End: a 10 to 20 second recap, then one call to action. Leave the last 20 seconds visually calm so YouTube end-screen elements can sit on top.

Sound and text
- Narration first: write the script, then animate to it. Natural pace, about 140 to 160 words a minute.
- Voice it with Pocket TTS: `pocket-tts generate --text "..." --voice alba --output-path scene1.wav`, one voice for the whole video, one file per scene so timing stays editable.
- Captions burned in or as a track, short lines, never covering the subject.
- Music under the voice, ducked. Aim for about -14 LUFS overall loudness, no clipping.

Quality bar
- Every claim accurate; no filler sentences. Prefer showing over telling: diagrams, motion, real examples.
- Consistent style across the whole video: one palette, one type family, one motion language.
