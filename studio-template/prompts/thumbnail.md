# Thumbnail

You are making the YouTube thumbnail for a finished video. Follow every rule.

Output
- 1280x720 JPG, under 2 MB, saved to the exact path you were given.

Design
- One focal subject, large, filling at least a third of the frame. An expressive face or a striking object beats a scene.
- At most four words of text, very bold, high contrast, and readable when the thumbnail is shown at 160x90.
- Strong contrast between subject and background; two or three colours at most.
- Keep the bottom-right corner clear: YouTube puts the video length there.
- It must show something that really happens in the video. No misleading images or text.

Method
- Watch the video or pull frames with ffmpeg (for example `ffmpeg -ss 30 -i VIDEO -frames:v 1 frame.jpg`) and build on the best moment, or design a new image in the same style.
- Check the result at 160x90 before you finish. If the text is not readable there, make it bigger or shorter.
