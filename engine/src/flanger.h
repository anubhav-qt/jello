#pragma once

#include "delay_line.h"
#include "effect.h"
#include "filter.h"
#include "swing.h"

// The flanger's values, numbered.
constexpr int flanger_speed = 0;         // Hz, flanger_slowest_hz to flanger_fastest_hz
constexpr int flanger_cycle = 1;         // beats, flanger_shortest_cycle to flanger_longest_cycle
constexpr int flanger_on_beat = 2;       // 0 or 1: 1 moves once a cycle, on the beat, instead of at the speed
constexpr int flanger_depth = 3;         // 0 to 1
constexpr int flanger_delay = 4;         // ms, flanger_shortest_delay_ms to flanger_longest_delay_ms
constexpr int flanger_feedback = 5;      // -flanger_most_feedback to flanger_most_feedback
constexpr int flanger_through_zero = 6;  // 0 or 1
constexpr int flanger_spread = 7;        // 0 to 1
constexpr int flanger_mix = 8;           // 0 to 1
constexpr int flanger_value_count = 9;

constexpr float flanger_slowest_hz = 0.01f;
constexpr float flanger_fastest_hz = 10.0f;
constexpr float flanger_shortest_cycle = 1.0f / 16.0f;
constexpr float flanger_longest_cycle = 32.0f;
constexpr float flanger_shortest_delay_ms = 0.1f;
constexpr float flanger_longest_delay_ms = 20.0f;
constexpr float flanger_most_feedback = 0.95f;

// The range of value `value`.
ValueRange flanger_value_range(int value);

// True if the flanger has value `value` and `number` is within its range.
bool is_valid_flanger_value(int value, float number);

// The flanger (docs/design.md#mix-in-the-engine): the sound mixed with a
// copy of itself a few ms late, which cancels a comb of pitches, and the
// lateness swings, so the comb sweeps like a jet passing. Each speaker keeps
// its own copy, so a whole mix can go through it. The swing is the depth's
// share of the delay, all of it at full depth. Feedback sharpens the comb,
// and below 0 it rings hollow. Through zero makes the dry sound as late as
// the middle of the swing, so the copy overtakes it as two tape machines do.
// At full spread the right side swings half a turn from the left. It is
// deepest at a mix of half, on a bus too, so it starts there: 0.2 Hz, 0.7
// deep, 3 ms, 0.3 feedback, not through zero and no spread.
class Flanger : public Effect {
public:
    explicit Flanger(int sample_rate);

    void process(float* stereo, int frames, const EffectContext& context) override;
    void set_value(int value, float number) override;
    float value(int value) const override;
    void settle() override;

private:
    // One speaker's sound with the feedback in it, which the copy reads, and
    // without it, which through zero plays late.
    struct Side {
        DelayLine fed_back;
        DelayLine dry;
    };

    // One sample of `side`'s speaker: `middle` samples is the middle of the
    // swing, and `lateness` where the swing is now.
    double flanged(Side& side, double dry, double middle, double lateness) const;

    int sample_rate_;
    Swing swing_;

    double depth_ = 0.7;
    double delay_ms_ = 3.0;
    double feedback_ = 0.3;
    bool through_zero_ = false;
    double spread_ = 0.0;
    double mix_ = 0.5;

    Glide heard_depth_;
    Glide heard_delay_ms_;
    Glide heard_feedback_;
    Glide heard_through_zero_;
    Glide heard_spread_;
    Glide heard_mix_;

    // This sample's feedback, share of through zero, and mix.
    double feedback_now_ = 0.0;
    double through_zero_now_ = 0.0;
    double mix_now_ = 0.0;

    Side left_;
    Side right_;
};
