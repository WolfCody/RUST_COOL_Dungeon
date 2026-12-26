# Android soundtrack footprint

The initial compression pass preserved all 77 source tracks. Later pruning
retired legacy cues leaves 47 referenced audio files offline (plus one archived
source track outside the APK). Cue order, music settings, loop flags, sound
effects and native audio are unchanged.

| Bank | Before | After |
| --- | ---: | ---: |
| Total music audio | 39,301,128 B | 33,407,708 B |
| Viking Intro | 2,658,527 B | 1,118,340 B |

The table above records the original compression pass, before legacy-cue
pruning. A compatibility correction is necessary for the remaining ten Opus
streams. The [Android 5.0 compatibility definition](https://source.android.com/docs/compatibility/5.0/android-5.0-cdd)
requires Opus in Matroska, not in Ogg. Stock Android 5.0/5.1's Ogg extractor
supports Vorbis only. The game retains minSdk 21 and uses unchanged Opus
packets in audio-only Matroska (.mka), with explicit uncompressed APK
storage for AssetManager.openFd. The other Ogg files remain Vorbis.

Remuxing the ten retained Opus cues (3,339,135 -> 3,485,568 bytes) adds
146,433 bytes without another lossy encode. All ten FFmpeg decoded floating
PCM hashes match their respective Ogg sources. No sound effects or save
formats are changed.
The jukebox's Viking Intro remains MP3 (VBR, same stereo channels, no embedded
cover). Keep `under_the_stone`, `blood_meridian`, and `saiga_requiem` byte-for-byte
unchanged. Remaining files stay in their original codec unless compression
saves at least 16% and passes the duration, level, stereo, decoded seam,
clipping and spectral-balance guards.

No encoder is needed on device or during a normal Gradle build. To re-run the
offline conversion from the original bank, use FFmpeg/FFprobe with libopus,
libvorbis and libmp3lame, plus NumPy:

```sh
# ORIGINAL is a separate copy of the unmodified shipped music directory.
python3 tools/optimize_android_music.py "$ORIGINAL" core/src/main/assets/music
python3 tools/optimize_android_music.py "$ORIGINAL" core/src/main/assets/music --apply
python3 tools/check_night_score.py
python3 tools/test_optimize_android_music.py
```

The report compares installed bytes with projected bytes. A candidate must
save at least 16% against the original and be smaller than the installed
file. Each accepted file is replaced atomically. Keep exactly one original
per target stem and use independent destination files.

Keep the original render scripts as source-quality exporters; run them into
a separate source bank, never over the shipped bank. The optimizer follows
the existing destination filenames: .mka uses Opus, .ogg uses Vorbis, and
.mp3 remains MP3. Do not regenerate Ogg Opus. To update a shipped cue's
container without recompressing its encoded packets:
```sh
ffmpeg -v error -i input.ogg -map 0:a:0 -map_metadata 0 -c copy output.mka
```
Rename the Java cue paths in lockstep, and check the packaged filenames,
bytes, container and ZIP_STORED flags with tools/check_apk_memory_waves.py.
The archived score must not accidentally enter the APK. For release acceptance, check menu
music, a floor cue, and all three tavern-jukebox tracks on Android, including
one loop. Test both API 21/22 and a modern device, including seeking and switching cues. The asset checks do not substitute for a device listening test.

