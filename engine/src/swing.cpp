#include "swing.h"

#include <cmath>

#include "effect.h"

namespace {

constexpr double pi = 3.14159265358979323846;

int samples_in_ms(int ms, int sample_rate) {
    return sample_rate * ms / 1000;
}

// The swing's height, from -1 to 1, at `turn` of the way round.
double height_at(double turn) {
    return std::sin(2.0 * pi * turn);
}

}  // namespace

Swing::Swing(int sample_rate, double speed_hz, double cycle_beats)
    : sample_rate_(sample_rate),
      speed_hz_(speed_hz),
      cycle_(cycle_beats),
      leaving_cycle_(cycle_beats),
      heard_speed_hz_(samples_in_ms(effect_glide_ms, sample_rate)),
      heard_on_beat_(samples_in_ms(effect_crossfade_ms, sample_rate)),
      heard_cycle_(samples_in_ms(effect_crossfade_ms, sample_rate)) {
    settle();
}

void Swing::set_speed(double hz) {
    speed_hz_ = hz;
}

void Swing::set_cycle(double beats) {
    if (beats == cycle_) {
        return;
    }
    leaving_cycle_ = cycle_;
    cycle_ = beats;
    heard_cycle_.jump_to(0.0);
}

void Swing::set_on_beat(bool on_beat) {
    on_beat_ = on_beat;
}

double Swing::speed() const {
    return speed_hz_;
}

double Swing::cycle() const {
    return cycle_;
}

bool Swing::is_on_beat() const {
    return on_beat_;
}

void Swing::settle() {
    heard_speed_hz_.jump_to(speed_hz_);
    heard_on_beat_.jump_to(switch_number(on_beat_));
    heard_cycle_.jump_to(1.0);
}

void Swing::next(double beat) {
    turn_ += heard_speed_hz_.next(speed_hz_) / sample_rate_;
    turn_ -= std::floor(turn_);
    beat_turn_ = std::fmod(beat, cycle_) / cycle_;
    leaving_turn_ = std::fmod(beat, leaving_cycle_) / leaving_cycle_;
    beat_share_ = heard_on_beat_.next(switch_number(on_beat_));
    cycle_share_ = heard_cycle_.next(1.0);
}

double Swing::at(double offset) const {
    double at_speed = height_at(turn_ + offset);
    double on_beat = height_at(beat_turn_ + offset);
    double leaving = height_at(leaving_turn_ + offset);
    on_beat = leaving + (on_beat - leaving) * cycle_share_;
    return at_speed + (on_beat - at_speed) * beat_share_;
}
