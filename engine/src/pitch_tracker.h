#pragma once

#include <array>

// Hears the pitch of one voice as it comes in, for autotune
// (docs/design.md#vocals-in-the-engine-approved-and-built-2026-11-06).
// The YIN way, like the Rust core's pitch.rs: in the newest stretch of
// sound, find the smallest delay at which it repeats itself, and that delay
// is one cycle of the note. To keep the audio thread light it listens at
// half the rate, which still hears every sung note. All its memory is taken
// when it is made, so the audio thread never allocates.
class PitchTracker {
public:
    // The lowest and highest notes looked for, in Hz: a low man's voice to
    // a high whistle, as in pitch.rs.
    static constexpr float lowest_hz = 80.0f;
    static constexpr float highest_hz = 1000.0f;

    // How many samples, at the full rate, between two looks.
    static constexpr int look_every = 128;

    explicit PitchTracker(int sample_rate);

    // Hears one more sample, at the full rate.
    void push(float sample);

    // The pitch of the newest look, in Hz, or 0 when it was silent or did
    // not repeat itself clearly (a breath, an s, a t).
    float hz() const;

    // Forgets everything heard.
    void reset();

private:
    // The stretch looked at, in half-rate samples: about 21 ms.
    static constexpr int window = 512;

    void look();

    int half_rate_;
    int shortest_cycle_;
    int longest_cycle_;

    // The half-rate sound, newest last once `filled_` reaches window.
    std::array<float, window> heard_{};
    int filled_ = 0;
    int next_ = 0;  // where the next half-rate sample goes in heard_

    // The last full-rate sample, waiting for its pair: each pair's mean is
    // one half-rate sample, which also takes off the highest sounds.
    float odd_ = 0.0f;
    bool has_odd_ = false;
    int since_look_ = 0;

    // The newest look's stretch, oldest first, and the work arrays.
    std::array<float, window> frame_{};
    std::array<float, window> differences_{};
    std::array<float, window> normalized_{};

    float hz_ = 0.0f;
};
