#include "flanger.h"

#include <cmath>

namespace {

int samples_in_ms(int ms, int sample_rate) {
    return sample_rate * ms / 1000;
}

// The latest a copy can be, in samples: the swing takes it from right on
// the sound to twice the delay.
int longest_lateness(int sample_rate) {
    double samples = 2.0 * flanger_longest_delay_ms * sample_rate / 1000.0;
    return static_cast<int>(DelayLine::shortest + samples) + 1;
}

}  // namespace

ValueRange flanger_value_range(int value) {
    if (value == flanger_speed) {
        return number_range(flanger_slowest_hz, flanger_fastest_hz);
    }
    if (value == flanger_cycle) {
        return number_range(flanger_shortest_cycle, flanger_longest_cycle);
    }
    if (value == flanger_on_beat) {
        return whole_range(0, 1);
    }
    if (value == flanger_depth) {
        return number_range(0.0f, 1.0f);
    }
    if (value == flanger_delay) {
        return number_range(flanger_shortest_delay_ms, flanger_longest_delay_ms);
    }
    if (value == flanger_feedback) {
        return number_range(-flanger_most_feedback, flanger_most_feedback);
    }
    if (value == flanger_through_zero) {
        return whole_range(0, 1);
    }
    if (value == flanger_spread) {
        return number_range(0.0f, 1.0f);
    }
    if (value == flanger_mix) {
        return number_range(0.0f, 1.0f);
    }
    return ValueRange{};
}

bool is_valid_flanger_value(int value, float number) {
    return is_in_range(flanger_value_range(value), number);
}

Flanger::Flanger(int sample_rate)
    : Effect(EffectKind::flanger),
      sample_rate_(sample_rate),
      swing_(sample_rate, 0.2, 4.0),
      heard_depth_(samples_in_ms(effect_glide_ms, sample_rate)),
      heard_delay_ms_(samples_in_ms(effect_glide_ms, sample_rate)),
      heard_feedback_(samples_in_ms(effect_glide_ms, sample_rate)),
      heard_through_zero_(samples_in_ms(effect_crossfade_ms, sample_rate)),
      heard_spread_(samples_in_ms(effect_glide_ms, sample_rate)),
      heard_mix_(samples_in_ms(effect_glide_ms, sample_rate)),
      left_{DelayLine(longest_lateness(sample_rate)), DelayLine(longest_lateness(sample_rate))},
      right_{DelayLine(longest_lateness(sample_rate)), DelayLine(longest_lateness(sample_rate))} {
    settle();
}

void Flanger::settle() {
    swing_.settle();
    heard_depth_.jump_to(depth_);
    heard_delay_ms_.jump_to(delay_ms_);
    heard_feedback_.jump_to(feedback_);
    heard_through_zero_.jump_to(switch_number(through_zero_));
    heard_spread_.jump_to(spread_);
    heard_mix_.jump_to(mix_);
}

void Flanger::set_value(int value, float number) {
    if (!is_valid_flanger_value(value, number)) {
        return;
    }
    if (value == flanger_speed) {
        swing_.set_speed(number);
    } else if (value == flanger_cycle) {
        swing_.set_cycle(number);
    } else if (value == flanger_on_beat) {
        swing_.set_on_beat(number == 1.0f);
    } else if (value == flanger_depth) {
        depth_ = number;
    } else if (value == flanger_delay) {
        delay_ms_ = number;
    } else if (value == flanger_feedback) {
        feedback_ = number;
    } else if (value == flanger_through_zero) {
        through_zero_ = number == 1.0f;
    } else if (value == flanger_spread) {
        spread_ = number;
    } else if (value == flanger_mix) {
        mix_ = number;
    }
}

float Flanger::value(int value) const {
    if (value == flanger_speed) {
        return static_cast<float>(swing_.speed());
    }
    if (value == flanger_cycle) {
        return static_cast<float>(swing_.cycle());
    }
    if (value == flanger_on_beat) {
        return switch_number(swing_.is_on_beat());
    }
    if (value == flanger_depth) {
        return static_cast<float>(depth_);
    }
    if (value == flanger_delay) {
        return static_cast<float>(delay_ms_);
    }
    if (value == flanger_feedback) {
        return static_cast<float>(feedback_);
    }
    if (value == flanger_through_zero) {
        return switch_number(through_zero_);
    }
    if (value == flanger_spread) {
        return static_cast<float>(spread_);
    }
    if (value == flanger_mix) {
        return static_cast<float>(mix_);
    }
    return 0.0f;
}

double Flanger::flanged(Side& side, double dry, double middle, double lateness) const {
    double copy = side.fed_back.read(lateness);
    double late_dry = side.dry.read(middle);
    side.fed_back.write(dry + feedback_now_ * copy);
    side.dry.write(dry);

    // Feedback makes the copy ring, so it is turned down to stay as loud.
    double wet = copy * std::sqrt(1.0 - feedback_now_ * feedback_now_);
    double beside = dry + (late_dry - dry) * through_zero_now_;
    return beside + (wet - beside) * mix_now_;
}

void Flanger::process(float* stereo, int frames, const EffectContext& context) {
    for (int i = 0; i < frames; i++) {
        swing_.next(context.beat + i * context.beats_per_sample);
        feedback_now_ = heard_feedback_.next(feedback_);
        through_zero_now_ = heard_through_zero_.next(switch_number(through_zero_));
        mix_now_ = heard_mix_.next(mix_);

        // The swing goes from right on the sound to twice the delay.
        double delay_samples = heard_delay_ms_.next(delay_ms_) * sample_rate_ / 1000.0;
        double swing_samples = heard_depth_.next(depth_) * delay_samples;
        double middle = DelayLine::shortest + delay_samples;
        double apart = 0.5 * heard_spread_.next(spread_);

        double left = flanged(left_, stereo[2 * i], middle, middle + swing_.at(0.0) * swing_samples);
        double right = flanged(right_, stereo[2 * i + 1], middle, middle + swing_.at(apart) * swing_samples);
        stereo[2 * i] = static_cast<float>(left);
        stereo[2 * i + 1] = static_cast<float>(right);
    }
}
