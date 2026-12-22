// The Instruments page (docs/design.md#instruments-page): every sound the
// player can pick, in groups by how it feels (src/feels.rs). A sound is a
// preset in Sounds, a drum kit, an instrument no preset plays, or a starter
// not downloaded yet, which waits in the place it will have.
//
// Picking one plays it on the picked track. A drums track can't play an
// instrument, nor an instrument track a kit, so then the sound gets a track
// of its own.

use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::commands::{SoundView, follow_picked_track, settings_folder, sound_view_of, sounds_folder};
use crate::compose::Composer;
use crate::drums::DrumPad;
use crate::engine::Engine;
use crate::feels::{self, Feel, feel_of};
use crate::instruments;
use crate::key_map::KeyMap;
use crate::kit_file;
use crate::presets;
use crate::roles::{self, Role};
use crate::sketch_tracks::{Made, add_track, instrument_sound};
use crate::sound_profile::SoundProfile;
use crate::starters::{StarterView, Starters, starter_views};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PickKind {
    Preset,
    Kit,
    Instrument,
    // A starter not downloaded yet: a click downloads it.
    Starter,
}

// One sound on the page.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SoundPick {
    pub name: String,
    pub kind: PickKind,
    // False for a preset file that can't be read.
    pub readable: bool,
    // Whether new songs start with it. Only a preset can be the one.
    pub starting: bool,
    // How big a starter is, whose, and whether it is on its way.
    pub starter: Option<StarterView>,
}

// The sounds that feel alike, by name.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FeelGroup {
    pub feel: Feel,
    pub sounds: Vec<SoundPick>,
}

// Every sound to pick, by feel: the presets in `sounds`, with `starting` the
// one new songs start with, what is in `instruments_folder`, and the
// starters not in it yet. A feel with no sounds is left out, but the
// player's own is always there, since it takes the next one saved.
pub fn groups(sounds: &Path, instruments_folder: Option<&Path>, starting: Option<&str>, starters: &Starters) -> Vec<FeelGroup> {
    let mut all = Vec::new();
    let mut to_fetch = Vec::new();
    for starter in starter_views(instruments_folder, starters) {
        if starter.fetched {
            continue;
        }
        to_fetch.push(starter.name);
        all.push(SoundPick {
            name: String::from(starter.name),
            kind: PickKind::Starter,
            readable: true,
            starting: false,
            starter: Some(starter),
        });
    }
    for preset in presets::list(sounds, starting) {
        // A preset left behind by a starter that is gone can't play, so the
        // starter's own tile stands for both.
        if to_fetch.contains(&preset.name.as_str()) {
            continue;
        }
        all.push(SoundPick {
            name: preset.name,
            kind: PickKind::Preset,
            readable: preset.readable,
            starting: preset.starting,
            starter: None,
        });
    }
    for sound in roles::sketch_sounds(sounds, instruments_folder) {
        if !sound.instrument {
            continue;
        }
        let mut kind = PickKind::Instrument;
        if sound.role == Role::Drums {
            kind = PickKind::Kit;
        }
        all.push(SoundPick {
            name: sound.name,
            kind,
            readable: true,
            starting: false,
            starter: None,
        });
    }
    all.sort_by_key(|pick| pick.name.to_lowercase());

    let mut groups = Vec::new();
    for feel in feels::ORDER {
        let mut alike = Vec::new();
        for pick in &all {
            if feel_of(&pick.name) == feel {
                alike.push(pick.clone());
            }
        }
        if !alike.is_empty() || feel == Feel::Yours {
            groups.push(FeelGroup { feel, sounds: alike });
        }
    }
    groups
}

// Plays sound `name`, made of `made`, on the picked track, or if that is of
// the other sort, drums or notes, on the track already called that, or on a
// new one. Fails, changing nothing, with no room for the new one.
pub fn pick(composer: &mut Composer, engine: &mut Engine, name: &str, made: &Made) -> Result<(), String> {
    let is_kit = matches!(made, Made::Kit);
    if composer.tracks().picked_track().is_drums() == is_kit {
        return play_on_picked_track(composer, engine, name, made);
    }
    if let Some(track) = track_playing(composer, name, is_kit) {
        composer.tracks_mut().pick(engine, track);
        return Ok(());
    }
    add_track(composer, engine, name, made)
}

// The track called `name`, from 0, among the drums tracks (`drums`) or the
// others, if there is one.
fn track_playing(composer: &Composer, name: &str, drums: bool) -> Option<usize> {
    for (index, track) in composer.tracks().list().iter().enumerate() {
        if track.is_drums() == drums && track.name(index + 1) == name {
            return Some(index);
        }
    }
    None
}

