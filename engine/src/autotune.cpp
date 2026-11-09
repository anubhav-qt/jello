#include "autotune.h"

#include <algorithm>
#include <cmath>

namespace {

// The note number of `hz`, with fractions: 69 is A4.
float note_of(float hz, float a4_hz) {
    return 69.0f + 12.0f * std::log2(hz / a4_hz);
}

float hz_of(float note, float a4_hz) {
    return a4_hz * std::exp2((note - 69.0f) / 12.0f);
}

bool in_scale(std::uint16_t scale, int note) {
    int letter = ((note % 12) + 12) % 12;
    return (scale & (1u << letter)) != 0;
}

}  // namespace

Autotune::Autotune(int sample_rate) : sample_rate_(sample_rate) {
    set(0.0f, 0.0f);
}

void Autotune::set(float strength, float speed_ms) {
    strength_ = std::clamp(strength, 0.0f, 1.0f);
    speed_ms_ = std::clamp(speed_ms, 0.0f, slowest_ms);
    if (speed_ms_ <= 0.0f) {
        follow_ = 1.0f;
    } else {
        float samples = speed_ms_ * static_cast<float>(sample_rate_) / 1000.0f;
        follow_ = 1.0f - std::exp(-1.0f / samples);
    }
}

void Autotune::set_scale(std::uint16_t notes) {
    scale_ = notes & 0x0fff;
}

void Autotune::set_tuning(float a4_hz) {
    a4_hz_ = a4_hz;
}

float Autotune::target_hz(float heard_hz, float melody_hz) const {
    if (heard_hz <= 0.0f) {
        return 0.0f;
    }
    float heard = note_of(heard_hz, a4_hz_);

    if (melody_hz > 0.0f) {
        // The melody's note in the octave nearest the voice: a man can
        // sing a line typed an octave up.
        float melody = note_of(melody_hz, a4_hz_);
        float apart = melody - heard;
        float octaves = std::round(apart / 12.0f);
        return hz_of(melody - 12.0f * octaves, a4_hz_);
    }

    if (scale_ == 0) {
        return 0.0f;
    }
    int nearest = static_cast<int>(std::lround(heard));
    for (int away = 0; away <= 6; away++) {
        // The closer of the two notes this far away wins; the lower if both
        // are as close.
        int below = nearest - away;
        int above = nearest + away;
        bool below_fits = in_scale(scale_, below);
        bool above_fits = in_scale(scale_, above);
        if (below_fits && above_fits) {
            if (std::fabs(heard - below) <= std::fabs(heard - above)) {
                return hz_of(static_cast<float>(below), a4_hz_);
            }
            return hz_of(static_cast<float>(above), a4_hz_);
        }
        if (below_fits) {
            return hz_of(static_cast<float>(below), a4_hz_);
        }
        if (above_fits) {
            return hz_of(static_cast<float>(above), a4_hz_);
        }
    }
    return 0.0f;
}

float Autotune::next_ratio(float heard_hz, float melody_hz) {
    float target = target_hz(heard_hz, melody_hz);
    float wanted = 0.0f;
    if (target > 0.0f) {
        wanted = strength_ * 1200.0f * std::log2(target / heard_hz);
    }
    if (heard_hz <= 0.0f) {
        // Nothing to bend; keep the bend for when the note comes back.
        return 1.0f;
    }
    bend_cents_ += (wanted - bend_cents_) * follow_;
    return std::exp2(bend_cents_ / 1200.0f);
}

void Autotune::reset() {
    bend_cents_ = 0.0f;
}
