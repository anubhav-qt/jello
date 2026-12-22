<!-- The start page, "Stage": a plain dark stage, lit by note family, like the
     display on a piece of studio gear. A held key lights up at once and
     fades out slowly when let go, like a lamp cooling down. The page powers
     on from the top down. Its tabs share the
     keyboard: Play shows the notes held, Compose adds its tape, outlines
     the chord keys and guides the melody keys. Compose also has the sound
     and Mix panels. In every tab, right
     Shift and a lane under the keyboard show the looper, messages are
     typed out in the top bar, and the open song's name there opens the
     Songs panel (docs/adr/0038-song-files.md). The agent's panel docks on
     the right in every tab (docs/design.md#the-agent-mode). Sketch puts its
     mix and sounds on the left, and its story, parts and tune strip above
     the keys (docs/design.md#sketch). -->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount, tick } from "svelte";
  import { SvelteMap, SvelteSet } from "svelte/reactivity";
  import {
    songKeysOf,
    type ChordGuide,
    type ComposeView,
    type Fit,
    type SectionEdit,
    type SectionsView,
    type SongKeys,
  } from "./compose";
  import ComposeTape from "./ComposeTape.svelte";
  import SectionDetails from "./SectionDetails.svelte";
  import { clickThenLetGo } from "./dom";
  import { colorForNote, NOTE_COLORS } from "./note-colors";
  import Icon from "./Icon.svelte";
  import Keyboard from "./Keyboard.svelte";
  import LooperLane from "./LooperLane.svelte";
  import LoopTransport from "./LoopTransport.svelte";
  import {
    keysAcross,
    noteName,
    notesOf,
    type KeyLayout,
    type Platform,
  } from "./keyboard";
  import { beatsNow, canSaveLoop, hasLoop, type SoundSender, type SoundView } from "./sound";
  import { keysByNotes, keysOfPresses, keysPressedNow, layerPresses } from "./loop-keys";
  import SoundPanel from "./SoundPanel.svelte";
  import MixPanel from "./MixPanel.svelte";
  import type { MixSender, MixView } from "./mix";
  import type { SongSender, SongsView } from "./songs";
  import SongsPanel from "./SongsPanel.svelte";
  import type { Picked } from "./sound-scales";
  import type { Tab } from "./tabs";
  import TopBar from "./TopBar.svelte";
  import TrackRow from "./TrackRow.svelte";
  import AgentPanel from "./AgentPanel.svelte";
  import PracticeView from "./PracticeView.svelte";
  import PracticeLanes from "./PracticeLanes.svelte";
  import type { PracticeMark, PracticeView as Practice } from "./practice";
  import KeysPage from "./KeysPage.svelte";
  import ScalePicker from "./ScalePicker.svelte";
  import type { MappingSender } from "./keys";
  import { draftOnTape, type TakeView } from "./takes";
  import type { PathView } from "./path";
  import { splitMessage, type SketchSender, type SketchSound, type SketchView } from "./sketch";
  import SketchMix from "./SketchMix.svelte";
  import SketchPage from "./SketchPage.svelte";
  import SketchSounds from "./SketchSounds.svelte";
  import Tips from "./Tips.svelte";

  interface Props {
    platform: Platform;
    layout: KeyLayout;
    // Whether the keyboard lights the keys the picked track's loop presses,
    // as Jello last kept it, and what the lane's Keys switch does.
    loopKeysShown: boolean;
    onLoopKeysChange: (shown: boolean) => void;
    // What the top bar's buttons and the lane's volume knobs do. `layer`
    // counts from 1, and `volume` is in percent.
    onRenderClick: () => void;
    onRecordClick: () => void;
    onExpressionChange: (key: string, held: boolean) => void;
    onTempoChange: (tempo: number) => void;
    onLayerBarsChange: (layer: number, bars: number) => void;
    onVolumeChange: (layer: number, volume: number) => void;
    // What the lane's play and pause buttons do, for a layer and for the
    // whole loop.
    onLayerPlayingChange: (layer: number, playing: boolean) => void;
    onLoopPlayingChange: (playing: boolean) => void;
    // What Compose's controls do. `place` is a chord's place in the song.
    onScalePick: (tonic: number, kind: string) => void;
    // What Play's scale picker does, and what opening another tab does: Play
    // has keys of its own, and the other tabs play the song's.
    onPlayScalePick: (tonic: number, kind: string) => void;
    onTabChange: (tab: Tab) => void;
    mappingSender: MappingSender;
    onChordClick: (place: number) => void;
    onPlayClick: () => void;
    onComposeEdit: (action: string, place: number) => void;
    // One change to the song's sections (docs/design.md#tracks-and-sections).
    onSectionEdit: (edit: SectionEdit) => void;
    // What the sound panel, the Mix panel and the Songs panel send to Rust.
    soundSender: SoundSender;
    mixSender: MixSender;
    songSender: SongSender;
    // The agent's Undo may have changed the song: ask Rust for it again.
    onSongChanged: () => void;
    // What the Sketch tab sends to Rust.
    sketchSender: SketchSender;
  }

  let {
    platform,
    layout,
    loopKeysShown,
    onLoopKeysChange,
    onRenderClick,
    onRecordClick,
    onExpressionChange,
    onTempoChange,
    onLayerBarsChange,
    onVolumeChange,
    onLayerPlayingChange,
    onLoopPlayingChange,
    onScalePick,
    onPlayScalePick,
    onTabChange,
    mappingSender,
    onChordClick,
    onPlayClick,
    onComposeEdit,
    onSectionEdit,
    soundSender,
    mixSender,
    songSender,
    onSongChanged,
    sketchSender,
  }: Props = $props();

  // The modifier that picks tracks and saves sections, as the keys say it.
  let modifierName = $derived(platform === "mac" ? "Left ⌘" : "Left Alt");
  // What the key that saves and adds is called: Return on a Mac.
  let returnName = $derived(platform === "mac" ? "Return" : "Enter");

  // How long the page takes to power on, in milliseconds, and how it moves:
  // slow, then fast, then slow.
  const POWER_ON_TIME = 520;
  const POWER_ON_EASING = "cubic-bezier(0.65, 0, 0.35, 1)";
  // How long a message stays up once it is typed out, and how long each
  // letter takes to type, in milliseconds.
  const STATUS_TIME = 4000;
  const LETTER_TIME = 16;
  // How far under the keyboard's panel the looper's lane sits, in pixels.
  const LANE_GAP = 10;

  // The notes the held keys started, chords included, lowest first, each
  // once.
  function heldNotes(started: Map<string, number[]>): number[] {
    const notes: number[] = [];
    for (const keyNotes of started.values()) {
      for (const note of keyNotes) {
        if (!notes.includes(note)) {
          notes.push(note);
        }
      }
    }
    notes.sort((low, high) => low - high);
    return notes;
  }

  // The keys held down right now, by place, like "KeyQ".
  const held = new SvelteSet<string>();
  // The keys the agent holds while it plays a phrase.
  const agentHeld = new SvelteSet<string>();
  // The keys a keys card marks, each with its label, until the player next
  // writes to the agent.
  const agentMarks = new SvelteMap<string, string>();
  // The keys practice marks while a try plays.
  const practiceMarks = new SvelteMap<string, PracticeMark>();
  // The song's learning path, or null until Rust has said. With Learn on,
  // the tape shows its stages.
  let path: PathView | null = $state(null);
  // The practice the Tutor set, shown on the Play tab, or null.
  let practice: Practice | null = $state(null);
  // Each held key that plays notes, with the notes it started.
  const started = new SvelteMap<string, number[]>();
  // The sound, the tempo and the looper, or null until Rust has said. and
  // when it said, by performance.now().
  let sound: SoundView | null = $state(null);
  let soundAt = $state(0);
  // The kind new notes' first oscillator plays, shown in the Sound button.
  // F12 steps it.
  // What the Sound button says: the kind oscillator 1 plays, or on a drums
  // track its kit, since its letters hit that kit.
  let wave = $derived.by(() => {
    if (sound === null) {
      return "";
    }
    const picked = sound.tracks[sound.picked_track - 1];
    if (picked !== undefined && picked.drums) {
      return sound.drums.kit.name ?? "no kit";
    }
    return sound.oscillators[0].kind;
  });

  // The page's clock, by performance.now(). It ticks every frame while the
  // looper is busy or Compose's song plays (see clockMoving), so the
  // looper's lights, bar and playhead, and the chord keys the song lights,
  // move smoothly between Rust's answers, which come every 50 ms.
  let clock = $state(performance.now());
  let looperBusy = $derived.by(() => {
    if (sound === null) {
      return false;
    }
    return sound.looper.busy;
  });

  // How many beats into the count-in, the recording or the repeat playing
  // now the looper is, counted on from Rust's last answer to this frame.
  let looperBeats = $derived.by(() => {
    if (sound === null) {
      return 0;
    }
    const msSince = Math.max(0, clock - soundAt);
    return beatsNow(sound, msSince);
  });

  // Whether the keyboard lights the keys the picked track's loop presses.
  // It starts as Jello last kept it; the lane's Keys switch flips it.
  // svelte-ignore state_referenced_locally
  let showLoopKeys = $state(loopKeysShown);

  // Whether the looper's lane is drawn for `view`.
  function lanePlaced(view: SoundView): boolean {
    if (view.sections_playing) {
      return true;
    }
    return view.looper.state !== "idle";
  }

  function switchLoopKeys() {
    showLoopKeys = !showLoopKeys;
    onLoopKeysChange(showLoopKeys);
  }

  // Each set of notes a key plays now, with its key.
  let keysNow = $derived.by(() => {
    if (sound === null) {
      return new Map<string, string>();
    }
    let padNames: string[] = [];
    for (const pad of sound.drums.pads) {
      padNames.push(pad.name);
    }
    return keysByNotes(layout, padNames);
  });

  // Each layer's presses with the key that plays each one now. Rust sends
  // the picked track's layers, so these are its presses.
  let loopPresses = $derived.by(() => {
    if (sound === null) {
      return [];
    }
    return layerPresses(sound.looper.layers, keysNow);
  });

  // The keys the picked track presses this frame, in the loop or in the
  // song's sections as they play, none while they are hidden.
  let loopPressed = $derived.by(() => {
    if (!showLoopKeys) {
      return new Set<string>();
    }
    if (sound === null) {
      return new Set<string>();
    }
    const pressed = keysPressedNow(sound.looper, loopPresses, looperBeats);
    for (const key of keysOfPresses(sound.song_presses, keysNow)) {
      pressed.add(key);
    }
    return pressed;
  });

  // Where the looper's lane sits, just under the keyboard's panel and only
  // as wide as the keys, or null until measured.
  let lanePlace: { left: number; top: number; width: number } | null =
    $state(null);

  function placeLane() {
    const page = root.getBoundingClientRect();
    const panelBox = panel.getBoundingClientRect();
    const keys = panel.querySelector<HTMLElement>(".keyboard");
    if (keys === null) {
      return;
    }
    const keysBox = keys.getBoundingClientRect();
    lanePlace = {
      left: keysBox.left - page.left,
      top: panelBox.bottom - page.top + LANE_GAP,
      width: keysBox.width,
    };
  }

  // The readout shows the notes held at the last press. While other keys are
  // still held, a let-go note stays there, dimmed, until the next press.
  // Once every key is up, the notes played last fade out together, slowly,
  // so a chord let go can still be read.
  let readoutNotes: number[] = $state([]);
  let notesHeldNow = $derived(heldNotes(started));
  let idle = $derived(notesHeldNow.length === 0);

  // The tab open now.
  let tab: Tab = $state("play");

  // Sketch (docs/design.md#sketch): every sound, or null until Rust has
  // said, the flavors on the picked track, the story as typed or spoken,
  // and the part Play opened last, from 1.
  let sketchSounds: SketchSound[] | null = $state(null);
  let sketchView: SketchView | null = $state(null);
  let story = $state("");
  let openedPart: number | null = $state(null);
  // True from Open in Compose until the new song is open.
  let leavingSketch = $state(false);

  // The picked track's name, which lights its sound in the left column.
  let pickedTrackName = $derived.by(() => {
    if (sound === null) {
      return "";
    }
    // Rust counts the picked track from 1.
    const track = sound.tracks[sound.picked_track - 1];
    if (track === undefined) {
      return "";
    }
    return track.name;
  });

  // The part Play opened, while the loop plays.
  let playingPart = $derived.by(() => {
    if (sound === null || openedPart === null) {
      return null;
    }
    if (sound.looper.state === "looping" || sound.looper.state === "layering") {
      return openedPart;
    }
    return null;
  });

  // True while the agent works, so Split into parts waits for it.
  let agentBusy = $derived.by(() => {
    if (agentPanel === undefined) {
      return false;
    }
    return agentPanel.isWorking();
  });
  // Whether the agent's panel is open, and the panel, for Stop.
  let agentOpen = $state(false);
  let agentPanel: AgentPanel | undefined = $state();
  // The take open now, from the rail, or null.
  let take: TakeView | null = $state(null);
  // What Compose shows, or null until Rust has said, and when it said, by
  // performance.now().
  let compose: ComposeView | null = $state(null);
  // The song's sections, or null until Rust has said.
  let sections: SectionsView | null = $state(null);
  // Compose's tape, so Esc can close its topic map. Svelte sets it to null
  // when another tab takes Compose's place.
  let tape: ComposeTape | null | undefined = $state();
  // The place in the sections' order picked on the tape, from 1, or null.
  // Its section's details show in the left rail.
  let pickedSection: number | null = $state(null);
  // Whether there is a loop, for sections to play their layers from.
  let loopExists = $derived.by(() => {
    if (sound === null) {
      return false;
    }
    return hasLoop(sound.looper);
  });
  // Whether the loop plays a layer that can be saved as a section.
  let canSave = $derived.by(() => {
    if (sound === null) {
      return false;
    }
    return canSaveLoop(sound.looper);
  });
  // The section shown in the left rail, from 1: only in Compose.
  let openSection: number | null = $derived.by(() => {
    if (tab !== "compose" || sections === null || pickedSection === null) {
      return null;
    }
    const number = sections.order[pickedSection - 1];
    if (number === undefined) {
      return null;
    }
    return number;
  });
  let composeAt = $state(0);
  // The chord key pressed last, by place, like "KeyX".
  let tried: string | null = $state(null);
  // Whether the sound panel is open. It opens over Compose's tape.
  let soundPanelOpen = $state(false);
  // Whether the Mix panel is open, in the same place (docs/design.md#mix),
  // and the mix as Rust answered last.
  let mixPanelOpen = $state(false);
  let mix: MixView | null = $state(null);
  // While the Sound or Mix panel is open, the track row and the transport
  // step aside so the panel has room for its pages on a laptop screen.
  let panelTakesControls = $derived(soundPanelOpen || mixPanelOpen);
  // The sound or Mix panel's value picked for the arrow keys, if any.
  let picked: Picked | null = $state(null);
  let soundModifierHeld = $state(false);

  // The drum mode key's name as printed, for the top bar's DRUMS.
  let drumModeKeyName = $derived.by(() => {
    if (platform === "mac") {
      return "Right ⌥";
    }
    return "Caps Lock";
  });

  // The songs and the one open, or null until Rust has said, and whether
  // the Songs panel is open. It opens in the tape's place in every tab, and
  // the sound panel closes for it.
  let songs: SongsView | null = $state(null);
  let songsOpen = $state(false);

  // Whether Play's scale picker is open again, after a scale was picked, and
  // whether the mapping page is open. The page takes the whole left side, the
  // keyboard and all (docs/adr/0047-song-key-mappings.md).
  let playPickerOpen = $state(false);
  let keysPageOpen = $state(false);
  let keysPage: KeysPage | undefined = $state();

  let playPickerShown = $derived.by(() => {
    if (tab !== "play" || practice !== null) {
      return false;
    }
    if (layout.play_scale === null) {
      return true;
    }
    return playPickerOpen;
  });

  // The scale the Keys button shows: Play's own, or the song's.
  let keysValue = $derived.by(() => {
    if (tab === "play") {
      return layout.play_scale ?? "no scale";
    }
    return compose?.scale?.name ?? "no scale";
  });

  function clickKeysButton() {
    if (tab === "play") {
      playPickerOpen = !playPickerOpen;
      if (playPickerOpen) {
        // The picker shows in the room the panels take.
        soundPanelOpen = false;
        mixPanelOpen = false;
        songsOpen = false;
      }
      return;
    }
    keysPageOpen = !keysPageOpen;
    soundPanelOpen = false;
    mixPanelOpen = false;
    songsOpen = false;
    letGo();
    tick().then(placeLane);
  }

  function closeKeysPage() {
    keysPageOpen = false;
    tick().then(placeLane);
  }

  // Whether the mapping page takes the keys, so they edit instead of playing.
  export function keysPageWants(): boolean {
    return keysPageOpen;
  }

  export function keysPageKey(code: string) {
    keysPage?.keyPressed(code);
  }

  // The keys the loop's next presses need (src-tauri/src/keys_tool.rs).
  const comingMarks = new SvelteMap<string, PracticeMark>();

  export function showComing(marks: PracticeMark[]) {
    comingMarks.clear();
    for (const mark of marks) {
      comingMarks.set(mark.key, mark);
    }
  }

  // Practice's marks come first. Compose shows what the loop plays next.
  let keyMarks = $derived.by(() => {
    if (practiceMarks.size > 0 || tab !== "compose") {
      return practiceMarks;
    }
    return comingMarks;
  });

  let songName = $derived.by(() => {
    if (songs === null) {
      return "";
    }
    return songs.open;
  });

  function switchSongsPanel() {
    songsOpen = !songsOpen;
    if (songsOpen) {
      soundPanelOpen = false;
      mixPanelOpen = false;
      playPickerOpen = false;
    }
    letGo();
  }

  function switchSoundPanel() {
    soundPanelOpen = !soundPanelOpen;
    if (soundPanelOpen) {
      songsOpen = false;
      mixPanelOpen = false;
      playPickerOpen = false;
    }
    letGo();
  }

  function switchMixPanel() {
    mixPanelOpen = !mixPanelOpen;
    if (mixPanelOpen) {
      songsOpen = false;
      soundPanelOpen = false;
      playPickerOpen = false;
    }
    letGo();
  }

  function pick(newPicked: Picked) {
    picked = newPicked;
  }

  function letGo() {
    picked = null;
  }

  // Whether Compose's song is playing.
  let songPlaying = $derived.by(() => {
    if (compose === null) {
      return false;
    }
    return compose.playing !== null;
  });

  let clockMoving = $derived.by(() => {
    if (looperBusy) {
      return true;
    }
    return songPlaying;
  });

  $effect(() => {
    if (!clockMoving) {
      return;
    }
    let frame = 0;
    function nextFrame() {
      clock = performance.now();
      frame = requestAnimationFrame(nextFrame);
    }
    frame = requestAnimationFrame(nextFrame);
    return () => {
      cancelAnimationFrame(frame);
    };
  });

  // While Compose's song plays, the chord keys it lights: the one for the
  // chord playing, and the one for the chord after it, filling up as it
  // comes. Null while it isn't playing.
  let songKeys: SongKeys | null = $derived.by(() => {
    if (tab !== "compose") {
      return null;
    }
    if (compose === null) {
      return null;
    }
    const sinceAnswer = Math.max(0, clock - composeAt);
    return songKeysOf(compose, sinceAnswer);
  });

  // Compose outlines the chord keys by how well they fit the song's key.
  let keyboardGuide = $derived.by(() => {
    const none: Record<string, ChordGuide> = {};
    if (tab !== "compose") {
      return none;
    }
    if (compose === null) {
      return none;
    }
    return compose.guide;
  });

  // Compose dims the melody keys whose notes are outside the song's key.
  let melodyGuide = $derived.by(() => {
    const none: Record<string, Fit> = {};
    if (tab !== "compose") {
      return none;
    }
    if (compose === null) {
      return none;
    }
    return compose.melody;
  });

  // The notes of the chord keys held now, as pitches from 0 (C) to 11 (B),
  // each once. In Compose, once a key is picked, the melody keys that play
  // them fill with their color.
  let chordNotes = $derived.by(() => {
    const pitches: number[] = [];
    if (tab !== "compose") {
      return pitches;
    }
    if (compose === null) {
      return pitches;
    }
    if (compose.key === null) {
      return pitches;
    }
    for (const code of held) {
      if (layout.chords[code] === undefined) {
        continue;
      }
      for (const note of notesOf(code, layout)) {
        const pitch = note % 12;
        if (!pitches.includes(pitch)) {
          pitches.push(pitch);
        }
      }
    }
    return pitches;
  });

  // In Compose, Return adds the chord played last to the song and Delete
  // takes the last one off. main.ts sends them to Rust.
  let keyboardActions = $derived.by(() => {
    const actions: Record<string, string> = {};
    if (tab === "compose") {
      actions.Enter = "add";
      actions.Backspace = "undo";
    }
    return actions;
  });

  function openTab(newTab: Tab) {
    tab = newTab;
    // Another tab shows its own screen, so the Songs panel closes.
    songsOpen = false;
    playPickerOpen = false;
    keysPageOpen = false;
    // Sketch has no Sound or Mix button: its columns take their place.
    if (newTab === "sketch") {
      soundPanelOpen = false;
      mixPanelOpen = false;
      pickedSection = null;
      listSketchSounds();
    }
    onTabChange(newTab);
    // The sound panel is Compose's, so what it picked is let go.
    letGo();
    // A tab's screen can move the keyboard, so the lane follows it once
    // the page is drawn.
    tick().then(placeLane);
  }

  // Sketch's sounds are listed again each time it opens: presets may have
  // been saved and kits downloaded since.
  async function listSketchSounds() {
    sketchSounds = await sketchSender.listSounds();
  }

  // Split into parts sends the story to the agent, whose rail opens.
  function splitIntoParts() {
    if (agentPanel === undefined) {
      return;
    }
    agentOpen = true;
    agentPanel.sendMessage(splitMessage(story));
  }

  function playPart(section: number) {
    openedPart = section;
    onSectionEdit({ action: "open", section });
  }

  function stopPart() {
    onLoopPlayingChange(false);
  }

  // Removing a part numbers the ones after it again, so the part opened
  // last is forgotten.
  function editPart(edit: SectionEdit) {
    if (edit.action === "remove") {
      openedPart = null;
    }
    onSectionEdit(edit);
  }

  // A flavor switched on or off is heard at once: the picked sound plays
  // its phrase again, if it is one the left column lists.
  function switchFlavor(word: string, on: boolean) {
    sketchSender.setFlavor(word, on);
    if (sketchSounds === null) {
      return;
    }
    for (const listed of sketchSounds) {
      if (listed.name === pickedTrackName) {
        sketchSender.pickSound(listed.name);
        return;
      }
    }
  }

  let sketchIsEmpty = $derived(isSketchEmpty(sketchView));

  // Until Rust has said, the sketch counts as empty.
  function isSketchEmpty(view: SketchView | null): boolean {
    if (view === null) {
      return true;
    }
    return view.empty;
  }

  // Open in Compose: the sketch becomes a new song, open in Compose, and
  // the next sketch starts empty.
  async function openInCompose() {
    if (leavingSketch) {
      return;
    }
    leavingSketch = true;
    const name = await sketchSender.toSong();
    leavingSketch = false;
    if (name === null) {
      return;
    }
    story = "";
    openedPart = null;
    openTab("compose");
  }

  // The agent moved the player to another page.
  export function openAgentTab(newTab: Tab) {
    if (newTab !== tab) {
      openTab(newTab);
    }
  }

  // The agent switched the loop's keys, and kept it already.
  export function lightLoopKeys(shown: boolean) {
    showLoopKeys = shown;
  }

  export function showSketch(view: SketchView) {
    sketchView = view;
  }

  // Sketch could not open: the page goes back to Play, where the song is.
  export function leaveSketch() {
    if (tab === "sketch") {
      openTab("play");
    }
  }

  // What guidance says about the chord tried last.
  let triedGuide = $derived.by(() => {
    if (tried === null) {
      return null;
    }
    const keyGuide = keyboardGuide[tried];
    if (keyGuide === undefined) {
      return null;
    }
    return keyGuide;
  });

  function isLetGo(note: number): boolean {
    if (idle) {
      return false;
    }
    return !notesHeldNow.includes(note);
  }

  // Messages are typed out in the top bar, one letter at a time.
  let messageText = $state("");
  let messageShown = $state(false);
  let typingTimer = 0;
  let messageTimer = 0;

  let root: HTMLElement;
  let scanLine: HTMLElement;
  let panel: HTMLElement;

  onMount(() => {
    const resizeWatcher = new ResizeObserver(() => {
      placeLane();
    });
    resizeWatcher.observe(root);
    resizeWatcher.observe(panel);
    placeLane();
    powerOn();
    return () => {
      resizeWatcher.disconnect();
      window.clearInterval(typingTimer);
      window.clearTimeout(messageTimer);
    };
  });

  function powerOn() {
    // The page powers on from the top down...
    root.animate(
      [{ clipPath: "inset(0 0 100% 0)" }, { clipPath: "inset(0 0 0% 0)" }],
      {
        duration: POWER_ON_TIME,
        easing: POWER_ON_EASING,
      },
    );

    // ...behind a line of light that sweeps down along its edge, then
    // goes out.
    const bottom = `translateY(${root.clientHeight}px)`;
    scanLine.animate(
      [
        { transform: "translateY(0px)", opacity: 1 },
        { transform: bottom, opacity: 1 },
      ],
      { duration: POWER_ON_TIME, easing: POWER_ON_EASING },
    );
    scanLine.animate(
      [
        { transform: bottom, opacity: 1 },
        { transform: bottom, opacity: 0 },
      ],
      { duration: 220, delay: POWER_ON_TIME, easing: "ease-out" },
    );

    // Then each key flashes once, from left to right, like gear testing
    // its lights as it starts up.
    const keyElements = Array.from(root.querySelectorAll<HTMLElement>(".key"));
    for (const keyElement of keyElements) {
      keyElement.animate(
        [
          {
            offset: 0,
            backgroundColor: `rgba(${NOTE_COLORS.C.accent}, 0.28)`,
            borderColor: `rgba(${NOTE_COLORS.C.accent}, 0.9)`,
            boxShadow: `0 0 14px rgba(${NOTE_COLORS.C.accent}, 0.4)`,
          },
        ],
        {
          duration: 600,
          delay: 380 + keyElement.offsetLeft * 0.45,
          easing: "ease-out",
        },
      );
    }
  }

  // How ui/main.ts drives the page. `code` is a key's place, like "KeyQ".

  export function showSoundModifier(held: boolean) {
    soundModifierHeld = held;
  }

  export function showLayout(next: KeyLayout) {
    layout = next;
  }

  // Escape: stops the agent while it works, then closes Sound or Songs,
  // then the agent's panel. Only once none is left does it reach the looper.
  export function closePanel(): boolean {
    if (agentPanel !== undefined && agentPanel.isWorking()) {
      agentPanel.stop();
      return true;
    }
    if (practice !== null && practice.running === true) {
      invoke("stop_practice");
      return true;
    }
    if (keysPageOpen) {
      closeKeysPage();
      return true;
    }
    if (tape !== undefined && tape !== null && tape.closeMap()) {
      return true;
    }
    if (soundPanelOpen || mixPanelOpen || songsOpen) {
      soundPanelOpen = false;
      mixPanelOpen = false;
      songsOpen = false;
      letGo();
      return true;
    }
    // Play's scale picker, opened with the Keys button.
    if (tab === "play" && playPickerOpen) {
      playPickerOpen = false;
      return true;
    }
    if (tab === "compose" && isSongPractice(practice)) {
      invoke("close_practice");
      return true;
    }
    if (agentOpen) {
      agentOpen = false;
      return true;
    }
    if (openSection !== null) {
      pickedSection = null;
      return true;
    }
    return false;
  }

  // What is open, in words for the agent: the tab, a panel, the picked
  // track and the section playing.
  let place = $derived.by(() => {
    const parts = [`${tabName(tab)} tab`];
    if (soundPanelOpen) {
      parts.push("Sound panel");
    } else if (mixPanelOpen) {
      parts.push("Mix panel");
    } else if (songsOpen) {
      parts.push("Songs panel");
    }
    if (sound !== null) {
      const track = sound.tracks[sound.picked_track];
      if (track !== undefined) {
        parts.push(`track ${sound.picked_track + 1} (${track.name})`);
      }
    }
    if (sections !== null && sections.playing !== null) {
      const number = sections.order[sections.playing];
      const section = sections.sections[number];
      if (section !== undefined) {
        parts.push(`section ${section.name} playing`);
      }
    }
    return parts.join(", ");
  });

  function tabName(name: Tab): string {
    if (name === "compose") {
      return "Compose";
    }
    if (name === "sketch") {
      return "Sketch";
    }
    return "Play";
  }

  // Right Command tapped flips the open take; Return keeps it and Esc
  // drops it. Each says whether there was one.
  export function flipTake(): boolean {
    if (agentPanel === undefined) {
      return false;
    }
    return agentPanel.flipOpenTake();
  }

  export function keepTake(): boolean {
    if (agentPanel === undefined) {
      return false;
    }
    return agentPanel.keepOpenTake();
  }

  // Another song opened, which keeps a take on the song left.
  export function songOpened() {
    if (agentPanel === undefined) {
      return;
    }
    agentPanel.songOpened();
  }

  export function dropTake(): boolean {
    if (agentPanel === undefined) {
      return false;
    }
    return agentPanel.dropOpenTake();
  }

  // A pause in playing: the rail's jam card shows what was worth keeping.
  export function jamPaused() {
    if (agentPanel === undefined) {
      return;
    }
    agentPanel.jamPaused();
  }

  // Right Command held talks into the rail, which opens for it.
  export function talkStarts() {
    if (agentPanel === undefined) {
      return;
    }
    agentOpen = true;
    agentPanel.talkStarts();
  }

  export function talkEnds() {
    if (agentPanel === undefined) {
      return;
    }
    agentPanel.talkEnds();
  }

  // The agent pressed or let go of `code`, playing a phrase. Its key lights
  // as the agent's, and its notes show in Play's readout.
  export function showAgentKey(code: string, down: boolean) {
    const place = `agent ${code}`;
    if (!down) {
      agentHeld.delete(code);
      started.delete(place);
      return;
    }
    agentHeld.add(code);
    const notes = notesOf(code, layout);
    if (notes.length > 0) {
      started.set(place, notes);
      readoutNotes = heldNotes(started);
    }
  }

  // The agent marked `keys` on the keyboard, with a keys card.
  export function showAgentMarks(keys: { key: string; label: string }[]) {
    agentMarks.clear();
    for (const mark of keys) {
      agentMarks.set(mark.key, mark.label);
    }
  }

  function clearAgentMarks() {
    agentMarks.clear();
  }

  // A piece was set, or practice changed. A new piece opens the Play tab,
  // where practice shows, or Compose for a section of the song.
  export function showPractice(view: Practice) {
    const isNew = view.set && (practice === null || !practice.set);
    if (view.set) {
      practice = view;
    } else {
      practice = null;
      practiceMarks.clear();
    }
    if (!isNew) {
      return;
    }
    // A section of the player's own song is practiced in the tape's place.
    if (isSongPractice(view)) {
      if (tab !== "compose") {
        openTab("compose");
      }
      return;
    }
    if (tab !== "play") {
      openTab("play");
    }
  }

  function isSongPractice(view: Practice | null): view is Practice {
    if (view === null || !view.set) {
      return false;
    }
    return view.piece?.song !== undefined && view.piece?.song !== null;
  }

  export function showPracticeMarks(marks: PracticeMark[]) {
    practiceMarks.clear();
    for (const mark of marks) {
      practiceMarks.set(mark.key, mark);
    }
  }

  // A try ended. With coaching on, the agent hears about it by itself.
  function onPracticeTry(number: number, coach: boolean) {
    if (!coach || agentPanel === undefined) {
      return;
    }
    agentOpen = true;
    agentPanel.coach(number);
  }

  export function keyDown(code: string) {
    held.add(code);
    const notes = notesOf(code, layout);
    if (layout.chords[code] !== undefined) {
      tried = code;
    }
    // A press shows the notes held now, lit, at once.
    if (notes.length > 0) {
      started.set(code, notes);
      readoutNotes = heldNotes(started);
    }
  }

  export function keyUp(code: string) {
    held.delete(code);
    started.delete(code);
  }

  // Every key came up at once: Cmd was pressed, or the window lost focus.
  export function releaseAll() {
    held.clear();
    started.clear();
  }

  // An arrow key went down: it steps the value picked in the sound panel,
  // if any. `steps` is 1 or -1 for right and left, 10 or -10 for up and
  // down.
  export function stepPicked(steps: number) {
    if (picked === null) {
      return;
    }
    picked.step(steps);
  }

  // Whether Compose is open, so main.ts knows what Return and Delete do.
  export function wantsPerformance(): boolean {
    if (tab === "compose") {
      return true;
    }
    return agentOpen;
  }

  export function isComposing(): boolean {
    return tab === "compose";
  }

  export function showCompose(view: ComposeView) {
    compose = view;
    composeAt = performance.now();
  }

  export function showSections(view: SectionsView) {
    sections = view;
  }

  export function showPath(view: PathView) {
    path = view;
  }

  // The Learn switch in the agent's panel.
  async function switchLearn(on: boolean) {
    try {
      path = await invoke<PathView>("set_learn", { on });
    } catch (error) {
      showStatus(`Could not switch Learn: ${error}`);
    }
  }

  export function showSongs(view: SongsView) {
    songs = view;
  }

  export function showMix(view: MixView) {
    mix = view;
  }

  export function showSound(view: SoundView) {
    sound = view;
    soundAt = performance.now();
  }

  // A message for the player, like where a file was saved.
  export function showStatus(message: string) {
    window.clearInterval(typingTimer);
    window.clearTimeout(messageTimer);
    messageText = "";
    messageShown = true;

    let typed = 0;
    typingTimer = window.setInterval(() => {
      typed += 1;
      messageText = message.slice(0, typed);
      if (typed < message.length) {
        return;
      }
      window.clearInterval(typingTimer);
      messageTimer = window.setTimeout(() => {
        messageShown = false;
      }, STATUS_TIME);
    }, LETTER_TIME);
  }
</script>

<div
  class="screen stage"
  class:is-playing={!idle}
  bind:this={root}
>
  <!-- The line of light that sweeps down as the page powers on. -->
  <div class="stage-scan-line" bind:this={scanLine}></div>
  <Tips />

  <!-- The Keys, Sound and Mix buttons, or Open in Compose while Sketch is
       open. -->
  {#snippet endButtons()}
    {#if tab === "sketch"}
      <button
        type="button"
        class="action top-button is-open"
        disabled={leavingSketch || sketchIsEmpty}
        aria-label="Open in Compose"
        data-tip="Open in Compose"
        onclick={(event) => clickThenLetGo(event, openInCompose)}
      >
        <Icon name="open" size="18px" />
      </button>
    {:else}
      <button
        type="button"
        class="action top-button"
        class:is-open={keysPageOpen || playPickerOpen}
        aria-label="Keys"
        data-tip={`Keys: ${keysValue}`}
        onclick={(event) => clickThenLetGo(event, clickKeysButton)}
      >
        <Icon name="keys" size="18px" />
      </button>
      <button
        type="button"
        class="action top-button"
        class:is-open={soundPanelOpen}
        aria-label="Sound"
        data-tip={`Sound: ${wave}`}
        onclick={(event) => clickThenLetGo(event, switchSoundPanel)}
      >
        <Icon name="sound" size="18px" />
      </button>
      <button
        type="button"
        class="action top-button"
        class:is-open={mixPanelOpen}
        aria-label="Mix"
        data-tip="Mix"
        onclick={(event) => clickThenLetGo(event, switchMixPanel)}
      >
        <Icon name="mix" size="18px" />
      </button>
    {/if}
  {/snippet}

  <TopBar
    {tab}
    {songName}
    {songsOpen}
    onSongClick={switchSongsPanel}
    onTabClick={openTab}
    {onRenderClick}
    message={messageText}
    {messageShown}
    {endButtons}
    {agentOpen}
    onAgentClick={() => {
      agentOpen = !agentOpen;
    }}
    drumMode={layout.drum_mode}
    drumModeKey={drumModeKeyName}
  />

  <main
    class="screen-body"
    class:is-composing={tab === "compose"}
    class:is-sketching={tab === "sketch"}
    class:has-lane={sound !== null && lanePlaced(sound) && !keysPageOpen}
    class:has-agent={agentOpen}
    class:has-section={openSection !== null}
  >
    {#if sections !== null && openSection !== null}
      <SectionDetails
        {sections}
        number={openSection}
        {canSave}
        onEdit={onSectionEdit}
        onClose={() => (pickedSection = null)}
      />
    {/if}
    <!-- The Sketch tab's one column: the Mix on top, the sounds below,
         each moving on its own, so the stage keeps the rest of the row. -->
    {#if tab === "sketch"}
      <div class="sketch-side">
        {#if sound !== null}
          <SketchMix
            {sound}
            {mix}
            flavors={sketchView?.flavors ?? []}
            onPick={soundSender.pickTrack}
            onVolume={soundSender.setTrackVolume}
            onPan={(track, pan) => mixSender.setPan(`track ${track}`, pan)}
            onFlavor={switchFlavor}
          />
        {/if}
        <SketchSounds
          sounds={sketchSounds}
          pickedName={pickedTrackName}
          onPick={sketchSender.pickSound}
        />
      </div>
    {/if}
    <div class="screen-left">
      {#if keysPageOpen}
        <KeysPage
          bind:this={keysPage}
          {platform}
          {layout}
          send={mappingSender}
          onClose={closeKeysPage}
        />
      {/if}
      <div class="workspace" class:is-hidden={keysPageOpen}>
        {#if songsOpen}
          <SongsPanel
            {songs}
            keysAcross={keysAcross(platform)}
            send={songSender}
          />
        {:else if soundPanelOpen && sound !== null}
          <SoundPanel
            {sound}
            keysAcross={keysAcross(platform)}
            adjustModifier={platform === "mac" ? "Left ⌘" : "Left Alt"}
            {picked}
            onPick={pick}
            onLetGo={letGo}
            send={soundSender}
          />
        {:else if mixPanelOpen && sound !== null}
          <MixPanel
            {sound}
            {mix}
            keysAcross={keysAcross(platform)}
            adjustModifier={platform === "mac" ? "Left ⌘" : "Left Alt"}
            {picked}
            onPick={pick}
            onLetGo={letGo}
            send={mixSender}
            {soundSender}
          />
        {:else}
          {#if tab === "play" && practice !== null}
            <PracticeView view={practice} onTry={onPracticeTry} />
          {:else if playPickerShown}
            <div class="play-picker">
              <ScalePicker
                tonic={null}
                kind={null}
                onPick={(tonic, kind) => {
                  playPickerOpen = false;
                  onPlayScalePick(tonic, kind);
                }}
              />
            </div>
          {:else if tab === "sketch" && sound !== null}
            <SketchPage
              bind:story
              {agentBusy}
              onSplit={splitIntoParts}
              {sections}
              {loopExists}
              {playingPart}
              onPlay={playPart}
              onStop={stopPart}
              onEdit={editPart}
              scale={compose?.scale ?? null}
              {onScalePick}
              octave={layout.octave}
              octaveUpFits={layout.octave_up_fits}
              octaveDownFits={layout.octave_down_fits}
              onOctave={sketchSender.shiftOctave}
              tempo={sound.tempo}
              tempoHeld={sound.looper.busy}
              onTempo={onTempoChange}
              keysAcross={keysAcross(platform)}
            />
          {:else if tab === "play"}
            <!-- The held notes, in big glowing dots. -->
            <div class="stage-readout" class:is-idle={idle}>
              {#each readoutNotes as note (note)}
                <span
                  class="stage-note"
                  class:is-let-go={isLetGo(note)}
                  data-note={note}
                  style:--accent={colorForNote(note).accent}
                >
                  <span class="stage-note-pitch">{noteName(note).pitch}</span>
                  <span class="stage-note-octave">{noteName(note).octave}</span>
                </span>
              {/each}
            </div>
          {/if}

          <!-- Compose shows its tape where Play shows the notes held, with the
           sound panel over it while open. -->
          {#if tab === "compose" && isSongPractice(practice)}
            <div class="tape" style:--keys-across={keysAcross(platform)}>
              <PracticeLanes view={practice} onTry={onPracticeTry} />
            </div>
          {:else if tab === "compose"}
            <ComposeTape
              view={compose}
              answeredAt={composeAt}
              tried={triedGuide}
              keysAcross={keysAcross(platform)}
              {onScalePick}
              {onChordClick}
              {onPlayClick}
              onEdit={onComposeEdit}
              {sections}
              {loopExists}
              {canSave}
              {modifierName}
              {returnName}
              {onSectionEdit}
              bind:pickedSection
              {path}
              draft={draftOnTape(take)}
              bind:this={tape}
            />
          {/if}
        {/if}
      </div>

      <!-- The keyboard, with no box around it. -->
      <div class="stage-panel" class:is-hidden={keysPageOpen} bind:this={panel}>
        {#if sound !== null && !panelTakesControls && tab !== "sketch"}
          <!-- The track row and the transport, as wide as the keys. -->
          <div class="stage-controls" style:--keys-across={keysAcross(platform)}>
            <TrackRow
              {sound}
              pickModifier={modifierName}
              onPick={soundSender.pickTrack}
              onRename={soundSender.renameTrack}
              onVolume={soundSender.setTrackVolume}
              onRemove={soundSender.removeTrack}
            />
            <LoopTransport
              {sound}
              beats={looperBeats}
              {platform}
              onRecord={onRecordClick}
              onTempo={onTempoChange}
              onExpression={onExpressionChange}
              drumMode={layout.drum_mode}
            />
          </div>
        {/if}
        <Keyboard
          {platform}
          {layout}
          {agentHeld}
          {loopPressed}
          {agentMarks}
          practiceMarks={keyMarks}
          {held}
          {sound}
          {looperBeats}
          guide={keyboardGuide}
          liveGuide={tab === "compose" ? (compose?.live_guide ?? {}) : {}}
          compatible={tab === "compose" ? (compose?.compatible ?? {}) : {}}
          melodyNext={tab === "compose" ? (compose?.melody_next ?? {}) : {}}
          melody={melodyGuide}
          {chordNotes}
          song={songKeys}
          actions={keyboardActions}
          stepping={picked !== null && soundModifierHeld}
        />
      </div>
    </div>

    <AgentPanel
      bind:this={agentPanel}
      visible={agentOpen}
      {platform}
      {place}
      {onSongChanged}
      onTake={(next) => (take = next)}
      onSent={clearAgentMarks}
      learn={path === null ? null : path.learn}
      onLearn={switchLearn}
    />
  </main>

  <!-- The lane shows once the looper starts, and while the song's sections
       play, so its Keys switch is there: until then nothing is drawn under
       the keyboard. -->
  {#if sound !== null && lanePlaced(sound) && !keysPageOpen}
    {#if lanePlace !== null}
      <LooperLane
        {sound}
        beats={looperBeats}
        left={lanePlace.left}
        top={lanePlace.top}
        width={lanePlace.width}
        {showLoopKeys}
        onLoopKeysClick={switchLoopKeys}
        {onVolumeChange}
        {onLayerPlayingChange}
        {onLoopPlayingChange}
        {onLayerBarsChange}
      />
    {/if}
  {/if}
</div>
