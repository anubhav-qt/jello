#include "flute_tube.h"

#include <algorithm>
#include <cmath>

namespace {

constexpr double pi = 3.14159265358979323846;

// The lowest pitch a flute holds, in Hz: A0, far below any real flute. Lower
// notes stay on it.
constexpr double lowest_hz = 27.5;

// The shortest delay it reads, in samples: reading needs two samples ahead.
constexpr double shortest_delay = 2.5;

// How much of what comes back up the tube is blown back into the jet, and
// how much goes straight on round the tube. The jet, half a period behind,
// pushes the note's own pitch on and holds back its octave, so the tube
// always sings the note asked for.
constexpr double jet_reflection = 0.5;
constexpr double end_reflection = 0.5;

// Measured: with nothing else changed, the tube sings about 5 cents sharp, so
// it is made that much longer.
constexpr double tuning_cents = 5.0;

// The pressure the softest and the firmest breath blow at. Below about 0.9 the
// tube stops singing, so the softest stays above it.
constexpr double softest_pressure = 0.95;
constexpr double firmest_pressure = 1.15;

// The tube's end filter's pole, from a dark tone to a bright one. Darker than
// this pulls the tube out of tune.
constexpr double darkest_pole = 0.7;
constexpr double brightest_pole = 0.45;

// How unevenly the hole's edge splits the air. An even split would give only
// odd harmonics, like a clarinet; a flute has its octave too.
constexpr double edge_unevenness = 0.6;

// How long the breath takes to rise, from a clean start to the longest chiff,
// and to fall once it stops, in seconds.
constexpr double quickest_rise_seconds = 0.008;
constexpr double slowest_rise_seconds = 0.07;
constexpr double fall_seconds = 0.03;

// The chiff: a burst of air noise at a tongued start, as loud as this share
// of the pressure at most at full breath, fading over this long.
constexpr double chiff_most_noise = 0.3;
constexpr double chiff_seconds = 0.03;

// The breath noise inside the tube at full breath, as a share of the
// pressure, and more again for a soft, airy breath. Every noise is scaled by
// the breath setting, so at 0 there is none at all.
constexpr double full_breath_noise = 0.07;
constexpr double airy_breath_noise = 0.08;

// The hiss heard beside the tone, how loud it is at full breath, and the
// pitch above which it softens.
constexpr double hiss_level = 0.25;
constexpr double hiss_hz = 5000.0;

// The vibrato: how far it moves the breath at full depth, how long a note
// waits before it starts, and how long it then takes to fade in.
constexpr double vibrato_most_share = 0.08;
constexpr double vibrato_wait_seconds = 0.25;
constexpr double vibrato_fade_seconds = 0.6;

// The slow drifts: how fast they wander, how far the breath's moves the
// pressure, how many cents the pitch's moves it, and how much the vibrato's
// speed wanders with them.
constexpr double drift_hz = 1.5;
constexpr double breath_drift_share = 0.03;
constexpr double pitch_drift_cents = 3.0;
constexpr double vibrato_speed_drift = 0.06;

// How much slow drift off the middle line is let through. Slow enough that it
// never pulls the pitch.
constexpr double blocker_pole = 0.9995;

// The tone heard: a gentle cut above the note, set this many times above
// it from the darkest tone to the brightest, and how sharp its bend is. It is
// outside the tube, so it never pulls the tube out of tune. At the middle tone
// the tube's 3rd harmonic sits about 20 dB under the 1st and the 6th about 45,
// as on a bansuri (measured, docs/design.md#flute).
constexpr double darkest_tone_multiple = 1.25;
constexpr double brightest_tone_multiple = 5.0;
constexpr double tone_q = 0.7071;

// The highest the tone's cut goes, as a share of the sample rate, so it stays
// below the top of what the sample rate can hold.
constexpr double highest_tone_share = 0.45;

// How loud the tube comes out, so it is about as loud as a triangle: measured
// at about 1.3 RMS untrimmed, against the triangle's 0.577.
constexpr double output_trim = 0.44;

// Which noise each part of the flute uses (Noise::start's `what`), on top of
// the place it was given, so none of them hiss alike.
constexpr std::uint64_t drift_what = 1u << 20;

// A one-pole filter's share to follow at `hz`.
double follow_share(double hz, int sample_rate) {
    return 1.0 - std::exp(-2.0 * pi * hz / sample_rate);
}

// A one-pole filter's share to settle over `seconds`.
double settle_share(double seconds, int sample_rate) {
    return 1.0 - std::exp(-1.0 / (seconds * sample_rate));
}

}  // namespace

