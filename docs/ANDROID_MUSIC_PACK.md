# Android soundtrack footprint

This is an asset-only change: cue paths, track order, music settings, loop
flags, sound effects and native audio are untouched. All 77 tracks ship offline.

| Bank | Before | After |
| --- | ---: | ---: |
| Total music audio | 39,301,128 B | 33,407,708 B |
| Viking Intro | 2,658,527 B | 1,118,340 B |

The Android build reads these same paths. Smaller files use Opus in the same
Ogg container (44 kb/s target for stereo, 33 kb/s mono). Android's native
[media support](https://developer.android.com/media/platform/supported-formats#audio-formats)
lists Ogg Opus decoding from Android 5.0, which is the app's minimum version.
The jukebox's Viking Intro remains MP3 (VBR, same stereo channels, no embedded
cover). Keep `under_the_stone`, `blood_meridian`, and `saiga_requiem` byte-for-byte
unchanged. Remaining files stay in their original codec unless compression
saves at least 16% and passes the duration, level, stereo, decoded seam,
clipping and spectral-balance guards.

No encoder is needed on device or during a normal Gradle build. To re-run the
offline conversion from the original bank, use FFmpeg/FFprobe with libopus
and libmp3lame, plus NumPy:

```sh
# ORIGINAL is a separate copy of the unmodified shipped music directory.
python3 tools/optimize_android_music.py "$ORIGINAL" core/src/main/assets/music
python3 tools/optimize_android_music.py "$ORIGINAL" core/src/main/assets/music --apply
python3 tools/check_night_score.py
```

Keep the original render scripts as source-quality exporters. Optimize their
outputs only when preparing the bank. For release acceptance, check menu
music, a floor cue, and all three tavern-jukebox tracks on Android, including
one loop. The asset checks do not substitute for a device listening test.
