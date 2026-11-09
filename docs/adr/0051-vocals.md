# 0051: Vocals

- Status: Accepted
- Date: 2026-11-06

The player's own voice comes first; a computer voice singing typed lyrics is
later and reuses the same lyrics.

A vocal track holds three things: a melody the player types on the keys, the
lyrics on that melody, and the recorded voice. The melody is a quiet guide
while singing, the target autotune pulls the voice to and the notes the
lyrics sit on. Lyrics are typed as plain lines; Jello splits them into
syllables (CMU pronouncing dictionary) and puts one on each note, stressed
syllables on strong beats, and the player fixes any wrong spot.

Recording loops a picked section; each pass is a new take, and the best take
is kept per section. Autotune runs live, so the player hears the corrected
voice while singing. The raw voice is always recorded too, so afterwards the
correction can be changed, turned back to raw, or changed for some sections
only. Where there is no melody, the voice is pulled to the nearest note of
the scale.

The vocal track's screen comes from mockups first. Details are in
[design.md](../design.md#vocal-decisions-2026-11-06).