int FluteTube::memory_size(int sample_rate) {
    int needed = static_cast<int>(sample_rate / lowest_hz) + 8;
    int size = 1;
    while (size < needed) {
        size *= 2;
    }
    return size * 2;
}

void FluteTube::attach(float* memory, int size, int sample_rate) {
    line_size_ = size / 2;
    tube_.memory = memory;
    tube_.mask = line_size_ - 1;
    jet_.memory = memory + line_size_;
    jet_.mask = line_size_ - 1;
    sample_rate_ = sample_rate;
    attached_ = true;
}

void FluteTube::Line::clear(int size) {
    std::fill(memory, memory + size, 0.0f);
    write = 0;
}

void FluteTube::Line::push(double value) {
    memory[write & mask] = static_cast<float>(value);
    write = (write + 1) & mask;
}

double FluteTube::Line::read_back(double back) const {
    double place = static_cast<double>(write) - back;
    double whole = std::floor(place);
    double t = place - whole;
    int at = static_cast<int>(whole);
    double before = memory[(at - 1) & mask];
    double here = memory[at & mask];
    double next = memory[(at + 1) & mask];
    double after = memory[(at + 2) & mask];

    // A curve through the four samples, so a pitch between samples keeps its
    // top.
    double a = -before / 6.0 + here / 2.0 - next / 2.0 + after / 6.0;
    double b = before / 2.0 - here + next / 2.0;
    double c = -before / 3.0 - here / 2.0 + next - after / 6.0;
    return ((a * t + b) * t + c) * t + here;
}

double FluteTube::Blocker::next(double value) {
    double blocked = value - in + blocker_pole * out;
    in = value;
    out = blocked;
    return blocked;
}

void FluteTube::blow(double cycle_step, double firmness, const FluteSettings& settings, std::uint64_t press_number,
                     std::uint64_t place) {
    if (!attached_) {
        return;
    }
    tube_.clear(line_size_);
    jet_.clear(line_size_);
    settings_ = settings;
    noise_.start(press_number, place);
    drift_noise_.start(press_number, place + drift_what);

    set_firmness(firmness);
    pressure_ = 0.0;
    double chiff = std::clamp(static_cast<double>(settings.chiff), 0.0, 1.0);
    double rise_seconds = quickest_rise_seconds + chiff * (slowest_rise_seconds - quickest_rise_seconds);
    rise_ = settle_share(rise_seconds, sample_rate_);
    fall_ = settle_share(fall_seconds, sample_rate_);
    blowing_ = true;
    age_ = 0;

    vibrato_phase_ = 0.0;
    breath_drift_ = 0.0;
    pitch_drift_ = 0.0;

    double tone = std::clamp(static_cast<double>(settings.tone), 0.0, 1.0);
    end_pole_ = darkest_pole + tone * (brightest_pole - darkest_pole);
    end_last_ = 0.0;
    double tone_span = brightest_tone_multiple / darkest_tone_multiple;
    tone_multiple_ = darkest_tone_multiple * std::pow(tone_span, tone);
    tone_filter_.clear();
    set_tone_filter(cycle_step);
    tube_blocker_ = Blocker{};
    heard_blocker_ = Blocker{};
    last_step_ = 0.0;
    set_lengths(cycle_step);
    hiss_ = 0.0;
    height_ = 0.0;
}

void FluteTube::set_firmness(double firmness) {
    firmness_ = std::clamp(firmness, 0.0, 1.0);
}

void FluteTube::stop() {
    blowing_ = false;
}

double FluteTube::height() const {
    return height_;
}

void FluteTube::set_lengths(double cycle_step) {
    double step = std::max(cycle_step, 1e-9);
    double period = std::exp2(tuning_cents / 1200.0) / step;

    // The end filter holds the sound back a little, by how far round its
    // cycle the note is, so the tube is made that much shorter.
    double angle = 2.0 * pi * step;
    double held_back = std::atan2(end_pole_ * std::sin(angle), 1.0 - end_pole_ * std::cos(angle)) / angle;

    // The jet is read on the sample it is written, one sample sooner than
    // the tube, which is given back here.
    double longest_delay = line_size_ - 4.0;
    length_ = std::clamp(period - held_back, shortest_delay, longest_delay);
    jet_length_ = std::clamp(period / 2.0 + 1.0, shortest_delay, longest_delay);
}

