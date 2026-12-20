# Wolf Haven — music direction

Owner requested quiet but weighty Nordic/Viking folk and wordless Russian military music, not a cheerful rustic tavern score. Only the surface settlement uses the new soundtrack; the existing city tracks belong to the dungeon region and must not be overwritten.

## Included

- **Viking Intro (Loop)** (1:04), Alexander Nakarada, CC BY 4.0. The bundled copy is a smaller stereo VBR MP3 without the embedded cover image; attribution is unchanged.
- **Blue Hour** (0:22) and **Market Lanterns** (0:27), original, sample-free pieces composed for the project. See the bundled music credits and the procedural renderer in `tools/`.

The jukebox on the west wall of the Howling Wolf tavern, facing the town spawn, is the only town music source. Its output fades with distance, on foot or in the car. In 3D, approach the speaker and use the interaction button to open its control panel. The explicit power buttons leave the panel open, and the Town tracks button returns to the three bundled tracks. In 2D, tap the speaker from an adjacent tile to toggle it.

The My music button opens the Android document picker for a local audio file. The selected track loops from the same speaker and respects the music setting. The app opens the selected document with temporary access only: it does not upload, copy, or add it to saves. Cancelling keeps the current source. Underground music stays separate.

## Candidates (not bundled)

- The Northern Path — Alexander Nakarada, 3:21, 90 BPM, Nordic ambient; preferred calmer main theme. https://creatorchords.com/music/the-northern-path/ (CC BY 4.0).
- Wild West Vikings — Alexander Nakarada, 3:38, 100 BPM, dark cinematic folk. https://creatorchords.com/music/wild-west-vikings/ (CC BY 4.0).
- Veterans in the Ranks (Ветераны в строю) — Vladimir Pavlov, 1981, C minor wind-orchestra march, Leningrad Military District Headquarters orchestra, recorded 1986. Wikimedia Commons claims CC BY-SA 4.0: https://commons.wikimedia.org/wiki/File:March_%27Veterany_v_stroyu%27_(Veterans_in_the_Ranks).ogg . Confirm uploader authority over composition and recording before bundling.
- Farewell to a Slavic Woman (Прощание славянки) — Vasily Agapkin, 1992 US Marine Band instrumental recording: https://commons.wikimedia.org/wiki/File:Agapkin%27s_%22Farewell_to_a_Slavic_Woman%22_performed_by_%22The_President%27s_Own%22_U.S._Marine_Band.opus . The performance is US public domain; composition not confirmed public domain worldwide (composer died 1964). Do not bundle for worldwide distribution without clearing rights.

Before adding candidates, audition the complete recording for vocals, mood, loudness and loop quality, confirm global redistribution rights, use Android-compatible audio and update credits.

## Validation

Android build, audio playback in surface 2D and FPS, drive mode, music toggle, transition to floor 1 and return, unchanged underground music. Device listening and mix balance unverified.
