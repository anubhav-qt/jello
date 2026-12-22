#pragma once

#include <vector>

#include "effect.h"
#include "filter.h"
#include "swing.h"

// The phaser's values, numbered.
constexpr int phaser_stages = 0;    // phaser_fewest_stages to phaser_most_stages
constexpr int phaser_speed = 1;     // Hz, phaser_slowest_hz to phaser_fastest_hz
constexpr int phaser_cycle = 2;     // beats, phaser_shortest_cycle to phaser_longest_cycle
constexpr int phaser_on_beat = 3;   // 0 or 1: 1 moves once a cycle, on the beat, instead of at the speed
constexpr int phaser_depth = 4;     // 0 to 1
constexpr int phaser_center = 5;    // Hz, phaser_lowest_center_hz to phaser_highest_center_hz
constexpr int phaser_feedback = 6;  // 0 to phaser_most_feedback
constexpr int phaser_spread = 7;    // 0 to 1
constexpr int phaser_mix = 8;       // 0 to 1
constexpr int phaser_value_count = 9;

constexpr int phaser_fewest_stages = 2;
constexpr int phaser_most_stages = 12;
constexpr float phaser_slowest_hz = 0.01f;
constexpr float phaser_fastest_hz = 10.0f;
constexpr float phaser_shortest_cycle = 1.0f / 16.0f;
constexpr float phaser_longest_cycle = 32.0f;
constexpr float phaser_lowest_center_hz = 50.0f;
constexpr float phaser_highest_center_hz = 10000.0f;
constexpr float phaser_most_feedback = 0.95f;

// The range of value `value`.
ValueRange phaser_value_range(int value);

// True if the phaser has value `value` and `number` is within its range.
bool is_valid_phaser_value(int value, float number);

// The phaser (docs/design.md#mix-in-the-engine): the sound goes through a
// row of stages that each turn its waves round a little, the more the higher
// the pitch, and is mixed with itself. Where the two are half a turn apart
// they cancel, so every two stages carve one notch, and the notches swing up
// and down together: at full depth two octaves either way of the center. The
// feedback sharpens what is left between them. At full spread the right side
// swings half a turn from the left. It is deepest at a mix of half, on a bus
// too, so it starts there: 4 stages, 0.5 Hz, half deep, 800 Hz, no feedback
// and no spread.
class Phaser : public Effect {
public:
    explicit Phaser(int sample_rate);

    void process(float* stereo, int frames, const EffectContext& context) override;
    void set_value(int value, float number) override;
    float value(int value) const override;
    void settle() override;

private:
    // One speaker's row of stages, each with the sample that went into it
    // and the one that came out, and what the row last fed back.
    struct Side {
        double into[phaser_most_stages] = {};
        double out[phaser_most_stages] = {};
        double fed_back = 0.0;
    };

    // `input` through `side`'s stages, turning round at `hz`.
    double turned(Side& side, double input, double hz) const;

    int sample_rate_;
    Swing swing_;

    int stages_ = 4;
    int leaving_stages_ = 4;
    double depth_ = 0.5;
    double center_hz_ = 800.0;
    double feedback_ = 0.0;
    double spread_ = 0.0;
    double mix_ = 0.5;

    // How much of the new number of stages is heard, rather than the one it
    // is leaving, crossfading.
    Glide heard_stages_;
    Glide heard_depth_;
    Glide heard_center_hz_;
    Glide heard_feedback_;
    Glide heard_spread_;
    Glide heard_mix_;

    // This sample's share of the new stages and its feedback.
    double stages_share_ = 1.0;
    double feedback_now_ = 0.0;

    Side left_;
    Side right_;
};
