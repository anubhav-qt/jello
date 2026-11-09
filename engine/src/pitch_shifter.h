#pragma once

#include <array>
#include <cstdint>

// Moves one voice up or down in pitch as it comes in, for autotune, the
// PSOLA way (docs/design.md#vocals-in-the-engine-approved-and-built-2026-11-06).
// The voice is cut into small pieces two cycles of its note long, each
// centred on a pulse of the voice ("marks"), and laid down again closer
// together to raise the note or further apart to lower it. Each piece keeps
// the voice's own colour, so it still sounds like the singer.
//
// Everything comes out `latency` samples after it went in, whatever the
// note: a piece can only be laid once all of it has been heard. Notes below
// lowest_hz, and sounds with no note (breaths, s, t), pass through
// unchanged. All memory is taken when it is made, so the audio thread
// never allocates.
class PitchShifter {
public:
    // The lowest note moved, in Hz: about G2, below most sung lines.
    static constexpr float lowest_hz = 100.0f;

    // The most a note is moved either way: an octave.
    static constexpr float most_ratio = 2.0f;

    explicit PitchShifter(int sample_rate);

    // How many samples late everything comes out.
    int latency() const;

    // Hears one more sample and gives back the one from `latency` samples
    // ago, moved. `cycle` is the length of one cycle of the note heard now,
    // in samples, or 0 when there is no note; `ratio` is how much higher to
    // play it (2 is an octave up, 0.5 an octave down, 1 unchanged).
    float process(float sample, float cycle, float ratio);

    // Forgets everything heard, so the next sound starts clean.
    void reset();

private:
    // Room for the sound heard and the sound being laid, a power of two.
    static constexpr int room = 4096;
    static constexpr int room_mask = room - 1;

    // A pulse of the voice: where it was heard and the cycle there.
    struct Mark {
        std::int64_t at = 0;
        int cycle = 0;
    };
    static constexpr int mark_room = 128;

    void add_marks(int cycle);
    void lay_pieces(float ratio);
    const Mark* latest_mark_by(std::int64_t place) const;

    int longest_cycle_;
    int no_note_cycle_;  // the piece length for sounds with no note
    int latency_;

    std::array<float, room> heard_{};
    std::array<float, room> laid_{};
    std::array<float, room> weights_{};  // how much window was laid at each place

    std::int64_t newest_ = -1;  // the place of the newest sample heard

    std::array<Mark, mark_room> marks_{};
    int mark_count_ = 0;  // ever made; mark n lives in n % mark_room

    // Where the next piece is laid, in the place of the sound it plays.
    double next_piece_ = 0.0;
};
