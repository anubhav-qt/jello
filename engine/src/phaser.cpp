#include "phaser.h"

#include <algorithm>
#include <cmath>

namespace {

constexpr double pi = 3.14159265358979323846;

// How far a full depth swings the notches either way.
constexpr double most_octaves = 2.0;

// Where the stages can turn: from the lowest pitch heard to just under half
// the sample rate, past which there is nothing.
constexpr double lowest_turn_hz = 20.0;
constexpr double highest_turn_share = 0.45;

// Under this a stage is kept as silence, so a fading sound never slows the
// processor down (denormals).
constexpr double tiniest = 1e-20;

int samples_in_ms(int ms, int sample_rate) {
    return sample_rate * ms / 1000;
}

double unless_tiny(double sample) {
    if (std::fabs(sample) < tiniest) {
        return 0.0;
    }
    return sample;
}

}  // namespace

ValueRange phaser_value_range(int value) {
    if (value == phaser_stages) {
        return whole_range(phaser_fewest_stages, phaser_most_stages);
    }
    if (value == phaser_speed) {
        return number_range(phaser_slowest_hz, phaser_fastest_hz);
    }
    if (value == phaser_cycle) {
        return number_range(phaser_shortest_cycle, phaser_longest_cycle);
    }
    if (value == phaser_on_beat) {
        return whole_range(0, 1);
    }
    if (value == phaser_depth) {
        return number_range(0.0f, 1.0f);
    }
    if (value == phaser_center) {
        return number_range(phaser_lowest_center_hz, phaser_highest_center_hz);
    }
    if (value == phaser_feedback) {
        return number_range(0.0f, phaser_most_feedback);
    }
    if (value == phaser_spread) {
        return number_range(0.0f, 1.0f);
    }
    if (value == phaser_mix) {
        return number_range(0.0f, 1.0f);
    }
    return ValueRange{};
}

bool is_valid_phaser_value(int value, float number) {
    return is_in_range(phaser_value_range(value), number);
}

Phaser::Phaser(int sample_rate)
    : Effect(EffectKind::phaser),
      sample_rate_(sample_rate),
      swing_(sample_rate, 0.5, 4.0),
      heard_stages_(samples_in_ms(effect_crossfade_ms, sample_rate)),
      heard_depth_(samples_in_ms(effect_glide_ms, sample_rate)),
      heard_center_hz_(samples_in_ms(effect_glide_ms, sample_rate)),
      heard_feedback_(samples_in_ms(effect_glide_ms, sample_rate)),
      heard_spread_(samples_in_ms(effect_glide_ms, sample_rate)),
      heard_mix_(samples_in_ms(effect_glide_ms, sample_rate)) {
    settle();
}

void Phaser::settle() {
    swing_.settle();
    heard_stages_.jump_to(1.0);
    heard_depth_.jump_to(depth_);
    heard_center_hz_.jump_to(center_hz_);
    heard_feedback_.jump_to(feedback_);
    heard_spread_.jump_to(spread_);
    heard_mix_.jump_to(mix_);
}

void Phaser::set_value(int value, float number) {
    if (!is_valid_phaser_value(value, number)) {
        return;
    }
    if (value == phaser_stages) {
        int stages = static_cast<int>(number);
        if (stages != stages_) {
            leaving_stages_ = stages_;
            stages_ = stages;
            heard_stages_.jump_to(0.0);
        }
    } else if (value == phaser_speed) {
        swing_.set_speed(number);
    } else if (value == phaser_cycle) {
        swing_.set_cycle(number);
    } else if (value == phaser_on_beat) {
        swing_.set_on_beat(number == 1.0f);
    } else if (value == phaser_depth) {
        depth_ = number;
    } else if (value == phaser_center) {
        center_hz_ = number;
    } else if (value == phaser_feedback) {
        feedback_ = number;
    } else if (value == phaser_spread) {
        spread_ = number;
    } else if (value == phaser_mix) {
        mix_ = number;
    }
}

float Phaser::value(int value) const {
    if (value == phaser_stages) {
        return static_cast<float>(stages_);
    }
    if (value == phaser_speed) {
        return static_cast<float>(swing_.speed());
    }
    if (value == phaser_cycle) {
        return static_cast<float>(swing_.cycle());
    }
    if (value == phaser_on_beat) {
        return switch_number(swing_.is_on_beat());
    }
    if (value == phaser_depth) {
        return static_cast<float>(depth_);
    }
    if (value == phaser_center) {
        return static_cast<float>(center_hz_);
    }
    if (value == phaser_feedback) {
        return static_cast<float>(feedback_);
    }
    if (value == phaser_spread) {
        return static_cast<float>(spread_);
    }
    if (value == phaser_mix) {
        return static_cast<float>(mix_);
    }
    return 0.0f;
}

double Phaser::turned(Side& side, double input, double hz) const {
    double turn_hz = std::clamp(hz, lowest_turn_hz, highest_turn_share * sample_rate_);
    double tangent = std::tan(pi * turn_hz / sample_rate_);
    double amount = (tangent - 1.0) / (tangent + 1.0);

    // Each stage is an all-pass filter: as loud as what went in at every
    // pitch, but a quarter turn round at `hz`.
    double sample = input + feedback_now_ * side.fed_back;
    double heard = 0.0;
    double leaving = 0.0;
    for (int stage = 0; stage < phaser_most_stages; stage++) {
        double out = unless_tiny(amount * sample + side.into[stage] - amount * side.out[stage]);
        side.into[stage] = sample;
        side.out[stage] = out;
        sample = out;
        if (stage + 1 == stages_) {
            heard = out;
        }
        if (stage + 1 == leaving_stages_) {
            leaving = out;
        }
    }
    side.fed_back = leaving + (heard - leaving) * stages_share_;

    // Feedback makes it ring, so it is turned down to stay as loud.
    return side.fed_back * std::sqrt(1.0 - feedback_now_ * feedback_now_);
}

void Phaser::process(float* stereo, int frames, const EffectContext& context) {
    for (int i = 0; i < frames; i++) {
        double dry_left = stereo[2 * i];
        double dry_right = stereo[2 * i + 1];

        swing_.next(context.beat + i * context.beats_per_sample);
        stages_share_ = heard_stages_.next(1.0);
        feedback_now_ = heard_feedback_.next(feedback_);
        double center = heard_center_hz_.next(center_hz_);
        double octaves = heard_depth_.next(depth_) * most_octaves;
        double apart = 0.5 * heard_spread_.next(spread_);

        double wet_left = turned(left_, dry_left, center * std::exp2(octaves * swing_.at(0.0)));
        double wet_right = turned(right_, dry_right, center * std::exp2(octaves * swing_.at(apart)));

        double mix = heard_mix_.next(mix_);
        stereo[2 * i] = static_cast<float>(dry_left + (wet_left - dry_left) * mix);
        stereo[2 * i + 1] = static_cast<float>(dry_right + (wet_right - dry_right) * mix);
    }
}
