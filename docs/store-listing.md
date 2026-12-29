# TinkerTone in the Microsoft Store: the listing

A draft to paste into Partner Center (T18.3, v0.3-design §6.1). Each heading is a field of the submission. It describes the app as it is at 0.5.

Partner Center's pages, and the headings each takes ([Create an app submission](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/create-app-submission)):

- **Pricing and availability:** Pricing and availability, below.
- **Properties:** Category, Privacy policy URL, Website and Support contact.
- **Age ratings:** Age ratings.
- **Packages:** the unsigned MSIX (README, step 14).
- **Store listings:** Product name to Search terms, Copyright and trademark info, Additional license terms, and Screenshots.
- **Submission options:** Restricted capability: runFullTrust.

## Pricing and availability

Base price: Free, with no free trial or sale. Leave the rest as Partner Center sets it: all markets, a public audience, available and discoverable in the Store, released as soon as it passes certification.

## Product name

TinkerTone

## Short description

Make music from sounds you shape yourself: draw a wave, build an instrument from it, write notes on a piano roll and mix tracks into songs. Lessons teach the music as you go.

## Description

TinkerTone is a desktop app for making music, and for learning how music is made.

Draw a sound wave from points and curves, shape how each note starts, holds and fades, and turn it into an instrument. Or start from recorded instruments: grand piano, electric piano, pipe organ (loud and quiet), violin, cello, double bass (bowed and plucked), flute, trumpet (open, or with a straight or harmon mute), acoustic guitar, electric bass and a drum kit, or a drawbar organ designed by hand. Most play a note made for every key, so they sound even from one key to the next. Give an instrument an LFO to move its pitch, volume, tone or pan. Write notes on the piano roll or the drum grid, play them in from your computer's keyboard or a MIDI keyboard, and mix the tracks with volume, pan, EQ, a compressor, a rotary speaker, up to four reverb and delay returns, and a limiter on the master, which shows the song's loudness in LUFS. The Mixer shows a live spectrum behind the EQ. Tempo changes can glide, the key can change at a bar, a song can swing, and automation moves the mix's settings over the song.

New to music? The Learn tab has lessons that take you from your first note to a finished song: beat and tempo, bars, drum beats, scales and melodies in First music; keys, chords, progressions, bass lines and song sections in Songwriting; waves, harmonics, envelopes, filters and noise in Making sounds, up to an instrument of your own; then balance, pan, EQ, compression, space and loudness in Mixing, up to a song exported to share; and sevenths, inversions, modes, key changes, counterpoint and swing in Further. Each lesson is a few minutes long and checks your work as you go. Guided tours show the app itself, and three help levels, from Beginner to Pro, decide how much the app helps: Beginner keeps new notes in the song's key and rings ones that may sound wrong.

When a song is done, export it as WAV, FLAC, OGG, MP3 or Opus, whole or as a file per track.

TinkerTone is free software under the GNU General Public License, version 3 or later. Its source is at https://github.com/dinushkasam/tinkertone.

Feedback goes only when you send it. After a crash, the next launch shows the report and asks before sending it; saying Send also switches on Send crash reports in Settings, so later reports go without asking, until you switch it off there. The Store keeps the app up to date, so it never checks for updates itself.

If you have used TinkerTone's zip from the website on this PC, the Store's app starts with the zip's settings, favourites, My instruments and autosaves. On Windows 10 1903 or later, changes to those are shared with the zip, and what the Store's app saves new is its own. On earlier versions of Windows 10, everything the Store's app saves stays its own, changes included, so the zip never sees them. Songs you saved elsewhere open in both.

## What's new in this version

Partner Center takes up to 1,500 characters.

New sound tools: an LFO in the instrument, a rotary speaker on any track, a live spectrum in the Mixer, and up to four returns. Songs export as Opus too. A tempo change can glide to the next, a song's key can change at a bar, and a song can swing. Automation now reaches the sends, the tone filter, the LFOs, the master's volume and the effects. The drum kit's hi-hats now play their recordings' tones. Twelve new lessons in Further: sevenths, inversions, modes, key changes, counterpoint and swing.

A song saved with 0.5's Drums, whose hi-hats play their recordings' tones, or with an LFO, a rotary speaker, a third or fourth return, a tempo ramp, a key change, swing or the new automation, doesn't open in TinkerTone 0.4. Six of the example songs need 0.5. The Lantern Road, the band demo, Sunlit Avenue and Last Stand keep a kit whose crash and ride play their recordings' tones too. Iron Engine and Late Set use the rotary speaker, and Late Set swing.

