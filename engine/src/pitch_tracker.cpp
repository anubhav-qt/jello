#include "pitch_tracker.h"

#include <cmath>

namespace {

// How close to repeating itself the sound must be for a pitch to count:
// lower is stricter. The same as pitch.rs.
constexpr float threshold = 0.15f;

// Stretches quieter than this, in dB below full scale, are silence.
constexpr float silence_db = -45.0f;

}  // namespace

PitchTracker::PitchTracker(int sample_rate) : half_rate_(sample_rate / 2) {
    shortest_cycle_ = static_cast<int>(std::floor(half_rate_ / highest_hz));
    longest_cycle_ = static_cast<int>(std::ceil(half_rate_ / lowest_hz));
}

void PitchTracker::push(float sample) {
    if (!has_odd_) {
        odd_ = sample;
        has_odd_ = true;
    } else {
        heard_[next_] = 0.5f * (odd_ + sample);
        next_ = (next_ + 1) % window;
        if (filled_ < window) {
            filled_++;
        }
        has_odd_ = false;
    }

    since_look_++;
    if (since_look_ < look_every) {
        return;
    }
    since_look_ = 0;
    if (filled_ < window) {
        hz_ = 0.0f;
        return;
    }
    look();
}

float PitchTracker::hz() const {
    return hz_;
}

void PitchTracker::reset() {
    heard_.fill(0.0f);
    filled_ = 0;
    next_ = 0;
    has_odd_ = false;
    since_look_ = 0;
    hz_ = 0.0f;
}

void PitchTracker::look() {
    // The stretch, oldest first.
    float power = 0.0f;
    for (int i = 0; i < window; i++) {
        float sample = heard_[(next_ + i) % window];
        frame_[i] = sample;
        power += sample * sample;
    }
    power /= window;
    if (power <= 0.0f || 10.0f * std::log10(power) < silence_db) {
        hz_ = 0.0f;
        return;
    }

    // How different the sound is from itself `delay` samples later.
    int width = window - longest_cycle_ - 1;
    int last_delay = longest_cycle_ + 1;
    for (int delay = 1; delay <= last_delay; delay++) {
        float total = 0.0f;
        for (int place = 0; place < width; place++) {
            float step = frame_[place] - frame_[place + delay];
            total += step * step;
        }
        differences_[delay] = total;
    }

    // Each difference against the mean of the ones before it, so short
    // delays don't win just for being short.
    normalized_[0] = 1.0f;
    float running = 0.0f;
    for (int delay = 1; delay <= last_delay; delay++) {
        running += differences_[delay];
        if (running > 0.0f) {
            normalized_[delay] = differences_[delay] * delay / running;
        } else {
            normalized_[delay] = 1.0f;
        }
    }

    // The first delay under the threshold, walked down to the bottom of its
    // dip.
    int found = 0;
    for (int delay = shortest_cycle_; delay <= longest_cycle_; delay++) {
        if (normalized_[delay] < threshold) {
            found = delay;
            while (found < longest_cycle_ && normalized_[found + 1] < normalized_[found]) {
                found++;
            }
            break;
        }
    }
    if (found == 0) {
        hz_ = 0.0f;
        return;
    }

    // Between whole samples: fit a curve through the dip and its two
    // neighbours.
    float before = normalized_[found - 1];
    float at = normalized_[found];
    float after = normalized_[found + 1];
    float bend = before - 2.0f * at + after;
    float exact = static_cast<float>(found);
    if (bend > 0.0f) {
        exact += 0.5f * (before - after) / bend;
    }
    hz_ = half_rate_ / exact;
}