// Plays sound `name`, made of `made`, on the picked track, which has to be of
// its sort.
pub fn play_on_picked_track(composer: &mut Composer, engine: &mut Engine, name: &str, made: &Made) -> Result<(), String> {
    let sound = match made {
        Made::Kit => return play_kit(composer, engine, name),
        Made::Preset(sound) => sound.clone(),
        Made::Instrument => instrument_sound(name),
    };
    composer.check_picked_routing(&sound.connections)?;
    composer.take_preset(engine, name, &sound)
}

// Makes kit `name` the picked drums track's. Which pads stop each other
// comes with the kit, unless the player changed that.
fn play_kit(composer: &mut Composer, engine: &mut Engine, name: &str) -> Result<(), String> {
    let drums = composer.drums();
    let before = kit_file::of_kit(drums.kit.as_deref()).groups;
    let pads = drums.pads;
    let now = pads.map(|pad| pad.group);
    composer.set_drum_kit(engine, Some(name))?;
    if now != before {
        return Ok(());
    }
    let groups = kit_file::of_kit(Some(name)).groups;
    for (pad, settings) in pads.into_iter().enumerate() {
        let group = groups[pad];
        composer.set_drum_pad(engine, pad, DrumPad { group, ..settings });
    }
    Ok(())
}

// Instruments that feel alike, as the kit and oscillator pickers show them:
// those in the folder, then the starters to fetch.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct InstrumentGroup {
    feel: Feel,
    names: Vec<String>,
    starters: Vec<StarterView>,
}

// The instruments called `names` and the unfetched ones of `starters`, by
// feel, with the empty groups left out. For drums (`drums`) only the kits
// and the player's own, which may be kits. For notes, no kit to fetch.
pub fn instrument_groups(names: &[String], starters: &[StarterView], drums: bool) -> Vec<InstrumentGroup> {
    let mut groups = Vec::new();
    for feel in feels::ORDER {
        if drums && feel != Feel::Punchy && feel != Feel::Yours {
            continue;
        }
        let mut group = InstrumentGroup {
            feel,
            names: Vec::new(),
            starters: Vec::new(),
        };
        for name in names {
            if feel_of(name) == feel {
                group.names.push(name.clone());
            }
        }
        for starter in starters {
            if feel_of(starter.name) == feel && starter.drums == drums && !starter.fetched {
                group.starters.push(starter.clone());
            }
        }
        if !group.names.is_empty() || !group.starters.is_empty() {
            groups.push(group);
        }
    }
    groups
}

// The groups the page shows, listed again each time it asks.
#[tauri::command]
pub fn sound_picks(app: AppHandle, starters: State<'_, Mutex<Starters>>) -> Result<Vec<FeelGroup>, String> {
    // A kit.toml the player changed shows, as in the kit picker.
    kit_file::forget_all();
    let starting = presets::starting_name(&settings_folder(&app)?);
    let folder = instruments::folder();
    let starters = starters.lock().unwrap();
    Ok(groups(&sounds_folder(&app)?, folder.as_deref(), starting.as_deref(), &starters))
}

// A click on sound `name`, a `kind`: it plays, and the keys follow its track.
#[tauri::command]
pub fn pick_sound(app: AppHandle, name: String, kind: PickKind) -> Result<SoundView, String> {
    let now = Instant::now();
    let made = made_of(&app, &name, kind)?;
    let key_map = app.state::<Mutex<KeyMap>>();
    let composer = app.state::<Mutex<Composer>>();
    let engine = app.state::<Mutex<Engine>>();
    let mut key_map = key_map.lock().unwrap();
    let mut composer = composer.lock().unwrap();
    let mut engine = engine.lock().unwrap();
    engine.start_audio()?;
    pick(&mut composer, &mut engine, &name, &made)?;
    follow_picked_track(&mut key_map, &composer);
    Ok(sound_view_of(&mut engine, &composer, now))
}