## Features

Partner Center takes up to 20, each up to 200 characters.

- Draw waveforms and envelopes from points, with straight, curved or held segments
- Build instruments from your own waves, or start from fifteen recorded ones and a drawbar organ
- Write notes on a piano roll, and beats on a drum grid
- Play from your computer's keyboard or a MIDI keyboard
- Mix with volume, pan, EQ, compressor, reverb and delay, and a limiter on the master
- Up to four returns, each a reverb or a delay, and a rotary speaker on any track
- Up to two LFOs in an instrument, moving its pitch, volume, tone or pan
- A live spectrum in the Mixer, behind the EQ curve
- A loudness meter in LUFS on the master, beside the limiter's largest reduction
- Automate volume, pan, sends, the tone filter, the LFOs, the effects and the master's volume over the song
- Tempo changes that can glide, time signatures, key changes and swing, with a chord helper
- Lessons from a first beat to a finished mix and beyond, in First music, Songwriting, Making sounds, Mixing and Further
- Guided tours of the app, and three help levels from Beginner to Pro
- Import MIDI files
- Export to WAV, FLAC, OGG, MP3 or Opus, whole or a file per track
- Free software under the GPL; asks before it first sends a crash report

## Search terms

Partner Center takes up to 7.

- music maker
- synthesizer
- piano roll
- learn music
- songwriting
- MIDI
- music production

## Category

Music. No subcategory.

## Privacy policy URL

https://tinkertone.moonlitmedow.com/privacy

## Website

https://tinkertone.moonlitmedow.com

## Support contact

An email address or a web page, your choice; for example https://github.com/dinushkasam/tinkertone/issues. The app's Help → Send feedback… reaches you too.

## Copyright and trademark info

© Dinushka Samaranayake. TinkerTone is free software under the GNU GPL, version 3 or later; the name and the icon aren't covered by it.

## Additional license terms

The GNU General Public License, version 3 or later: https://www.gnu.org/licenses/gpl-3.0.html

## Restricted capability: runFullTrust

Partner Center asks why the package needs it:

> TinkerTone is a desktop app (Win32) for making music, packaged as an MSIX. It runs as a full-trust desktop application, which needs runFullTrust: it plays sound through Windows' audio output (WASAPI), reads MIDI keyboards, opens and saves songs where the user chooses through Windows' file dialogs, and draws its own windows.

## Age ratings

The questionnaire's answers, true to the app and to the MetaInfo's content rating (Flathub's OARS, in `tools/linux/`):

- The app's category: a music app, not a game.
- No violence, blood, sexual content, nudity, strong language, drugs, alcohol, tobacco or gambling.
- Users can't talk to, message or share content with each other. Feedback you write, and crash reports you send, go to the developer, never to other users. A feedback's email address, if given, identifies its sender (the MetaInfo's `social-info`: `intense`).
- No location is shared or collected.
- No purchases, in-app or digital goods, and no ads.
- No web browser inside the app: links open in the user's own browser.

## Screenshots

Don't take them by hand: `cargo test -p synth-app screenshots -- --ignored` renders the app's screenshots into `docs/screenshots/` (Flathub's are real window captures instead, in `docs/screenshots/flathub/`), 2560 × 1600 each, in a dark and a light copy: `compose` (the band demo, explained), `sound` (the instrument editor), `mixer` (the band demo playing) and `lesson` (a lesson under way). Upload them for the Desktop device family, at least one and up to ten, 1366 × 768 or larger. A good set: a song in the piano roll with the mixer, the instrument editor drawing a wave, a lesson under way in the Learn tab, and the start screen. Partner Center's own caption for each is optional.

## Store logos

The package carries its own logos (`tools/windows/Assets/`, design §10, The icon): the Start tile, the taskbar's and Explorer's icons, and `StoreLogo`. Partner Center's Store logos are uploaded apart from them:

- **1:1 app tile icon:** `tools/windows/StoreListing/AppTileIcon-300.png`, and the 150 and 71 px ones beside it where Partner Center asks for them. Microsoft strongly recommends it: the Store shows it in place of the package's logo ([Store logos](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/screenshots-and-images#store-logos)). `tools/render-icon.py` renders them from the icon's master, the icon whole, as `StoreLogo` is; the Start tile's 300 px image has a margin and would look small in the Store.
- **2:3 poster art and 1:1 box art:** leave them empty. Microsoft says they apply to games, not apps.
