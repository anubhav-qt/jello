// The sketch's tracks (docs/design.md#sketch): a click on a sound in the
// Sketch tab picks the sketch's track called by that sound's name, or makes
// one playing it. So each sound tried is a track, with its own strip in the
// Mix column, carried into the new song. A track left untouched (nothing
// recorded on it, no section using it, its volume, pan and effects as a new
// track's) is dropped once another sound is picked, so trying sounds one
// after another doesn't fill the sketch with tracks.

use crate::commands::{add_drums_track_on, remove_track_on};
use crate::compose::Composer;
use crate::engine::{Engine, FULL_VOLUME, Kind, TRACK_COUNT};
use crate::mix::Strip;
use crate::sound_file::Sound;
use crate::sound_profile::SoundProfile;
use crate::tracks::Track;

// What a sketch sound is made of.
pub enum Made {
    // A preset, read from its file.
    Preset(Sound),
    // A drum kit in the Instruments folder.
    Kit,
    // Another instrument in the Instruments folder, played as a sample.
    Instrument,
}

// The track called `name`, from 0, if the sketch has one.
pub fn track_called(composer: &Composer, name: &str) -> Option<usize> {
    for (index, track) in composer.tracks().list().iter().enumerate() {
        if track.name(index + 1) == name {
            return Some(index);
        }
    }
    None
}

// Whether track `track`, from 0, is as a new track is: nothing on it in the
// loop or any section, full volume, and a new strip in the mix.
pub fn is_untouched(composer: &Composer, engine: &mut Engine, track: usize) -> bool {
    let Some(kept) = composer.tracks().list().get(track) else {
        return false;
    };
    if kept.volume() != FULL_VOLUME {
        return false;
    }
    if let Some((_, layers)) = engine.loop_to_keep() {
        for layer in layers {
            if layer.track == track {
                return false;
            }
        }
    }
    for section in composer.sections() {
        for layer in &section.layers {
            if layer.track == track {
                return false;
            }
        }
    }
    let mix = composer.mix_now();
    match mix.tracks.get(track) {
        Some(strip) => *strip == Strip::new(),
        None => true,
    }
}

// Picks the sketch's track for sound `name`, made of `made`, making it if
// the sketch has none, and drops the track picked before if it is
// untouched. Fails, changing nothing, with every track in use.
pub fn pick_sound(composer: &mut Composer, engine: &mut Engine, name: &str, made: &Made) -> Result<(), String> {
    if let Some(track) = track_called(composer, name) {
        composer.tracks_mut().pick(engine, track);
        return Ok(());
    }

    let before = composer.tracks().picked();
    let mut drop_before = is_untouched(composer, engine, before);
    // With other tracks there, the untouched one goes first, which frees
    // its place for the new one.
    if drop_before && composer.tracks().len() > 1 {
        remove_track_on(composer, engine, before + 1)?;
        drop_before = false;
    }
    if composer.tracks().len() >= TRACK_COUNT {
        return Err(format!("the sketch has {TRACK_COUNT} tracks, the most: remove one to try another sound"));
    }

    add_track(composer, engine, name, made)?;
    // The only track was untouched: it goes now that the new one is there.
    if drop_before {
        remove_track_on(composer, engine, before + 1)?;
    }
    Ok(())
}

// The sound of an instrument with no preset: a new song's, playing it.
pub fn instrument_sound(name: &str) -> Sound {
    let mut sound = SoundProfile::new().sound();
    sound.oscillators[0].kind = Kind::Sample;
    sound.instruments[0] = Some(String::from(name));
    sound
}

