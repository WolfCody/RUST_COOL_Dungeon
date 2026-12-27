# Wolf Haven soundtrack

- Track: Viking Intro (Loop)
- Composer and artist: Alexander Nakarada (CreatorChords)
- Artist page: https://creatorchords.com/music/viking-intro-loop/
- License: Creative Commons Attribution 4.0 International, https://creativecommons.org/licenses/by/4.0/
- Artist's original download: https://d19p7hqu4j8vx0.cloudfront.net/media/media/data/mp3s/Viking_Intro_Loop.mp3
- Redistributed source: https://github.com/brianmiller/phvalheim-server/tree/main/website/media/audio
- Changes: re-encoded as a smaller stereo VBR MP3 for Android; the embedded cover image was omitted. No edits to the recording or arrangement.
- License is independent of the game's software license. Credit is also shown in the in-game About screen.

## Original jukebox tracks

- Blue Hour / Синий час (0:22): `wolf_haven_blue_hour.ogg`
- Market Lanterns / Фонари у магазина (0:27): `wolf_haven_market_lanterns.ogg`

The melodies and synthesis were created for RUST COOL Dungeon. No external
performances, samples, or recordings were used. The tracks and their
reproducible source, `tools/render_wolf_haven_jukebox.py`, are distributed
with the game under GPL-3.0-or-later. This does not change the original
Viking Intro (Loop) attribution or license above.

## Winter fireworks

The two 16-second arrangements use synthesized bells, harp and bowed tones.
Run `python3 tools/render_holiday_show.py` with NumPy and FFmpeg to render them.

- New Year — `wolf_haven_new_year.ogg` uses the traditional Scottish melody
  [Auld Lang Syne](https://hymnary.org/tune/auld_lang_syne).
- Christmas — `wolf_haven_silent_night.ogg` uses Franz Xaver Gruber’s 1818 melody
  [Stille Nacht (Silent Night)](https://www.hymnary.org/tune/stille_nacht_gruber).

Fox Amoore and Pepper Coyote’s album
[Flying Home for the Holidays](https://peppercoyote.bandcamp.com/album/flying-home-for-the-holidays)
inspired the selection of these tunes. The game contains no audio or samples
from the album. The Wolf Haven arrangements, recordings and rendering script
are distributed under GPL-3.0-or-later.
