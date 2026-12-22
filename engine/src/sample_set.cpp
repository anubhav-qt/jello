#include "sample_set.h"

#include <cmath>

namespace {

// The longest recording a zone can hold: 10 minutes at 48,000 a second.
constexpr std::uint64_t most_frames = 48000ull * 600ull;

// One frame of `zone`'s channel `channel`, by its number counted on from
// the start. A looping zone carries on round its loop past its end, so the
// frames read across the loop's seam are the ones heard there. Before the
// start, and past the end of a zone that plays once, it is silent.
float frame_at(const SampleZone& zone, std::int64_t index, int channel) {
    if (index < 0) {
        return 0.0f;
    }
    std::uint64_t place = static_cast<std::uint64_t>(index);
    if (zone.loops()) {
        if (place >= zone.loop_end) {
            std::uint64_t loop_length = zone.loop_end - zone.loop_start;
            place = zone.loop_start + (place - zone.loop_end) % loop_length;
        }
    }
    if (place >= zone.frame_count) {
        return 0.0f;
    }
    return zone.frames[place * zone.channels + channel];
}

// The height between frames `a` and `b` a share `t` of the way along, from
// the frames on either side too: 4-point, 3rd-order Hermite.
double hermite(double before, double a, double b, double after, double t) {
    double c1 = 0.5 * (b - before);
    double c2 = before - 2.5 * a + 2.0 * b - 0.5 * after;
    double c3 = 0.5 * (after - before) + 1.5 * (a - b);
    return ((c3 * t + c2) * t + c1) * t + a;
}

// How much further off a zone counts for not being made for the touch: more
// than any two notes are apart, so one made for it always comes first.
constexpr int wrong_touch_distance = 1000;

// How far `note` is outside `zone`'s notes, in notes; 0 inside them.
int distance_to(const SampleZone& zone, int note) {
    if (note < zone.lowest_note) {
        return zone.lowest_note - note;
    }
    if (note > zone.highest_note) {
        return note - zone.highest_note;
    }
    return 0;
}

// Whether `a` and `b` are the same notes at the same touches.
bool are_repeats(const SampleZone& a, const SampleZone& b) {
    if (a.lowest_note != b.lowest_note || a.highest_note != b.highest_note) {
        return false;
    }
    return a.lowest_touch == b.lowest_touch && a.highest_touch == b.highest_touch;
}

}  // namespace

bool SampleZone::loops() const {
    return loop_end > loop_start;
}

SampleSet::SampleSet(int id) : id_(id) {}

int SampleSet::id() const {
    return id_;
}

bool SampleSet::add_zone(const SampleZone& zone) {
    if (zone.channels < 1) {
        return false;
    }
    if (zone.channels > 2) {
        return false;
    }
    if (zone.frame_count > most_frames) {
        return false;
    }
    if (zone.lowest_note > zone.highest_note) {
        return false;
    }
    if (zone.lowest_touch > zone.highest_touch) {
        return false;
    }
    if (zone.loop_end > zone.frame_count) {
        return false;
    }
    if (std::isnan(zone.tune_cents)) {
        return false;
    }
    if (zone.frame_count > 0) {
        if (zone.frames == nullptr) {
            return false;
        }
    }

    if (zone.trigger == SampleTrigger::release) {
        release_zones_.push_back(zone);
    } else if (zone.trigger == SampleTrigger::pedal_down) {
        pedal_down_zones_.push_back(zone);
    } else if (zone.trigger == SampleTrigger::pedal_up) {
        pedal_up_zones_.push_back(zone);
    } else {
        zones_.push_back(zone);
    }
    return true;
}

const SampleZone* SampleSet::zone_for(int note, int touch, std::uint32_t turn) const {
    const SampleZone* nearest = nullptr;
    int nearest_distance = 0;
    for (const SampleZone& zone : zones_) {
        int distance = distance_to(zone, note);
        if (touch < zone.lowest_touch || touch > zone.highest_touch) {
            distance += wrong_touch_distance;
        }
        if (nearest == nullptr || distance < nearest_distance) {
            nearest = &zone;
            nearest_distance = distance;
        }
    }
    if (nearest == nullptr) {
        return nullptr;
    }
    return taking_turns(*nearest, turn);
}

const SampleZone* SampleSet::exact_zone_for(int note, int touch, std::uint32_t turn) const {
    for (const SampleZone& zone : zones_) {
        if (plays(zone, note, touch)) {
            return taking_turns(zone, turn);
        }
    }
    return nullptr;
}

const SampleZone* SampleSet::taking_turns(const SampleZone& first, std::uint32_t turn) const {
    std::uint32_t repeats = 0;
    for (const SampleZone& zone : zones_) {
        if (are_repeats(zone, first)) {
            repeats += 1;
        }
    }

    std::uint32_t left = turn % repeats;
    for (const SampleZone& zone : zones_) {
        if (!are_repeats(zone, first)) {
            continue;
        }
        if (left == 0) {
            return &zone;
        }
        left -= 1;
    }
    return &first;
}

const std::vector<SampleZone>& SampleSet::release_zones() const {
    return release_zones_;
}

const std::vector<SampleZone>& SampleSet::pedal_zones(bool down) const {
    if (down) {
        return pedal_down_zones_;
    }
    return pedal_up_zones_;
}

bool SampleSet::plays(const SampleZone& zone, int note, int touch) {
    if (distance_to(zone, note) != 0) {
        return false;
    }
    if (touch < zone.lowest_touch) {
        return false;
    }
    return touch <= zone.highest_touch;
}

Stereo read_zone(const SampleZone& zone, double place) {
    Stereo height;
    if (is_past_end(zone, place)) {
        return height;
    }
    double whole = std::floor(place);
    double share = place - whole;
    std::int64_t index = static_cast<std::int64_t>(whole);

    double left = hermite(frame_at(zone, index - 1, 0), frame_at(zone, index, 0), frame_at(zone, index + 1, 0),
                          frame_at(zone, index + 2, 0), share);
    double right = left;
    if (zone.channels == 2) {
        right = hermite(frame_at(zone, index - 1, 1), frame_at(zone, index, 1), frame_at(zone, index + 1, 1),
                        frame_at(zone, index + 2, 1), share);
    }
    height.left = left * zone.gain;
    height.right = right * zone.gain;
    return height;
}

double move_through(const SampleZone& zone, double place, double step) {
    double moved = place + step;
    if (zone.loops()) {
        double loop_end = static_cast<double>(zone.loop_end);
        double loop_length = static_cast<double>(zone.loop_end - zone.loop_start);
        while (moved >= loop_end) {
            moved -= loop_length;
        }
        return moved;
    }
    double end = static_cast<double>(zone.frame_count);
    if (moved > end) {
        return end;
    }
    return moved;
}

bool is_past_end(const SampleZone& zone, double place) {
    if (zone.loops()) {
        return false;
    }
    return place >= static_cast<double>(zone.frame_count);
}
