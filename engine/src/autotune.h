#pragma once

#include <cstdint>

// How autotune bends one voice (docs/design.md#vocal-decisions-2026-11-06):
// toward the melody note sounding now, in whichever octave is nearest the
// voice, or with no melody toward the nearest note of the song's scale.
// Strength says how far toward it, speed how quickly. It only works out the
// ratio; the PitchShifter does the moving.
class Autotune {
public:
    // The slowest speed, in ms.
    static constexpr float slowest_ms = 500.0f;

    explicit Autotune(int sample_rate);

    // `strength` from 0 (raw) to 1 (all the way), `speed_ms` from 0
    // (at once, the robotic sound) to slowest_ms. Out of range is held in.
    void set(float strength, float speed_ms);

    // The song's scale as 12 bits, bit 0 for C up to bit 11 for B; 0 for
    // none. Only used when no melody note sounds.
    void set_scale(std::uint16_t notes);

    // A4's pitch in Hz, for the scale's notes.
    void set_tuning(float a4_hz);

    // The note to bend toward for a voice at `heard_hz` while the melody
    // plays `melody_hz` (0 for none), in Hz, or 0 when there is none.
    float target_hz(float heard_hz, float melody_hz) const;

    // How much higher to play the voice for this sample: 1 leaves it.
    // `heard_hz` is 0 while there is no note to hear.
    float next_ratio(float heard_hz, float melody_hz);

    // Lets go of any bend at once.
    void reset();

private:
    int sample_rate_;
    float strength_ = 0.0f;
    float speed_ms_ = 0.0f;
    float follow_ = 1.0f;  // how much of the way the bend moves each sample
    std::uint16_t scale_ = 0;
    float a4_hz_ = 440.0f;
    float bend_cents_ = 0.0f;
};
