# Real instruments: what to add, and from where

Research from 2026-12-22 for [tasks](tasks.md), so songs sound like real
players and real gear, made the way Tame Impala and YOASOBI make music.
Quotes marked (read) were checked on the page itself; the rest come from a
summary of the linked page. Built the same day: 84 instruments as
[note maps](design.md#note-maps), each measured through the engine. The player
heard them all and kept 53; the rest are in [the archive](../archive/README.md).

## How they make their sound

**Tame Impala** (Kevin Parker plays nearly everything himself)

- Bass: a 1960s Hofner violin bass is on "almost every bass note" (read,
  [Sound on Sound](https://www.soundonsound.com/people/tame-impala?page=2)).
  The Less I Know the Better is the exception: a guitar synth's bass preset,
  with drive and chorus added
  ([Guitar World](https://www.guitarworld.com/features/tame-impala-kevin-parker)).
- Drums: "boxy, '60s drum sounds" from three microphones and a dbx 165
  compressor (read, [Sound on Sound](https://www.soundonsound.com/people/tame-impala)).
  About half of The Slow Rush's drums went through a tape machine (read, page 2).
- Drum machines: Sequential DrumTraks, liked for sounding like a LinnDrum, and
  a Roland TR-707 with reverb and tape on Glimmer (read, page 2).
- Synths: Juno-106 and Pro-One on Lonerism; the early digital Roland D-50 and
  JV-1080 on Currents; the Roland SH-1 for bass on The Slow Rush.
- Movement: flanger on the whole mix (read), a Small Stone phaser and a
  vibrato pedal ([Premier Guitar](https://www.premierguitar.com/articles/23033-tame-impala-psych-wunderkind-kevin-parker)).

**YOASOBI** (Ayase programs, players add guitar)

- Piano: Logic's Steinway Grand Piano on almost everything, one track for the
  chords and another for the lead line. A more real piano library "sounded
  too live" beside the rest (read,
  [Sound & Recording, part 1](https://www.snrec.jp/entry/interview/yoasobi_the-book_1)
  and [part 2](https://www.snrec.jp/entry/interview/yoasobi_the-book_2)).
- Bass: lines too busy for a player to play, on purpose. The project for Yoru
  ni Kakeru shows Logic's Stinger Bass (read, parts 1 and 2).
- Synths: Xfer Serum (read, part 1). Sound effects from Splice.
- Guitar: real players, AssH, Takeruru and Rockwell
  ([part 2](https://www.snrec.jp/entry/interview/yoasobi_the-book_2),
  [AssH](https://hookup.co.jp/blog/863459)).
- Voices and horns: a choir opens Idol
  ([Wikipedia](https://ja.wikipedia.org/wiki/アイドル_(曲))), horns in Yuusha
  ([Billboard Japan](https://www.billboard-japan.com/special/detail/4205)).

## What Jello was missing, ranked

Built, all but the Mellotron and the LinnDrum family (no licensed recordings).

1. **Electric bass.** Both lean on it, and Jello's basses are bare waves.
2. **Round robin**, the same note never the same twice. The sampler keeps only
   the first recording now, and a drum pad has one recording and no layers.
   Every item below sounds better with it.
3. **A played drum kit** with soft and hard hits, dry and boxy.
4. **Phaser and flanger** in Mix, as our own code. Tape wobble after that.
5. **Electric piano.** No gear list above names one; it is here because Jello
   has none.
6. **Strings and horns**, sections rather than solo players.
7. **Drum machine** in the LinnDrum and 707 family.
8. **Steinway piano**, closer to YOASOBI's than the Yamaha Jello has.
9. **Organ, mallets, harp, saxophone, tabla and tanpura.**
10. **Choir, string machine, Mellotron, sitar.**

## Sources

Every license here was read in the source's own license file or page. Sizes
are the recordings' own. "Loads" is a reading of the note map against
`instruments.rs`, not a test.

| Instrument | Source | License | Size | Notes, layers, repeats | Loads |
| --- | --- | --- | --- | --- | --- |
| Bass, flatwound, fingers | [Pastabass](https://github.com/sfzinstruments/karoryfer.pastabass), fetuccine | CC0 | 137 MB | 16 notes, 4 layers, 4 repeats, no loops | Yes, first repeat only |
| Bass, Jazz, roundwound | [Growlybass](https://github.com/sfzinstruments/karoryfer.growlybass) | CC0 | 191 MB | 4 layers, 4 repeats, release sounds | Yes, first repeat only |
| Two basses, 5 strings | [Black And Blue](https://github.com/sfzinstruments/karoryfer.black-and-blue-basses) | CC0 | 1.1 GB | up to 3 repeats, many articulations | Heavy use of controllers, unsure |
| Drum kit, sticks, 6 mics | [Virtuosity Drums](https://github.com/sfzinstruments/virtuosity_drums) | CC0 | 1.5 GB in all | layers and repeats | Needs drum layers |
| Drum kit, 10 repeats | [Naked Drums](https://github.com/sfzinstruments/WilkinsonAudio.NakedDrums) | CC BY 4.0 | 1.3 GB in all | up to 5 layers, 10 repeats | Needs drum layers |
| Wurlitzer, Pianet, CP80 | [E-Pianos](https://github.com/sfzinstruments/GregSullivan.E-Pianos) | CC BY 3.0 | 21 MB | Wurlitzer 20 notes, 4 layers; Pianet 18, 2 layers | Yes |
| Rhodes Mark I, 1977 | [jRhodes3d](https://github.com/sfzinstruments/jlearman.jRhodes3d) | CC BY 4.0 | 95 MB | 15 notes, up to 5 layers | Needs its layer fades checked |
| Strings, horns, woodwinds, harp | [VSCO 2 CE](https://github.com/sgossner/VSCO-2-CE) | CC0 | 10 to 220 MB each | sections and solos; long, short, plucked | SFZ is a separate release |
| Steinway B, mallets, saxophone, organs, FM piano | [VCSL](https://github.com/sgossner/VCSL) | CC0 | 3 to 770 MB each | 2 to 3 layers, one repeat | SFZ is a separate release |
| Drawbar and rock organs | [FreePats](https://freepats.zenvoid.org/Organ/electric-organ.html) | CC0 | 6 to 12 MB | recorded from setBfree | Not checked |
| Saxophones, all four | [MTG Solo Sax](https://github.com/sfzinstruments/MTG.SoloSax) | CC BY 4.0 | 111 MB | 2 to 3 layers, looped | Not checked |
| Tabla | [Tabla strokes dataset](https://zenodo.org/records/4327350), Subodh Deolekar | CC BY 4.0 | 43 MB | 13 strokes, 50 takes each, cut at half a second | As a kit |
| String machine | [ARP Solina of 1976](https://commons.wikimedia.org/wiki/Category:ARP_Solina_String_Ensemble_sound), MFbay | Public domain | 1 to 1.5 MB each | 49 keys in one take each, OGG | Yes, cut by the map |
| Choir | [epic-choir](https://github.com/thepok/epic-choir), made from [VocalSet](https://doi.org/10.5281/zenodo.1442513) | CC BY 4.0 | 350 MB for two parts | soprano and bass, ah and oo, 3 layers | Yes |
| Sitar | [Discord SFZ GM Bank](https://github.com/sfzinstruments/Discord-SFZ-GM-Bank), Narayan Bhagawan Raikar | CC0 | 8 MB | 26 notes, one layer | Yes |

The tabla's bass strokes are cut off while they ring, so they fade early.
Freesound's tabla (pack 10737) and tanpura (pack 9571) need an account to
download, so they were left. The University of Iowa's recordings may be used "without restrictions"
([their page](https://theremin.music.uiowa.edu/MIS.html)), a fallback for
orchestra instruments.

**Open source code** (would change [ADR 0019](adr/0019-instruments-built-from-scratch-no-guitar.md),
so ask first): [setBfree](https://github.com/pantherb/setBfree), a tonewheel
organ with its spinning speaker, GPL 2 or later;
[OpenWurli](https://github.com/hal0zer0/openwurli), a modelled Wurlitzer in
Rust, GPL 3. Both fit our GPL 3 (read in their files).

**Turned down**

- Rickenbacker 4001 (Project 16): non-commercial.
- Philharmonia samples: fine in songs, but not as a sampler instrument.
- Sonatina Symphonic Orchestra: its own notes say some sources are unknown.
- Splendid Grand Piano: said to be public domain, with no license file.
- SM Drums: listed as public domain, with no license file.
- ELPHNT's TR-707: non-commercial.
- LinnDrum and CR-78 in [Sampled](https://github.com/oramics/sampled): called
  public domain there, but taken from other sites that were not checked.
- Free Mellotron packs: no license stated, or no commercial software.
- A tanpura set on Zenodo (20627166): it never says who recorded it.
- Denon CRB-90 drum machine: its only download is not over https.
- Black And Green and Shinyguitar: guitars stay engine-built.

## The first fetched

Pastabass, the fetuccine set: flatwound strings, played with fingers, from the
neck pickup, 137 MB, CC0. A Hofner is not on offer under a free license; this
looks the closest on paper, for its flatwounds and neck pickup, and is not
heard yet. It is a Squier Bass VI, so its true pitch and lowest note need
checking once fetched.