fn made_of(app: &AppHandle, name: &str, kind: PickKind) -> Result<Made, String> {
    if kind == PickKind::Starter {
        return Err(format!("{name} isn't downloaded yet"));
    }
    if kind == PickKind::Preset {
        let sound = presets::read(&sounds_folder(app)?, name, &SoundProfile::new())?;
        return Ok(Made::Preset(sound));
    }
    if !instruments::list().iter().any(|listed| listed == name) {
        return Err(format!("there is no instrument called {name}"));
    }
    // One that failed may have its files fixed by now.
    instruments::try_again(name);
    if kind == PickKind::Kit {
        return Ok(Made::Kit);
    }
    Ok(Made::Instrument)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;

    use crate::engine::TRACK_COUNT;
    use crate::presets::test_folder;
    use crate::tracks::Track;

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

    // Each group as its feel and its sounds' names, a starter's marked "+".
    fn words(groups: &[FeelGroup]) -> Vec<String> {
        let mut words = Vec::new();
        for group in groups {
            let mut line = format!("{:?}:", group.feel);
            for sound in &group.sounds {
                line.push(' ');
                if sound.kind == PickKind::Starter {
                    line.push('+');
                }
                line.push_str(&sound.name.replace(' ', ""));
            }
            words.push(line);
        }
        words
    }

    // The groups, with every starter there but the ones called `missing`.
    fn groups_missing(label: &str, missing: &[&str]) -> Vec<FeelGroup> {
        let sounds = test_folder(&format!("{label}-sounds"));
        let instruments = test_folder(&format!("{label}-instruments"));
        for starter in crate::starters::all() {
            if !missing.contains(&starter.name) {
                fs::create_dir_all(instruments.join(starter.name)).unwrap();
            }
        }
        fs::create_dir_all(instruments.join("My Harp")).unwrap();
        for name in ["cloud pad", "My Pad"] {
            presets::save(&sounds, name, &SoundProfile::new().sound()).unwrap();
        }
        for name in ["Marimba", "Glockenspiel"] {
            presets::save(&sounds, name, &instrument_sound(name)).unwrap();
        }
        fs::write(sounds.join("Broken.sound"), "not a sound").unwrap();
        groups(&sounds, Some(&instruments), Some("My Pad"), &Starters::default())
    }

    #[test]
    fn sounds_group_by_feel_with_the_player_s_own_last_by_name() {
        let groups = groups_missing("picks", &["Glockenspiel", "Rock Kit"]);
        let words = words(&groups);
        // A starter still to fetch stands where it will be, once, though its
        // preset is there.
        assert_eq!(words[7], "Sparkly: Balafon +Glockenspiel Kalimba TubularBells Xylophone");
        assert!(words[8].contains(" HandDrums +RockKit RoomKit "), "{}", words[8]);
        assert_eq!(words[9], "Yours: Broken cloudpad MyHarp MyPad");

        let yours = &groups[9].sounds;
        assert!(!yours[0].readable);
        assert_eq!(yours[1].kind, PickKind::Preset);
        assert_eq!(yours[2].kind, PickKind::Instrument);
        assert!(yours[3].starting);
        assert_eq!(groups[8].sounds[0].kind, PickKind::Kit);
        let marimba: Vec<&SoundPick> = groups[1].sounds.iter().filter(|sound| sound.name == "Marimba").collect();
        assert_eq!(marimba.len(), 1);
    }

    #[test]
    fn a_new_player_sees_every_starter_to_download_and_room_for_their_own() {
        let sounds = test_folder("picks-new-sounds");
        let instruments = test_folder("picks-new-instruments");
        let groups = groups(&sounds, Some(&instruments), None, &Starters::default());
        let mut count = 0;
        for group in &groups {
            for sound in &group.sounds {
                assert_eq!(sound.kind, PickKind::Starter);
                assert!(sound.starter.is_some());
                count += 1;
            }
        }
        assert_eq!(count, crate::starters::all().len());
        assert_eq!(groups.last().unwrap().feel, Feel::Yours);
        assert!(groups.last().unwrap().sounds.is_empty());
    }

    #[test]
    fn a_sound_plays_on_the_picked_track() {
        let (mut composer, mut engine) = studio();
        pick(&mut composer, &mut engine, "Low Bass", &preset()).unwrap();
        assert_eq!(names(&composer), vec!["Low Bass"]);
        assert_eq!(composer.lit_preset(), Some("Low Bass"));
        pick(&mut composer, &mut engine, "My Harp", &Made::Instrument).unwrap();
        assert_eq!(names(&composer), vec!["My Harp"]);
        assert_eq!(composer.lit_preset(), Some("My Harp"));
        assert_eq!(composer.sound_profile().sound().instruments[0].as_deref(), Some("My Harp"));
    }

    #[test]
    fn a_kit_gets_a_drums_track_of_its_own_and_the_next_kit_takes_its_place() {
        crate::instruments::testing::use_test_folder();
        let kit = crate::instruments::testing::KIT;
        let family = crate::instruments::testing::FAMILY;
        let (mut composer, mut engine) = studio();
        pick(&mut composer, &mut engine, "Low Bass", &preset()).unwrap();
        pick(&mut composer, &mut engine, kit, &Made::Kit).unwrap();
        assert_eq!(names(&composer), vec!["Low Bass", kit]);
        assert!(composer.tracks().picked_track().is_drums());
        pick(&mut composer, &mut engine, family, &Made::Kit).unwrap();
        assert_eq!(names(&composer), vec!["Low Bass", family]);
    }

    #[test]
    fn going_back_and_forth_makes_no_more_tracks() {
        crate::instruments::testing::use_test_folder();
        let kit = crate::instruments::testing::KIT;
        let (mut composer, mut engine) = studio();
        pick(&mut composer, &mut engine, "Low Bass", &preset()).unwrap();
        for _ in 0..3 {
            pick(&mut composer, &mut engine, kit, &Made::Kit).unwrap();
            assert_eq!(composer.tracks().picked(), 1);
            pick(&mut composer, &mut engine, "Low Bass", &preset()).unwrap();
            assert_eq!(composer.tracks().picked(), 0);
        }
        assert_eq!(names(&composer), vec!["Low Bass", kit]);

        // A track of the other sort with that name is not the one meant.
        composer.tracks_mut().picked_track_mut().rename(Some(kit));
        pick(&mut composer, &mut engine, kit, &Made::Kit).unwrap();
        assert_eq!(composer.tracks().picked(), 1);
    }

    #[test]
    fn a_kit_brings_its_own_choke_groups_unless_the_player_changed_them() {
        crate::instruments::testing::use_test_folder();
        let kit = crate::instruments::testing::KIT;
        let family = crate::instruments::testing::FAMILY;
        let (mut composer, mut engine) = studio();
        let groups = |composer: &Composer| composer.drums().pads.map(|pad| pad.group);
        pick(&mut composer, &mut engine, kit, &Made::Kit).unwrap();
        assert_eq!(groups(&composer), kit_file::of_kit(Some(kit)).groups);
        pick(&mut composer, &mut engine, family, &Made::Kit).unwrap();
        assert_eq!(groups(&composer), kit_file::of_kit(Some(family)).groups);
        assert_ne!(groups(&composer), kit_file::of_kit(Some(kit)).groups);

        let snare = composer.drums().pads[1];
        composer.set_drum_pad(&mut engine, 1, DrumPad { group: 4, level: 50, ..snare });
        let theirs = groups(&composer);
        pick(&mut composer, &mut engine, kit, &Made::Kit).unwrap();
        assert_eq!(groups(&composer), theirs);
        assert_eq!(composer.drums().pads[1].level, 50);
    }

    #[test]
    fn the_pickers_group_by_feel_and_the_drums_one_has_only_kits_and_the_player_s_own() {
        let instruments = test_folder("pickers");
        for name in ["Marimba", "My Cello", "Rock Kit"] {
            fs::create_dir_all(instruments.join(name)).unwrap();
        }
        let names = instruments::names_in(&instruments);
        let views = starter_views(Some(&instruments), &Starters::default());
        let said = |drums: bool| {
            let mut words = Vec::new();
            for group in instrument_groups(&names, &views, drums) {
                words.push((group.feel, group.names.join(" "), group.starters.len()));
            }
            words
        };
        let drums = said(true);
        assert_eq!(drums.len(), 2);
        assert_eq!(drums[0].0, Feel::Punchy);
        assert_eq!(drums[0].1, "Rock Kit");
        // Every kit is offered to fetch but the one there.
        let kits = views.iter().filter(|view| view.drums).count();
        assert_eq!(drums[0].2, kits - 1);
        assert_eq!(drums[1], (Feel::Yours, String::from("My Cello"), 0));

        let notes = said(false);
        assert_eq!(notes.len(), 10);
        assert_eq!(notes[1].1, "Marimba");
        // The kit there can play notes too, but none is offered to fetch.
        assert_eq!(notes[8], (Feel::Punchy, String::from("Rock Kit"), 0));
    }

    #[test]
    fn a_kit_with_no_track_left_changes_nothing() {
        crate::instruments::testing::use_test_folder();
        let (mut composer, mut engine) = studio();
        while composer.tracks().len() < TRACK_COUNT {
            composer.tracks_mut().add(&mut engine, Track::new()).unwrap();
        }
        let before = names(&composer);
        let refused = pick(&mut composer, &mut engine, crate::instruments::testing::KIT, &Made::Kit);
        assert!(refused.unwrap_err().contains("is the most"));
        assert_eq!(names(&composer), before);
    }
}