// Adds a track playing `name`, made of `made`, and picks it.
pub fn add_track(composer: &mut Composer, engine: &mut Engine, name: &str, made: &Made) -> Result<(), String> {
    let sound = match made {
        Made::Kit => {
            add_drums_track_on(composer, engine, name)?;
            return Ok(());
        }
        Made::Preset(sound) => sound.clone(),
        Made::Instrument => instrument_sound(name),
    };
    let Some(made_at) = composer.tracks_mut().add(engine, Track::new()) else {
        return Err(format!("{TRACK_COUNT} tracks is the most"));
    };
    composer.tracks_mut().pick(engine, made_at);
    if let Err(why) = composer.take_preset(engine, name, &sound) {
        remove_track_on(composer, engine, made_at + 1)?;
        return Err(why);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::mix::Place;

    fn studio() -> (Composer, Engine) {
        (Composer::new(), Engine::for_render().unwrap())
    }

    fn preset() -> Made {
        Made::Preset(SoundProfile::new().sound())
    }

    fn names(composer: &Composer) -> Vec<String> {
        let mut names = Vec::new();
        for (index, track) in composer.tracks().list().iter().enumerate() {
            names.push(track.name(index + 1));
        }
        names
    }

    #[test]
    fn trying_sounds_one_after_another_keeps_one_track() {
        let (mut composer, mut engine) = studio();
        pick_sound(&mut composer, &mut engine, "Low Bass", &preset()).unwrap();
        assert_eq!(names(&composer), vec!["Low Bass"]);
        pick_sound(&mut composer, &mut engine, "Glass Keys", &preset()).unwrap();
        assert_eq!(names(&composer), vec!["Glass Keys"]);
        assert_eq!(composer.tracks().picked(), 0);
    }

    #[test]
    fn a_touched_track_stays_and_is_picked_again_by_name() {
        let (mut composer, mut engine) = studio();
        pick_sound(&mut composer, &mut engine, "Low Bass", &preset()).unwrap();
        composer.tracks_mut().set_volume(&mut engine, 0, 60);
        pick_sound(&mut composer, &mut engine, "Glass Keys", &preset()).unwrap();
        assert_eq!(names(&composer), vec!["Low Bass", "Glass Keys"]);
        assert_eq!(composer.tracks().picked(), 1);

        // Back to the bass: Glass Keys is untouched, but a named track is
        // only picked, never made, so nothing is dropped.
        pick_sound(&mut composer, &mut engine, "Low Bass", &preset()).unwrap();
        assert_eq!(names(&composer), vec!["Low Bass", "Glass Keys"]);
        assert_eq!(composer.tracks().picked(), 0);
    }

    #[test]
    fn an_untouched_track_among_others_is_dropped_for_the_new_sound() {
        let (mut composer, mut engine) = studio();
        pick_sound(&mut composer, &mut engine, "Low Bass", &preset()).unwrap();
        composer.mix_mut().set_pan(&mut engine, Place::Track(0), -40).unwrap();
        pick_sound(&mut composer, &mut engine, "Glass Keys", &preset()).unwrap();
        pick_sound(&mut composer, &mut engine, "Soft Pad", &preset()).unwrap();
        assert_eq!(names(&composer), vec!["Low Bass", "Soft Pad"]);
        assert_eq!(composer.tracks().picked(), 1);
        // The bass keeps its pan through the removal.
        assert_eq!(composer.mix_now().tracks[0].pan, -40);
    }

    #[test]
    fn an_effect_keeps_a_track() {
        let (mut composer, mut engine) = studio();
        pick_sound(&mut composer, &mut engine, "Low Bass", &preset()).unwrap();
        assert!(is_untouched(&composer, &mut engine, 0));
        let mix = composer.mix_mut();
        crate::sketch_flavors::set_flavor(mix, &mut engine, 0, crate::sketch_flavors::Flavor::Room, true).unwrap();
        assert!(!is_untouched(&composer, &mut engine, 0));
        assert!(!is_untouched(&composer, &mut engine, 5));
    }

    #[test]
    fn a_full_sketch_refuses_a_new_sound_and_keeps_its_tracks() {
        let (mut composer, mut engine) = studio();
        for number in 0..TRACK_COUNT {
            let name = format!("Sound {number}");
            pick_sound(&mut composer, &mut engine, &name, &preset()).unwrap();
            composer.tracks_mut().set_volume(&mut engine, number, 50);
        }
        assert_eq!(composer.tracks().len(), TRACK_COUNT);
        let refused = pick_sound(&mut composer, &mut engine, "One more", &preset()).unwrap_err();
        assert!(refused.contains("remove one to try another sound"), "{refused}");
        assert_eq!(composer.tracks().len(), TRACK_COUNT);
        // A sound already in the sketch is still picked.
        pick_sound(&mut composer, &mut engine, "Sound 2", &preset()).unwrap();
        assert_eq!(composer.tracks().picked(), 2);
    }

    #[test]
    fn an_instrument_plays_as_a_sample_named_by_it() {
        let (mut composer, mut engine) = studio();
        pick_sound(&mut composer, &mut engine, "Harp", &Made::Instrument).unwrap();
        assert_eq!(names(&composer), vec!["Harp"]);
        let sound = composer.tracks().picked_track().sound_profile().sound();
        assert_eq!(sound.oscillators[0].kind, Kind::Sample);
        assert_eq!(sound.instruments[0].as_deref(), Some("Harp"));
    }

    #[test]
    fn a_kit_the_folder_lacks_fails_and_leaves_the_sketch_as_it_was() {
        let (mut composer, mut engine) = studio();
        pick_sound(&mut composer, &mut engine, "Low Bass", &preset()).unwrap();
        composer.tracks_mut().set_volume(&mut engine, 0, 60);
        assert!(pick_sound(&mut composer, &mut engine, "No Such Kit", &Made::Kit).is_err());
        assert_eq!(names(&composer), vec!["Low Bass"]);
    }
}