void FluteTube::set_tone_filter(double cycle_step) {
    double hz = cycle_step * sample_rate_ * tone_multiple_;
    double highest = highest_tone_share * sample_rate_;
    hz = std::clamp(hz, 1.0, highest);
    tone_filter_.set_low_pass(hz, tone_q, sample_rate_);
    filtered_step_ = cycle_step;
}

double FluteTube::next_pressure() {
    double target = 0.0;
    if (blowing_) {
        target = softest_pressure + firmness_ * (firmest_pressure - softest_pressure);
    }
    if (target > pressure_) {
        pressure_ += rise_ * (target - pressure_);
    } else {
        pressure_ += fall_ * (target - pressure_);
    }

    // Two slow random drifts, each white noise smoothed down to a wander and
    // brought back up to about the noise's own size.
    double drift_share = follow_share(drift_hz, sample_rate_);
    double drift_scale = std::sqrt((2.0 - drift_share) / drift_share);
    double wander = drift_noise_.height() * drift_scale;
    drift_noise_.next();
    breath_drift_ += drift_share * (wander - breath_drift_);
    double pitch_wander = drift_noise_.height() * drift_scale;
    drift_noise_.next();
    pitch_drift_ += drift_share * (pitch_wander - pitch_drift_);

    // The vibrato waits, then fades in, as a player's does.
    double seconds = static_cast<double>(age_) / sample_rate_;
    double fade = (seconds - vibrato_wait_seconds) / vibrato_fade_seconds;
    fade = std::clamp(fade, 0.0, 1.0);
    double depth = std::clamp(static_cast<double>(settings_.vibrato), 0.0, 1.0) * vibrato_most_share;
    double speed = static_cast<double>(settings_.vibrato_hz) * (1.0 + vibrato_speed_drift * breath_drift_);
    vibrato_phase_ += speed / sample_rate_;
    if (vibrato_phase_ >= 1.0) {
        vibrato_phase_ -= 1.0;
    }
    double vibrato = depth * fade * std::sin(2.0 * pi * vibrato_phase_);

    // Air noise, by the breath setting: more for a soft, airy breath, and a
    // burst at a tongued start. None at all when the breath setting is 0.
    double breath = std::clamp(static_cast<double>(settings_.breath), 0.0, 1.0);
    double chiff = std::clamp(static_cast<double>(settings_.chiff), 0.0, 1.0);
    double air = full_breath_noise;
    air += (1.0 - firmness_) * airy_breath_noise;
    air += chiff * chiff_most_noise * std::exp(-seconds / chiff_seconds);
    double noise_share = breath * air;
    double noise = noise_.height();
    noise_.next();

    // The hiss heard beside the tone follows the same air, softened.
    double hiss_share = follow_share(hiss_hz, sample_rate_);
    hiss_ += hiss_share * (noise - hiss_);

    age_ += 1;
    double moved = 1.0 + vibrato + breath_drift_share * breath_drift_ + noise_share * noise;
    return pressure_ * moved;
}

void FluteTube::advance(double cycle_step) {
    if (!attached_) {
        return;
    }

    // The pitch wanders by a few cents, as a player's does.
    double drifted = cycle_step * std::exp2(pitch_drift_ * pitch_drift_cents / 1200.0);
    if (drifted != last_step_) {
        set_lengths(drifted);
        last_step_ = drifted;
    }
    if (cycle_step != filtered_step_) {
        set_tone_filter(cycle_step);
    }

    double pressure = next_pressure();

    // What comes back up the tube is softened at its open end.
    double back = tube_.read_back(length_);
    double end = (1.0 - end_pole_) * back + end_pole_ * end_last_;
    end_last_ = end;
    double inside = tube_blocker_.next(end);

    // The jet: the breath, less some of what comes back, crosses the mouth
    // hole and is bent by its edge.
    jet_.push(pressure - jet_reflection * inside);
    double crossed = jet_.read_back(jet_length_);
    double bent = crossed * (crossed * crossed - 1.0);
    bent = std::clamp(bent, -1.0, 1.0);
    tube_.push(bent + end_reflection * inside);

    // What is heard is the air in the tube, split unevenly by the edge, with
    // the hiss of the breath beside it. Only the tube is softened above the
    // note: the hiss is air across the hole, heard high and low alike.
    double uneven = inside + edge_unevenness * inside * inside;
    double heard = heard_blocker_.next(uneven);
    double breath = std::clamp(static_cast<double>(settings_.breath), 0.0, 1.0);
    double airy = breath * (2.0 - firmness_);
    double tube = heard * output_trim;
    Stereo softened = tone_filter_.next(Stereo{tube, tube});
    height_ = softened.left + hiss_ * hiss_level * airy * pressure_;
}
