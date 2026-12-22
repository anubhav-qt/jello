<!-- The rail: Jello AI, docked on the right in every tab
     (docs/design.md#ai-and-learning-rethought-2026-11-03). One agent with
     no jobs; each message says what is open. Each run draws its steps live
     as rows: thinking, every tool with what it changed, the text as it
     comes. What an answer changes is one take, shown as a chip under it:
     flip (right Command), Keep (Return), Drop (Esc), or drop one part.
     Stop, or Escape, ends a run. Before a model is signed in to, the rail
     shows where to sign in. Its buttons are icons that say what they do on
     hover (ui/tip.ts). -->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open as openPicker } from "@tauri-apps/plugin-dialog";
  import { onMount, tick } from "svelte";
  import RailPractice from "./RailPractice.svelte";
  import RailDrill from "./RailDrill.svelte";
  import RailPartner from "./RailPartner.svelte";
  import AgentCard from "./AgentCard.svelte";
  import AgentMemory from "./AgentMemory.svelte";
  import AgentOptions from "./AgentOptions.svelte";
  import Icon from "./Icon.svelte";
  import Markdown from "./Markdown.svelte";
  import { colorForNote } from "./note-colors";
  import {
    ATTACHABLE_ENDINGS,
    addToTurn,
    attachmentKindWord,
    cachedPercent,
    changedSomething,
    chatsByDay,
    canThink,
    chatsMatching,
    hostEndedWhy,
    newTurn,
    replayedTurn,
    shortThinkingWord,
    thinkingWord,
    thoughtSeconds,
    toolDetail,
    toolTitle,
    type AttachmentCard,
    type Card,
    type ChatView,
    type DrillView,
    type ToolStep,
    type HostEvent,
    type ModelView,
    type ProviderView,
    type SavedTurn,
    type Turn,
  } from "./agent";
  import { takeStateWord, takeTitle, type TakeView } from "./takes";
  import {
    measuredMoments,
    momentMs,
    momentSeconds,
    pickedMoments,
    type JamView,
    type MomentPick,
    type ShownMoment,
  } from "./jam";
  import type { Platform } from "./keyboard";

  interface Props {
    visible: boolean;
    // Mac or Windows: only a Mac has the talk key, right Command.
    platform: Platform;
    // What is open, in words the agent reads, like "Compose tab, Sound
    // panel on the Filter page".
    place: string;
    // The song may have changed, by a take: redraw the sound, Compose and
    // the songs.
    onSongChanged: () => void;
    // The open take changed, or there is none now.
    onTake: (take: TakeView | null) => void;
    // The player sent a message, so the agent's marks on the keys go.
    onSent: () => void;
    // Whether the song's Learn switch is on, or null until Rust has said,
    // and what flipping it does (docs/design.md#ai-and-learning-rethought-2026-11-03).
    learn: boolean | null;
    onLearn: (on: boolean) => void;
  }
  let { visible, platform, place, onSongChanged, onTake, onSent, learn, onLearn }: Props = $props();

  // What the message box and the take's flip button say about the talk key.
  // The keys that do what a button does, for its hover label.
  let talkKeys = $derived(platform === "mac" ? "Right ⌘" : "");
  let flipKeys = $derived(platform === "mac" ? "Right ⌘" : "Right Alt");
  let keepKeys = $derived(platform === "mac" ? "Return" : "Enter");

  interface Status {
    models: ModelView[];
    model: ModelView | null;
    // How hard the picked model thinks, or null with no model.
    thinking: string | null;
    providers: ProviderView[];
  }
  // What signing in to one provider asks and says, as it goes.
  interface SignIn {
    provider: string;
    prompt: {
      kind: string;
      message: string;
      placeholder: string;
      options: { id: string; label: string }[];
    } | null;
    info: { message: string; url: string; code: string } | null;
    failed: string | null;
  }

  // How many providers show before "More providers".
  const FIRST_PROVIDERS_SHOWN = 3;

  // The models and providers, or null until the host has said.
  let status: Status | null = $state(null);
  let turns: Turn[] = $state([]);
  let draft = $state("");
  // A problem not part of any run, like the host failing to start.
  let problem = $state("");
  let started = $state(false);
  let modelsOpen = $state(false);
  let signInOpen = $state(false);
  let allProviders = $state(false);
  let signIn: SignIn | null = $state(null);
  let signInAnswer = $state("");
  // The Chats page: open or not, the chats once the host has listed them,
  // the search, and the chat open now, if it is saved yet.
  let chatsOpen = $state(false);
  let chats: ChatView[] | null = $state(null);
  let chatSearch = $state("");
  let openChatPath: string | null = $state(null);
  // The Memory page: open or not.
  let memoryOpen = $state(false);
  // The thinking rows opened to their text, by turn and step.
  let openThoughts: string[] = $state([]);
  // The clock thinking rows count by, while a run goes.
  let now = $state(performance.now());
  let list: HTMLDivElement | undefined = $state();
  // The phrase jello_play is playing: when it started, by performance.now(),
  // and how long it lasts, so the newest lane card can follow it.
  let phrase: { startedAt: number; lengthMs: number } | null = $state(null);
  let phraseNow = $state(0);

  let working = $derived.by(() => {
    const turn = turns[turns.length - 1];
    if (turn === undefined) {
      return false;
    }
    return turn.running;
  });

  let needsSignIn = $derived.by(() => {
    if (status === null) {
      return false;
    }
    if (signInOpen) {
      return true;
    }
    return status.model === null;
  });

  let chatGroups = $derived.by(() => {
    if (chats === null) {
      return [];
    }
    return chatsByDay(chatsMatching(chats, chatSearch), Date.now());
  });

  let providersShown = $derived.by(() => {
    if (status === null) {
      return [];
    }
    if (allProviders) {
      return status.providers;
    }
    return status.providers.slice(0, FIRST_PROVIDERS_SHOWN);
  });

  // The panel opening the first time starts the agent host.
  $effect(() => {
    if (!visible || started) {
      return;
    }
    started = true;
    invoke("agent_status").catch((error) => {
      problem = String(error);
      started = false;
    });
  });

  $effect(() => {
    const unlistenHost = listen<HostEvent>("agent-host", (event) => {
      hear(event.payload);
    });
    const unlistenPhrase = listen<{ length_ms: number }>("agent-phrase", (event) => {
      phrase = { startedAt: performance.now(), lengthMs: event.payload.length_ms };
      phraseNow = phrase.startedAt;
    });
    const unlistenOption = listen<{ why: string }>("agent-option-failed", (event) => {
      problem = event.payload.why;
    });
    const unlistenDrill = listen<DrillView>("agent-drill", (event) => {
      askedDrill = event.payload;
    });
    const unlistenAsks = listen<{ number: number; question: string }>(
      "agent-asks",
      (event) => {
        const turn = turns[turns.length - 1];
        if (turn === undefined) {
          return;
        }
        turn.questions.push({ ...event.payload, answer: null });
        showLatest();
      },
    );
    return () => {
      unlistenHost.then((unlisten) => unlisten());
      unlistenAsks.then((unlisten) => unlisten());
      unlistenDrill.then((unlisten) => unlisten());
      unlistenPhrase.then((unlisten) => unlisten());
      unlistenOption.then((unlisten) => unlisten());
    };
  });

  // While a phrase plays, the newest lane card's playhead moves.
  $effect(() => {
    if (phrase === null) {
      return;
    }
    const playing = phrase;
    let frame = 0;
    const move = () => {
      phraseNow = performance.now();
      if (phraseNow - playing.startedAt > playing.lengthMs) {
        phrase = null;
        return;
      }
      frame = requestAnimationFrame(move);
    };
    frame = requestAnimationFrame(move);
    return () => cancelAnimationFrame(frame);
  });

  // The newest lane card, by turn and step, which the playhead follows.
  let liveLane = $derived.by(() => {
    const turnPlace = turns.length - 1;
    const turn = turns[turnPlace];
    if (turn === undefined) {
      return "";
    }
    for (let stepPlace = turn.steps.length - 1; stepPlace >= 0; stepPlace -= 1) {
      const step = turn.steps[stepPlace];
      if (step.kind === "tool" && step.card !== null && step.card.kind === "lane") {
        return `${turnPlace}-${stepPlace}`;
      }
    }
    return "";
  });

  // Where the playhead is on card `card` at `place`, in beats, or null when
  // it isn't the newest lane or nothing plays.
  function playheadOf(place: string, card: Card): number | null {
    if (phrase === null || place !== liveLane) {
      return null;
    }
    if (card.kind !== "lane") {
      return null;
    }
    const msPerBeat = 60000 / card.tempo;
    return (phraseNow - phrase.startedAt) / msPerBeat;
  }

  // While a run goes, thinking rows count the seconds.
  $effect(() => {
    if (!working) {
      return;
    }
    const timer = window.setInterval(() => {
      now = performance.now();
    }, 250);
    return () => window.clearInterval(timer);
  });

  function hear(event: HostEvent) {
    if (event.type === "status") {
      status = event as unknown as Status;
      problem = "";
      return;
    }
    if (event.type === "sign_in_prompt" || event.type === "sign_in_info") {
      hearSignIn(event);
      return;
    }
    if (event.type === "sign_in_done") {
      if (signIn === null) {
        return;
      }
      if (event.ok === true) {
        signIn = null;
        signInOpen = false;
      } else {
        signIn.failed = String(event.why);
        signIn.prompt = null;
      }
      return;
    }
    if (event.type === "new_chat") {
      turns = [];
      openChatPath = null;
      return;
    }
    if (event.type === "chat") {
      openChatPath = String(event.path);
      return;
    }
    if (event.type === "chats") {
      chats = event.chats as ChatView[];
      openChatPath = event.open as string | null;
      return;
    }
    if (event.type === "chat_opened") {
      hearChatOpened(event);
      return;
    }
    if (event.type === "log") {
      console.debug("agent host:", event.text);
      return;
    }
    if (event.type === "moments_picked") {
      hearMomentsPicked(event);
      return;
    }
    if (event.type === "not_added") {
      putBack(String(event.text));
      return;
    }
    const turn = turns[turns.length - 1];
    const inRun = turn !== undefined && turn.running;
    if (inRun) {
      addToTurn(turn, event, performance.now());
      showLatest();
      if (event.type === "run_end") {
        endTake(turn);
      }
      return;
    }
    if (event.type === "error") {
      problem = String(event.message);
    } else if (event.type === "host_ended") {
      problem = hostEndedWhy(event);
      status = null;
      started = false;
    }
  }

  async function hearChatOpened(event: HostEvent) {
    const saved = event.turns as SavedTurn[];
    turns = saved.map((turn) => replayedTurn(turn));
    openChatPath = String(event.path);
    openThoughts = [];
    chatsOpen = false;
    memoryOpen = false;
    problem = "";
    await tick();
    if (list !== undefined) {
      list.scrollTop = list.scrollHeight;
    }
  }

  function hearSignIn(event: HostEvent) {
    if (signIn === null) {
      return;
    }
    if (event.type === "sign_in_prompt") {
      signInAnswer = "";
      signIn.prompt = {
        kind: String(event.kind),
        message: String(event.message),
        placeholder: String(event.placeholder),
        options: event.options as { id: string; label: string }[],
      };
      return;
    }
    let url = "";
    if (typeof event.url === "string") {
      url = event.url;
    }
    let code = "";
    if (typeof event.code === "string") {
      code = event.code;
    }
    signIn.info = { message: String(event.message), url, code };
  }

  // Scrolls to the newest step, unless the player scrolled up to read.
  async function showLatest() {
    if (list === undefined) {
      return;
    }
    const nearEnd = list.scrollHeight - list.scrollTop - list.clientHeight < 80;
    await tick();
    if (nearEnd) {
      list.scrollTop = list.scrollHeight;
    }
  }

  // The files waiting to go with the next message, while they're read,
  // and whether files are being dragged over the window.
  let waiting: AttachmentCard[] = $state([]);
  let attaching = $state(false);
  // The window that picks files is open.
  let pickingFiles = $state(false);
  let dropping = $state(false);

  async function attach(paths: string[]) {
    if (paths.length === 0) {
      return;
    }
    attaching = true;
    try {
      waiting = await invoke<AttachmentCard[]>("agent_attach", { paths });
      problem = "";
    } catch (error) {
      problem = String(error);
    }
    attaching = false;
  }

  // The paperclip: the player picks files.
  async function pickFiles() {
    // A quick second click waits, so only one file window opens.
    if (pickingFiles) {
      return;
    }
    pickingFiles = true;
    try {
      const picked = await openPicker({
        multiple: true,
        directory: false,
        filters: [{ name: "Pictures, PDFs, videos, sound and text", extensions: ATTACHABLE_ENDINGS }],
      });
      if (Array.isArray(picked)) {
        await attach(picked);
      } else if (picked !== null) {
        await attach([picked]);
      }
    } catch (error) {
      problem = String(error);
    }
    pickingFiles = false;
  }

  async function unattach(card: AttachmentCard) {
    // Removing the hummed tune from the files ends the hum too.
    if (humRead !== null && humRead.card.id === card.id) {
      humRead = null;
      humStep = "off";
    }
    try {
      waiting = await invoke<AttachmentCard[]>("agent_unattach", { id: card.id });
    } catch (error) {
      problem = String(error);
    }
  }

  // Files dropped on the window while the panel shows go with the next
  // message.
  onMount(() => {
    const stop = getCurrentWebview().onDragDropEvent((event) => {
      if (!visible) {
        dropping = false;
        return;
      }
      const kind = event.payload.type;
      if (kind === "enter" || kind === "over") {
        dropping = true;
        return;
      }
      dropping = false;
      if (kind === "drop") {
        attach(event.payload.paths);
      }
    });
    return () => {
      stop.then((unlisten) => unlisten());
    };
  });

  // How the player asks (docs/design.md#the-input-box): typing, speaking
  // or humming, one tab each at the top of the input box.
  type Mode = "type" | "speak" | "hum";
  let mode: Mode = $state("type");
  let field: HTMLTextAreaElement | undefined = $state();

  // Dictation (docs/design.md#voice): the player speaks, and the words heard
  // so far fill the message after what was typed before. "asking" is the
  // first time, before the speech model is downloaded; "starting" waits for
  // the mic to turn on.
  type Speech = "off" | "starting" | "asking" | "downloading" | "listening" | "finishing";
  let speech: Speech = $state("off");
  let speechModelMegabytes = $state(148);
  let downloaded = $state(0);
  let micLevel = $state(0);
  let micSeconds = $state(0);
  // What the message held before speaking began.
  let typedBefore = "";
  // Return while listening sends once the last words are in.
  let sendWhenHeard = false;

  // The ear drill the agent started, shown even with Learn off.
  let askedDrill: DrillView | null = $state(null);

  function drillEnded() {
    askedDrill = null;
  }

  function withSpoken(words: string): string {
    if (typedBefore === "") {
      return words;
    }
    if (words === "") {
      return typedBefore;
    }
    return `${typedBefore} ${words}`;
  }

  async function speak() {
    if (speech !== "off") {
      return;
    }
    speech = "starting";
    try {
      const status = await invoke<{ ready: boolean; downloading: boolean; megabytes: number }>(
        "dictation_status",
      );
      speechModelMegabytes = status.megabytes;
      if (status.downloading) {
        speech = "downloading";
        return;
      }
      if (!status.ready) {
        speech = "asking";
        return;
      }
      await startListening();
    } catch (error) {
      problem = String(error);
      speech = "off";
      mode = "type";
    }
  }

  async function downloadSpeechModel() {
    speech = "downloading";
    downloaded = 0;
    try {
      await invoke("download_dictation_model");
      problem = "";
    } catch (error) {
      problem = String(error);
      speech = "off";
      mode = "type";
      return;
    }
    // Back to the Speak tab's Start: the mic waits for the player.
    speech = "off";
  }

  function notNow() {
    speech = "off";
    pickType();
  }

  async function startListening() {
    typedBefore = draft.trim();
    sendWhenHeard = false;
    micLevel = 0;
    micSeconds = 0;
    try {
      await invoke("start_dictation", { input: chosenMic() });
      problem = "";
      speech = "listening";
      if (stopWhenListening) {
        stopWhenListening = false;
        sendWhenHeard = true;
        finishSpeaking();
        return;
      }
    } catch (error) {
      problem = String(error);
      speech = "off";
      mode = "type";
      return;
    }
    // Focused, so Return sends instead of reaching the keys.
    await tick();
    if (field !== undefined) {
      field.focus();
    }
  }

  // Done: the words stay in the message, and the Type tab opens to edit
  // them, unless Return asked to send them.
  async function finishSpeaking() {
    if (speech !== "listening") {
      return;
    }
    speech = "finishing";
    try {
      const words = await invoke<string>("stop_dictation");
      draft = withSpoken(words);
    } catch (error) {
      problem = String(error);
    }
    speech = "off";
    if (mode === "speak") {
      mode = "type";
    }
    if (!sendWhenHeard) {
      return;
    }
    sendWhenHeard = false;
    sendFromBox();
  }

  $effect(() => {
    const unlistenWords = listen<{ words: string }>("dictation-words", (event) => {
      if (speech === "listening") {
        draft = withSpoken(event.payload.words);
      }
    });
    const unlistenLevel = listen<{ peak: number; seconds: number }>("mic-level", (event) => {
      micLevel = Math.min(1, event.payload.peak);
      micSeconds = event.payload.seconds;
      if (humStep === "listening" && humStarted !== null && humSeconds() >= humStarted.most_seconds) {
        finishHum();
      }
    });
    const unlistenDownload = listen<{ received: number }>("dictation-download", (event) => {
      downloaded = event.payload.received;
    });
    const unlistenFull = listen("dictation-full", () => {
      finishSpeaking();
    });
    return () => {
      unlistenWords.then((unlisten) => unlisten());
      unlistenLevel.then((unlisten) => unlisten());
      unlistenDownload.then((unlisten) => unlisten());
      unlistenFull.then((unlisten) => unlisten());
    };
  });

  // How loud the mic is, as the meter's seven bars: each bar's share of the
  // level, so the row peaks in the middle.
  const BAR_SHARES = [0.3, 0.6, 1, 0.5, 0.8, 0.45, 0.2];
  const TALLEST_BAR_PX = 22;
  const SHORTEST_BAR_PX = 3;
  let barHeights = $derived.by(() => {
    const level = Math.sqrt(micLevel);
    const heights = [];
    for (const share of BAR_SHARES) {
      const height = Math.round(TALLEST_BAR_PX * level * share);
      heights.push(`${Math.max(SHORTEST_BAR_PX, height)}px`);
    }
    return heights;
  });

  // The mics there are, and the one picked: "" is the system's pick.
  let mics: string[] = $state([]);
  let micChoice = $state("");

  function chosenMic(): number | null {
    if (micChoice === "") {
      return null;
    }
    return Number(micChoice);
  }

  // Humming (docs/design.md#voice): Ready, Count in, Listening, Done. Jello
  // reads the notes on this computer, and the reading waits to go with the
  // next message as an attached file, with the player's description.
  type HumStep = "off" | "ready" | "counting" | "listening" | "reading" | "done";
  interface HumNote {
    note: number;
    name: string;
    start: number;
    hold: number;
  }
  interface HumStarted {
    tempo: number | null;
    count_in_beats: number;
    count_in_seconds: number;
    most_seconds: number;
  }
  interface HumRead {
    card: AttachmentCard;
    cards: AttachmentCard[];
    notes: HumNote[];
    reading: string;
  }
  const VIBES = ["happy", "sad", "dreamy", "dark", "bouncy", "calm", "epic"];
  let humStep: HumStep = $state("off");
  let humCountIn = $state(1);
  let humClick = $state(true);
  let humFree = $state(false);
  let humStarted: HumStarted | null = $state(null);
  let humBeat = $state(0);
  let humRead: HumRead | null = $state(null);
  let humProblem = $state("");
  let countInTimer: ReturnType<typeof setInterval> | null = null;

  async function openHum() {
    if (humStep !== "off") {
      return;
    }
    humStep = "ready";
    humProblem = "";
    try {
      mics = await invoke<string[]>("mic_inputs");
    } catch (error) {
      humProblem = String(error);
    }
  }

  async function startHum() {
    humProblem = "";
    micLevel = 0;
    micSeconds = 0;
    try {
      humStarted = await invoke<HumStarted>("start_hum", {
        input: chosenMic(),
        countInBars: humCountIn,
        click: humClick,
        free: humFree,
      });
    } catch (error) {
      humProblem = String(error);
      return;
    }
    if (humStarted.count_in_seconds === 0) {
      humStep = "listening";
      return;
    }
    humStep = "counting";
    humBeat = 1;
    const started = performance.now();
    countInTimer = setInterval(() => countIn(started), 20);
  }

  // Counts the beats of the count in, then listens.
  function countIn(started: number) {
    if (humStarted === null) {
      return;
    }
    const elapsed = (performance.now() - started) / 1000;
    if (elapsed >= humStarted.count_in_seconds) {
      stopCountIn();
      humStep = "listening";
      return;
    }
    const beatSeconds = humStarted.count_in_seconds / humStarted.count_in_beats;
    humBeat = Math.floor(elapsed / beatSeconds) + 1;
  }

  function stopCountIn() {
    if (countInTimer !== null) {
      clearInterval(countInTimer);
      countInTimer = null;
    }
  }

  // Seconds hummed, after the count in.
  function humSeconds(): number {
    if (humStarted === null) {
      return 0;
    }
    return Math.max(0, micSeconds - humStarted.count_in_seconds);
  }

  async function finishHum() {
    if (humStep !== "listening" && humStep !== "counting") {
      return;
    }
    stopCountIn();
    humStep = "reading";
    try {
      humRead = await invoke<HumRead>("stop_hum");
      waiting = humRead.cards;
      humStep = "done";
    } catch (error) {
      humProblem = String(error);
      humStep = "ready";
    }
  }

  // The hum read, taken off the next message.
  async function forgetHum() {
    if (humRead === null) {
      return;
    }
    const card = humRead.card;
    humRead = null;
    await unattach(card);
  }

  async function cancelHum() {
    stopCountIn();
    if (humStep === "reading") {
      return;
    }
    if (humStep === "counting" || humStep === "listening") {
      await invoke("cancel_hum");
    }
    await forgetHum();
    humStep = "off";
    pickType();
  }

  async function humAgain() {
    await forgetHum();
    humProblem = "";
    humStep = "ready";
  }

  // A vibe word goes on the end of the message, which describes the hum.
  function addVibe(word: string) {
    const now = draft.trim();
    if (now === "") {
      draft = word;
    } else {
      draft = `${now}, ${word}`;
    }
  }

  // Where each note heard sits on the little roll: across by time, up by
  // pitch.
  function rollOf(notes: HumNote[]) {
    let lowest = 127;
    let highest = 0;
    let end = 0;
    for (const heard of notes) {
      lowest = Math.min(lowest, heard.note);
      highest = Math.max(highest, heard.note);
      end = Math.max(end, heard.start + heard.hold);
    }
    const span = Math.max(1, highest - lowest);
    const drawn = [];
    for (const heard of notes) {
      drawn.push({
        name: heard.name,
        left: `${(heard.start / end) * 100}%`,
        width: `${Math.max(0.5, (heard.hold / end) * 100)}%`,
        bottom: `${((heard.note - lowest) / span) * 100}%`,
        color: `rgb(${colorForNote(heard.note).accent})`,
      });
    }
    return drawn;
  }

  function keyGuessOf(reading: string): string {
    for (const line of reading.split("\n")) {
      if (line.startsWith("Key guess")) {
        const key = line.replace("Key guess: ", "");
        return key.split(" (")[0];
      }
    }
    return "";
  }

  // True from Send until the run starts, so a quick second click or
  // Return doesn't send the message twice.
  let sending = false;
  // The slowest double click most people make.
  const DOUBLE_CLICK_MS = 500;
  // When the last message went, by performance.now().
  let sentAt = 0;

  async function send(text: string) {
    const said = text.trim();
    if (attaching || sending) {
      return;
    }
    if (said === "" && waiting.length === 0) {
      return;
    }
    sentAt = performance.now();
    if (working) {
      await addToAnswer(said);
      return;
    }
    sending = true;
    // Before the agent acts, Jello starts a take, keeping the song as the
    // player has it. A take still open is kept, since the answer builds on
    // it.
    let takeNumber: number | null = null;
    try {
      takeNumber = await invoke<number>("take_starts");
    } catch {
      takeNumber = null;
    }
    keepOpenTakesInRail();
    onSent();
    const attached = [];
    for (const card of waiting) {
      attached.push({ name: card.name, kind: card.kind });
    }
    turns.push(newTurn(said, takeNumber, attached));
    sending = false;
    draft = "";
    waiting = [];
    // A hum that was read went with the files, so the Hum tab starts over.
    if (humStep === "done") {
      humRead = null;
      humStep = "off";
    }
    await tick();
    if (list !== undefined) {
      list.scrollTop = list.scrollHeight;
    }
    try {
      await invoke("agent_say", { text: said, place, adding: false });
    } catch (error) {
      const turn = turns[turns.length - 1];
      turn.errors.push(String(error));
      turn.running = false;
    }
  }

  // The player says more while the agent works: it joins the answer going
  // on, and its take.
  async function addToAnswer(said: string) {
    const turn = turns[turns.length - 1];
    if (said === "" || turn === undefined) {
      return;
    }
    sending = true;
    const before = draft;
    draft = "";
    waiting = [];
    turn.steps.push({ kind: "said", text: said });
    try {
      await invoke("agent_say", { text: said, place, adding: true });
    } catch (error) {
      turn.errors.push(String(error));
      draft = before;
    }
    sending = false;
    showLatest();
  }

  // The answer ended or was stopped before the agent read the player's
  // addition: it goes back in the box, to send as a message of its own.
  function putBack(text: string) {
    const turn = turns[turns.length - 1];
    if (turn !== undefined) {
      turn.steps = turn.steps.filter((step) => step.kind !== "said" || step.text !== text);
    }
    if (draft === "") {
      draft = text;
    } else {
      draft = `${text}\n${draft}`;
    }
  }

  // Stop, or Escape while the agent works.
  export function stop() {
    invoke("stop_agent");
  }

  // Stop takes Send's place under the mouse, so the second click of a
  // double click on Send doesn't stop what the first one sent.
  function clickStop() {
    if (performance.now() - sentAt < DOUBLE_CLICK_MS) {
      return;
    }
    stop();
  }

  export function isWorking(): boolean {
    return working;
  }

  // The jam card: the moments of the last jam, what each became, and the
  // press the next jam starts from.
  let jam: JamView | null = $state(null);
  let jamKept: Record<number, string> = $state({});
  let jamProblem = $state("");
  let jamSince = 0;
  // The moments the card shows, by place among the candidates. Jello's
  // best three at first; the AI's picks and names once they come.
  let jamShown: ShownMoment[] = $state([]);
  let jamPicking = $state(false);

  // A pause in playing: the card shows the moments worth keeping, if any.
  // It makes no sound and takes no key.
  export async function jamPaused() {
    let view: JamView;
    try {
      view = await invoke<JamView>("jam_moments", { since: jamSince });
    } catch {
      return;
    }
    jamSince = view.next;
    if (view.moments.length === 0) {
      return;
    }
    jam = view;
    jamKept = {};
    jamProblem = "";
    jamShown = measuredMoments(view);
    jamPicking = false;
    showLatest();
    try {
      jamPicking = await invoke<boolean>("pick_jam_moments", { next: view.next });
    } catch {
      jamPicking = false;
    }
  }

  // The AI's picks for the jam card. They replace Jello's own unless the
  // card is gone, is for another jam, or one of its moments was kept.
  function hearMomentsPicked(event: HostEvent) {
    if (jam === null || event.jam !== jam.next) {
      return;
    }
    jamPicking = false;
    if (event.picks === null || Object.keys(jamKept).length > 0) {
      return;
    }
    jamShown = pickedMoments(jam, event.picks as MomentPick[]);
  }

  // The moment playing now, so its Play waits until it ends, and whether
  // a Loop or Section is on its way, so a quick second click makes nothing.
  let jamPlaying: number | null = $state(null);
  let jamKeeping = false;
  let jamPlayTimer = 0;

  async function playMoment(place: number) {
    if (jam === null || jamPlaying !== null) {
      return;
    }
    jamProblem = "";
    jamPlaying = place;
    try {
      await invoke("play_jam_moment", { place });
    } catch (error) {
      jamProblem = String(error);
      jamPlaying = null;
      return;
    }
    window.clearTimeout(jamPlayTimer);
    jamPlayTimer = window.setTimeout(() => {
      jamPlaying = null;
    }, momentMs(jam.moments[place]));
  }

  // Loop or Section on a moment.
  async function keepMoment(place: number, how: string) {
    if (jamKeeping) {
      return;
    }
    jamKeeping = true;
    jamProblem = "";
    try {
      await invoke<string>("keep_jam_moment", { place, how });
      if (how === "loop") {
        jamKept[place] = "Looped";
      } else {
        jamKept[place] = "Saved as a section";
      }
    } catch (error) {
      jamProblem = String(error);
    }
    jamKeeping = false;
    onSongChanged();
  }

  // Coaching after a practice try: the try's results go with the message
  // (src-tauri/src/practice_run.rs). While the agent works, they wait for
  // the next message.
  export function coach(number: number) {
    if (working) {
      return;
    }
    send(`Coach me on try ${number}.`);
  }

  // A button elsewhere on the page sends `text` as the player's message,
  // as Sketch's Split into parts does (docs/design.md#sketch).
  export function sendMessage(text: string) {
    send(text);
  }

  async function newChat() {
    if (working) {
      return;
    }
    modelsOpen = false;
    chatsOpen = false;
    memoryOpen = false;
    try {
      await invoke("agent_new_chat");
    } catch (error) {
      problem = String(error);
    }
  }

  // The answer ended: its take opens, if it changed anything.
  async function endTake(turn: Turn) {
    if (turn.takeNumber === null) {
      return;
    }
    try {
      turn.take = await invoke<TakeView | null>("take_ends", { take: turn.takeNumber });
    } catch (error) {
      turn.errors.push(String(error));
      turn.take = null;
    }
    onTake(openTake());
  }

  // A take from a used option, on the turn whose card offered it.
  function tookOption(turn: Turn, take: TakeView | null) {
    keepOpenTakesInRail();
    turn.take = take;
    onTake(openTake());
    onSongChanged();
  }

  // Rust keeps an open take once a new one starts; the rail says so too.
  function keepOpenTakesInRail() {
    for (const turn of turns) {
      if (turn.take !== null && turn.take.state === "open") {
        turn.take.state = "kept";
      }
    }
  }

  // Another song opened. Rust keeps a take whose song was left, and the
  // rail says so too.
  export async function songOpened() {
    let stillOpen: TakeView | null = null;
    try {
      stillOpen = await invoke<TakeView | null>("open_take");
    } catch {
      return;
    }
    if (stillOpen !== null) {
      return;
    }
    keepOpenTakesInRail();
    onTake(null);
  }

  // The turn whose take is open, if there is one.
  function openTakeTurn(): Turn | null {
    for (const turn of turns) {
      if (turn.take !== null && turn.take.state === "open") {
        return turn;
      }
    }
    return null;
  }

  function openTake(): TakeView | null {
    const turn = openTakeTurn();
    if (turn === null) {
      return null;
    }
    return turn.take;
  }

  // "flip", "keep", "drop" or "drop part" on `turn`'s take.
  async function changeTake(turn: Turn, action: string, part: string | null = null) {
    if (turn.take === null) {
      return;
    }
    try {
      turn.take = await invoke<TakeView>("change_agent_take", {
        take: turn.take.number,
        action,
        part,
      });
    } catch (error) {
      turn.errors.push(String(error));
    }
    onTake(openTake());
    onSongChanged();
  }

  // Right Command tapped, Return and Esc: they act on the open take, and
  // say whether there was one.
  export function flipOpenTake(): boolean {
    return actOnOpenTake("flip");
  }

  export function keepOpenTake(): boolean {
    return actOnOpenTake("keep");
  }

  export function dropOpenTake(): boolean {
    return actOnOpenTake("drop");
  }

  function actOnOpenTake(action: string): boolean {
    if (working) {
      return false;
    }
    const turn = openTakeTurn();
    if (turn === null) {
      return false;
    }
    changeTake(turn, action);
    return true;
  }

  // Right Command held: talk into the rail. Let go, and what was heard is
  // sent.
  let stopWhenListening = false;

  export function talkStarts() {
    if (status === null || needsSignIn) {
      return;
    }
    if (speech !== "off" || mode === "hum") {
      return;
    }
    stopWhenListening = false;
    mode = "speak";
    speak();
  }

  export function talkEnds() {
    if (speech === "starting") {
      stopWhenListening = true;
      return;
    }
    if (speech !== "listening") {
      return;
    }
    sendWhenHeard = true;
    finishSpeaking();
  }

  function answerQuestion(number: number, yes: boolean) {
    for (const turn of turns) {
      for (const question of turn.questions) {
        if (question.number === number) {
          question.answer = yes;
        }
      }
    }
    invoke("answer_agent", { number, yes });
  }

  async function pickModel(model: ModelView) {
    modelsOpen = false;
    try {
      await invoke("agent_pick_model", {
        provider: model.provider,
        model: model.id,
      });
    } catch (error) {
      problem = String(error);
    }
  }

  // The list stays open, so the player sees the level light up.
  async function pickThinking(level: string) {
    try {
      await invoke("agent_pick_thinking", { level });
    } catch (error) {
      problem = String(error);
    }
  }

  // How hard the model thinks, in short words for the model button, or
  // null when it can't think.
  function buttonThinking(model: ModelView, thinking: string | null): string | null {
    if (thinking === null || !canThink(model)) {
      return null;
    }
    return shortThinkingWord(thinking);
  }

  // The model button's hover words: the model's whole name, and how hard it
  // thinks in full words.
  function modelTitle(model: ModelView, thinking: string | null): string {
    if (thinking === null || !canThink(model)) {
      return model.name;
    }
    return `${model.name}, thinking ${thinkingWord(thinking)}`;
  }

  async function switchChats() {
    modelsOpen = false;
    if (chatsOpen) {
      chatsOpen = false;
      return;
    }
    chatsOpen = true;
    memoryOpen = false;
    chatSearch = "";
    try {
      await invoke("agent_chats");
    } catch (error) {
      problem = String(error);
    }
  }

  function switchMemory() {
    modelsOpen = false;
    chatsOpen = false;
    memoryOpen = !memoryOpen;
  }

  async function openChat(chat: ChatView) {
    if (working) {
      return;
    }
    if (chat.path === openChatPath) {
      chatsOpen = false;
      return;
    }
    try {
      await invoke("agent_open_chat", { path: chat.path });
    } catch (error) {
      problem = String(error);
    }
  }

  function chatTime(chat: ChatView): string {
    return new Date(chat.modified).toLocaleTimeString(undefined, {
      hour: "2-digit",
      minute: "2-digit",
    });
  }

  function openSignIn() {
    modelsOpen = false;
    signInOpen = true;
  }

  async function startSignIn(provider: ProviderView, method: string) {
    signIn = { provider: provider.name, prompt: null, info: null, failed: null };
    try {
      await invoke("agent_sign_in", { provider: provider.id, method });
    } catch (error) {
      if (signIn !== null) {
        signIn.failed = String(error);
      }
    }
  }

  function answerSignIn(text: string) {
    if (signIn === null) {
      return;
    }
    signIn.prompt = null;
    signInAnswer = "";
    invoke("agent_sign_in_answer", { text });
  }

  function cancelSignIn() {
    invoke("agent_cancel_sign_in");
    signIn = null;
  }

  function closeSignIn() {
    signIn = null;
    signInOpen = false;
  }

  function switchThought(place: string) {
    if (openThoughts.includes(place)) {
      openThoughts = openThoughts.filter((open) => open !== place);
    } else {
      openThoughts = [...openThoughts, place];
    }
  }

  // While the mic counts in, listens or reads a hum, the other tabs wait
  // for Done or Cancel.
  let humBusy = $derived.by(() => {
    const busySteps: HumStep[] = ["counting", "listening", "reading"];
    return busySteps.includes(humStep);
  });

  // While the mic turns on or off, the tabs wait.
  let micSwitching = $derived.by(() => {
    const switchingSteps: Speech[] = ["starting", "finishing"];
    return switchingSteps.includes(speech);
  });

  async function pickType() {
    if (speech === "listening") {
      await finishSpeaking();
    }
    if (speech === "asking") {
      speech = "off";
    }
    mode = "type";
    await tick();
    if (field !== undefined) {
      field.focus();
    }
  }

  // Opening Speak never turns the mic on; its Start button does.
  function pickSpeak() {
    mode = "speak";
  }

  async function pickHum() {
    if (mode === "hum") {
      return;
    }
    if (speech === "listening") {
      await finishSpeaking();
    }
    if (speech === "asking") {
      speech = "off";
    }
    mode = "hum";
    await openHum();
  }

  // Send, or Return: while listening, once the last words are in; on the
  // Hum tab, only once the hum is read.
  function sendFromBox() {
    if (speech === "listening") {
      sendWhenHeard = true;
      finishSpeaking();
      return;
    }
    if (mode === "hum" && humStep !== "done") {
      return;
    }
    if (mode !== "type") {
      mode = "type";
    }
    send(draft);
  }

  // Send's state: off while there is nothing to send or something is
  // still being read or heard.
  let canSend = $derived.by(() => {
    if (status === null || needsSignIn || attaching) {
      return false;
    }
    if (working && draft.trim() === "") {
      return false;
    }
    if (speech === "starting" || speech === "finishing") {
      return false;
    }
    if (speech === "asking" || speech === "downloading") {
      return false;
    }
    if (mode === "hum" && humStep !== "done") {
      return false;
    }
    if (speech === "listening") {
      return true;
    }
    if (draft.trim() === "" && waiting.length === 0) {
      return false;
    }
    return true;
  });

  // Return sends; Shift+Return starts a new line. Neither reaches the keys.
  function onFieldKey(event: KeyboardEvent) {
    if (event.code !== "Enter" && event.code !== "NumpadEnter") {
      return;
    }
    event.stopPropagation();
    if (event.shiftKey) {
      return;
    }
    event.preventDefault();
    if (!canSend) {
      return;
    }
    (event.currentTarget as HTMLElement).blur();
    sendFromBox();
  }

  function seconds(ms: number | null): string {
    if (ms === null) {
      return "";
    }
    if (ms < 1000) {
      return `${ms} ms`;
    }
    return `${(ms / 1000).toFixed(1)} s`;
  }

  // A step that only drew a card needs no row of its own: the card says it.
  function showsOnlyItsCard(step: ToolStep): boolean {
    return step.card !== null && !step.failed && step.changes.length === 0;
  }

  const STARTERS: { label: string; text: string }[] = [
    { label: "Start a song", text: "Help me start a song: suggest a key and a few chords, and play them." },
    { label: "What comes next", text: "Play me three chords that could come next in my song." },
    { label: "Check my timing", text: "Look at what I just played and tell me how my timing was." },
    { label: "Find a sound", text: "Give the song a soft, warm pad sound." },
  ];
</script>

<section class="agent-panel" class:is-hidden={!visible} aria-label="Jello AI">
  <header class="agent-top">
    <button
      type="button"
      class="icon-button"
      class:is-on={learn === true}
      role="switch"
      aria-checked={learn === true}
      aria-label="Learn"
      data-tip="Learn: hints, not takes"
      disabled={learn === null}
      onclick={() => onLearn(learn !== true)}><Icon name="learn" size="18px" /></button
    >
    <span class="agent-grow"></span>
    <button
      type="button"
      class="icon-button"
      class:is-on={chatsOpen}
      aria-label="Chats"
      data-tip="Chats"
      disabled={status === null || needsSignIn || working}
      onclick={switchChats}><Icon name="chats" /></button
    >
    <button
      type="button"
      class="icon-button"
      class:is-on={memoryOpen}
      aria-label="Memory"
      data-tip="Memory"
      disabled={status === null || working}
      onclick={switchMemory}><Icon name="memory" /></button
    >
    <button
      type="button"
      class="icon-button"
      aria-label="New chat"
      data-tip="New chat"
      disabled={working || turns.length === 0}
      onclick={newChat}><Icon name="newChat" /></button
    >
  </header>

  <div class="agent-body" bind:this={list} aria-live="polite">
    {#if status === null && problem === ""}
      <div class="agent-waiting" data-tip="Starting"><Icon name="spark" size="26px" /></div>
    {:else if memoryOpen && status !== null}
      <AgentMemory />
    {:else if needsSignIn && status !== null}
      <div class="agent-sign-in">
        {#if signIn === null}
          {#each providersShown as provider (provider.id)}
            <div class="agent-provider">
              <span class="agent-provider-name">{provider.name}</span>
              <span class="agent-provider-ways">
                {#if provider.browser !== null}
                  <button
                    type="button"
                    class="icon-button is-framed"
                    aria-label={`${provider.name}: ${provider.browser}`}
                    data-tip={provider.browser}
                    onclick={() => startSignIn(provider, "oauth")}
                    ><Icon name="person" /></button
                  >
                {/if}
                {#if provider.key}
                  <button
                    type="button"
                    class="icon-button is-framed"
                    aria-label={`${provider.name}: API key`}
                    data-tip="API key"
                    onclick={() => startSignIn(provider, "api_key")}
                    ><Icon name="key" /></button
                  >
                {/if}
              </span>
            </div>
          {/each}
          {#if !allProviders && status.providers.length > FIRST_PROVIDERS_SHOWN}
            <button
              type="button"
              class="icon-button"
              aria-label="More providers"
              data-tip="More providers"
              onclick={() => (allProviders = true)}><Icon name="down" /></button
            >
          {/if}
          {#if status.model !== null}
            <button
              type="button"
              class="icon-button"
              aria-label="Back"
              data-tip="Back"
              onclick={closeSignIn}><Icon name="left" /></button
            >
          {/if}
        {:else}
          <p class="agent-sign-in-name">{signIn.provider}</p>
          {#if signIn.info !== null}
            <p>{signIn.info.message}</p>
            {#if signIn.info.code !== ""}
              <p class="agent-code">{signIn.info.code}</p>
            {/if}
            {#if signIn.info.url !== ""}
              <p class="agent-url">{signIn.info.url}</p>
            {/if}
          {/if}
          {#if signIn.prompt !== null}
            <p>{signIn.prompt.message}</p>
            {#if signIn.prompt.kind === "select"}
              {#each signIn.prompt.options as option (option.id)}
                <button
                  type="button"
                  class="agent-button-plain"
                  onclick={() => answerSignIn(option.id)}>{option.label}</button
                >
              {/each}
            {:else}
              <form
                class="agent-sign-in-form"
                onsubmit={(event) => {
                  event.preventDefault();
                  answerSignIn(signInAnswer);
                }}
              >
                <input
                  type={signIn.prompt.kind === "secret" ? "password" : "text"}
                  bind:value={signInAnswer}
                  placeholder={signIn.prompt.placeholder}
                  autocomplete="off"
                  onkeydown={(event) => {
                    if (event.code === "Enter") {
                      event.stopPropagation();
                    }
                  }}
                />
                <button type="submit" class="icon-button is-framed is-main" aria-label="Done" data-tip="Done"
                  ><Icon name="check" /></button
                >
              </form>
            {/if}
          {/if}
          {#if signIn.failed !== null}
            <p class="agent-error">{signIn.failed}</p>
            <button
              type="button"
              class="icon-button"
              aria-label="Back"
              data-tip="Back"
              onclick={() => (signIn = null)}><Icon name="left" /></button
            >
          {:else}
            <button
              type="button"
              class="icon-button"
              aria-label="Cancel"
              data-tip="Cancel"
              onclick={cancelSignIn}><Icon name="close" /></button
            >
          {/if}
        {/if}
      </div>
    {:else if chatsOpen && status !== null}
      <div class="agent-chats">
        <label class="agent-chat-search">
          <Icon name="search" />
          <input type="search" bind:value={chatSearch} aria-label="Search chats" autocomplete="off" />
        </label>
        {#each chatGroups as group (group.day)}
          <h3 class="agent-chat-day">{group.day}</h3>
          {#each group.chats as chat (chat.path)}
            <button
              type="button"
              class="agent-chat"
              class:is-picked={chat.path === openChatPath}
              disabled={working}
              onclick={() => openChat(chat)}
            >
              <span class="agent-chat-title">{chat.title}</span>
              <span class="agent-chat-song">{chat.song}</span>
              <span class="agent-step-time">{chatTime(chat)}</span>
            </button>
          {/each}
        {/each}
      </div>
    {:else if turns.length === 0 && status !== null}
      <div class="agent-empty">
        {#each STARTERS as starter (starter.label)}
          <button
            type="button"
            class="agent-starter"
            onclick={() => send(starter.text)}
          >
            {starter.label}
          </button>
        {/each}
      </div>
    {:else}
      {#each turns as turn, turnPlace (turnPlace)}
        {#if turn.attachments.length > 0}
          <p class="agent-attached">
            {#each turn.attachments as file, filePlace (filePlace)}
              <span data-tip={attachmentKindWord(file.kind)}>{file.name}</span>
            {/each}
          </p>
        {/if}
        {#if turn.said !== ""}
          <p class="agent-said">{turn.said}</p>
        {/if}
        <div class="agent-run">
          {#each turn.steps as step, stepPlace (stepPlace)}
            {#if step.kind === "thinking"}
              {@const place = `${turnPlace}-${stepPlace}`}
              <button
                type="button"
                class="agent-step agent-thought"
                class:is-live={step.endedAt === null}
                aria-label="Its thinking"
                data-tip={openThoughts.includes(place) ? "Hide its thinking" : "See its thinking"}
                onclick={() => switchThought(place)}
              >
                <span class="agent-dot"></span>
                <span class="agent-step-title">
                  <Icon name="think" size="14px" />
                  {#if step.endedAt === null || !turn.replayed}
                    {thoughtSeconds(step, now)} s
                  {/if}
                </span>
              </button>
              {#if openThoughts.includes(place)}
                <p class="agent-thought-text">{step.text}</p>
              {/if}
            {:else if step.kind === "tool"}
              {#if !showsOnlyItsCard(step)}
                <div
                  class="agent-step"
                  class:is-live={!step.done}
                  class:is-failed={step.failed}
                  data-tip={seconds(step.ms)}
                >
                  <span class="agent-dot"></span>
                  <span class="agent-step-title">{toolTitle(step)}</span>
                  <span class="agent-step-detail">{toolDetail(step)}</span>
                </div>
              {/if}
              {#if step.changes.length > 0}
                <ul class="agent-changes">
                  {#each step.changes as line, linePlace (linePlace)}
                    <li>{line}</li>
                  {/each}
                </ul>
              {/if}
              {#if step.failed}
                <p class="agent-error agent-step-why">{step.answer}</p>
              {:else if step.card !== null && step.card.kind === "options"}
                <AgentOptions
                  card={step.card}
                  {working}
                  take={turn.take}
                  onTook={(take) => tookOption(turn, take)}
                  onDrop={() => changeTake(turn, "drop")}
                />
              {:else if step.card !== null}
                {@const place = `${turnPlace}-${stepPlace}`}
                <AgentCard card={step.card} playhead={playheadOf(place, step.card)} />
              {/if}
            {:else if step.kind === "said"}
              <p class="agent-said">{step.text}</p>
            {:else}
              <div class="agent-text"><Markdown text={step.text} /></div>
            {/if}
          {/each}
          {#if turn.running && turn.steps.length === 0}
            <div class="agent-step is-live">
              <span class="agent-dot"></span>
              <span class="agent-step-title" data-tip="Starting"><Icon name="think" size="14px" /></span>
            </div>
          {/if}
          {#each turn.questions as question (question.number)}
            <div class="agent-question">
              <p>{question.question}</p>
              {#if question.answer === null}
                <button
                  type="button"
                  class="icon-button is-framed is-main"
                  aria-label="Yes"
                  data-tip="Yes"
                  onclick={() => answerQuestion(question.number, true)}><Icon name="check" /></button
                >
                <button
                  type="button"
                  class="icon-button is-framed"
                  aria-label="No"
                  data-tip="No"
                  onclick={() => answerQuestion(question.number, false)}><Icon name="close" /></button
                >
              {:else}
                <span class="icon-label" data-tip={question.answer ? "Yes" : "No"}
                  ><Icon name={question.answer ? "check" : "close"} /></span
                >
              {/if}
            </div>
          {/each}
          {#each turn.errors as error, errorPlace (errorPlace)}
            <p class="agent-error">{error}</p>
          {/each}
          {#if !turn.running}
            <div class="agent-run-end">
              {#if turn.stopped}
                <span class="icon-label" data-tip="Stopped"><Icon name="stop" size="12px" /></span>
              {/if}
              {#if cachedPercent(turn) !== null}
                <span class="agent-quiet" data-tip="Read from the cache">{cachedPercent(turn)}%</span>
              {/if}
            </div>
            {#if turn.take !== null}
              {@const take = turn.take}
              <div class="agent-take" class:is-open={take.state === "open"}>
                <span class="agent-take-title" data-tip={takeTitle(take)}
                  ><Icon name="layers" size="15px" /> {take.number}</span
                >
                {#if take.state === "open"}
                  <span class="agent-take-parts">
                    {#each take.parts as part (part)}
                      <button
                        type="button"
                        class="agent-take-part"
                        disabled={working}
                        data-tip="Drop this part"
                        onclick={() => changeTake(turn, "drop part", part)}
                        >{part} <Icon name="close" size="10px" /></button
                      >
                    {/each}
                  </span>
                  <span class="agent-take-buttons">
                    <button
                      type="button"
                      class="icon-button is-framed"
                      class:is-on={take.showingTake}
                      aria-label={take.showingTake ? "Hear mine" : "Hear take"}
                      data-tip={take.showingTake ? "Hear mine" : "Hear the take"}
                      data-keys={flipKeys}
                      disabled={working}
                      onclick={() => changeTake(turn, "flip")}><Icon name="swap" /></button
                    >
                    <button
                      type="button"
                      class="icon-button is-framed is-main"
                      aria-label="Keep"
                      data-tip="Keep"
                      data-keys={keepKeys}
                      disabled={working}
                      onclick={() => changeTake(turn, "keep")}><Icon name="check" /></button
                    >
                    <button
                      type="button"
                      class="icon-button is-framed is-danger"
                      aria-label="Drop"
                      data-tip="Drop"
                      data-keys="Esc"
                      disabled={working}
                      onclick={() => changeTake(turn, "drop")}><Icon name="trash" /></button
                    >
                  </span>
                {:else}
                  <span class="icon-label" data-tip={takeStateWord(take)}
                    ><Icon name={take.state === "kept" ? "check" : "trash"} size="14px" /></span
                  >
                {/if}
              </div>
            {:else if changedSomething(turn) && turn.takeNumber === null && !turn.replayed}
              <span class="icon-label" data-tip="Can't be dropped"><Icon name="lock" size="14px" /></span>
            {/if}
          {/if}
        </div>
      {/each}
    {/if}
    {#if !chatsOpen && !memoryOpen}
      <RailPractice onCoach={coach} {working} />
    {/if}
    {#if (learn === true || askedDrill !== null) && !chatsOpen && !memoryOpen && !needsSignIn}
      <RailDrill given={askedDrill} onEnd={drillEnded} />
    {/if}
    {#if status !== null && !chatsOpen && !memoryOpen && !needsSignIn}
      <RailPartner />
    {/if}
    {#if jam !== null && !chatsOpen && !memoryOpen && !needsSignIn}
      <div class="agent-jam">
        <div class="agent-jam-top">
          <span class="icon-label" class:is-breathing={jamPicking} data-tip={jamPicking ? "Picking the best bits" : "From your jam"}
            ><Icon name="hands" size="18px" /></span
          >
          <span class="agent-grow"></span>
          <button
            type="button"
            class="icon-button is-small"
            aria-label="Close the jam card"
            data-tip="Close"
            onclick={() => (jam = null)}><Icon name="close" size="14px" /></button
          >
        </div>
        {#each jamShown as shown (shown.place)}
          {@const place = shown.place}
          {@const moment = jam.moments[place]}
          <div class="agent-moment">
            <span class="agent-moment-name">{shown.name}</span>
            {#if shown.picked}
              <span class="agent-quiet">{moment.name} · {momentSeconds(moment)}</span>
            {:else}
              <span class="agent-quiet">{momentSeconds(moment)}</span>
            {/if}
            <span class="agent-moment-notes">{moment.notes}</span>
            <span class="agent-moment-buttons">
              <button
                type="button"
                class="icon-button is-framed"
                class:is-on={jamPlaying === place}
                aria-label="Play"
                data-tip="Play"
                disabled={jamPlaying !== null && jamPlaying !== place}
                onclick={() => playMoment(place)}><Icon name="play" size="13px" /></button
              >
              {#if jamKept[place] === undefined}
                <button
                  type="button"
                  class="icon-button is-framed"
                  aria-label="Loop it"
                  data-tip="Loop it"
                  onclick={() => keepMoment(place, "loop")}><Icon name="loop" /></button
                >
                <button
                  type="button"
                  class="icon-button is-framed"
                  aria-label="Save as a section"
                  data-tip="Save as a section"
                  onclick={() => keepMoment(place, "section")}><Icon name="sections" /></button
                >
              {:else}
                <span class="icon-label" data-tip={jamKept[place]}><Icon name="check" /></span>
              {/if}
            </span>
          </div>
        {/each}
        {#if jamProblem !== ""}
          <p class="agent-error">{jamProblem}</p>
        {/if}
      </div>
    {/if}
    {#if problem !== ""}
      <p class="agent-error">{problem}</p>
    {/if}
  </div>

  <footer class="agent-bottom">
    <div class="agent-box" class:is-dropping={dropping}>
      <div class="agent-modes" role="tablist" aria-label="How to ask">
        <button
          type="button"
          role="tab"
          class="agent-mode"
          class:is-on={mode === "type"}
          aria-selected={mode === "type"}
          disabled={status === null || needsSignIn || humBusy || micSwitching}
          aria-label="Type"
          data-tip="Type"
          onclick={pickType}><Icon name="type" /></button
        >
        <button
          type="button"
          role="tab"
          class="agent-mode"
          class:is-on={mode === "speak"}
          aria-selected={mode === "speak"}
          disabled={status === null || needsSignIn || humBusy || micSwitching}
          aria-label="Speak"
          data-tip="Speak"
          data-keys={talkKeys}
          onclick={pickSpeak}><Icon name="mic" /></button
        >
        <button
          type="button"
          role="tab"
          class="agent-mode"
          class:is-on={mode === "hum"}
          aria-selected={mode === "hum"}
          disabled={status === null || needsSignIn || micSwitching}
          aria-label="Hum"
          data-tip="Hum"
          onclick={pickHum}><Icon name="hum" /></button
        >
      </div>

      {#if waiting.length > 0 || attaching || dropping}
        <div class="agent-files">
          {#each waiting as card (card.id)}
            <div class="agent-file">
              <span class="agent-file-name" data-tip={attachmentKindWord(card.kind)}>{card.name}</span>
              <span class="agent-quiet">{card.taken}</span>
              <button
                type="button"
                class="icon-button is-small"
                aria-label={`Remove ${card.name}`}
                data-tip="Remove"
                onclick={() => unattach(card)}><Icon name="close" size="12px" /></button
              >
            </div>
          {/each}
          {#if attaching || dropping}
            <div class="agent-waiting is-small"><Icon name="attach" size="20px" /></div>
          {/if}
        </div>
      {/if}

      {#if mode === "speak"}
        <div class="agent-box-part agent-row">
          {@render speaking()}
        </div>
      {/if}

      {#if mode === "hum"}
        {@render humming()}
      {/if}

      {#if mode !== "hum" || humStep === "done"}
        <textarea
          class="agent-message"
          bind:this={field}
          bind:value={draft}
          rows="3"
          maxlength="12000"
          readonly={speech === "listening"}
          aria-label={mode === "hum" ? "Describe the hum" : "Ask Jello AI"}
          disabled={needsSignIn || status === null}
          onkeydown={onFieldKey}
        ></textarea>
      {/if}
      {#if mode === "hum" && humStep === "done"}
        <div class="agent-box-part agent-hum-vibes">
          {#each VIBES as vibe (vibe)}
            <button type="button" class="agent-button-plain" onclick={() => addVibe(vibe)}>{vibe}</button>
          {/each}
        </div>
      {/if}
    </div>

    <div class="agent-under">
      <button
        type="button"
        class="icon-button"
        aria-label="Attach"
        data-tip="Attach files"
        disabled={attaching || pickingFiles || needsSignIn || status === null}
        onclick={pickFiles}><Icon name="attach" /></button
      >
      {#if status !== null && status.model !== null}
        <button
          type="button"
          class="agent-button-plain agent-model-button"
          class:is-open={modelsOpen}
          data-tip={modelTitle(status.model, status.thinking)}
          onclick={() => (modelsOpen = !modelsOpen)}
        >
          <span class="agent-model-name">{status.model.name}</span>
          {#if buttonThinking(status.model, status.thinking) !== null}
            <span class="agent-model-level">· {buttonThinking(status.model, status.thinking)}</span>
          {/if}
        </button>
      {/if}
      <span class="agent-grow"></span>
      {#if working}
        <button
          type="button"
          class="icon-button is-framed is-main agent-send"
          aria-label="Stop"
          data-tip="Stop"
          data-keys="Esc"
          onclick={clickStop}><Icon name="stop" size="14px" /></button
        >
      {/if}
      {#if !working || draft.trim() !== ""}
        <button
          type="button"
          class="icon-button is-framed is-main agent-send"
          aria-label="Send"
          data-tip="Send"
          data-keys={keepKeys}
          disabled={!canSend}
          onclick={sendFromBox}><Icon name="up" /></button
        >
      {/if}
    </div>
    {#if modelsOpen && status !== null}
      <div class="agent-models">
        {#if status.model !== null && canThink(status.model)}
          <div class="agent-thinking" role="group" aria-label="How hard it thinks">
            <span class="icon-label" data-tip="How hard it thinks"><Icon name="think" /></span>
            <div class="agent-thinking-levels">
              {#each status.model.thinking as level (level)}
                <button
                  type="button"
                  class:is-picked={status.thinking === level}
                  onclick={() => pickThinking(level)}>{thinkingWord(level)}</button
                >
              {/each}
            </div>
          </div>
        {/if}
        {#each status.models as model (model.provider + model.id)}
          <button
            type="button"
            class:is-picked={status.model !== null &&
              status.model.provider === model.provider &&
              status.model.id === model.id}
            onclick={() => pickModel(model)}
          >
            <span>{model.name}</span>
            <span class="agent-quiet">{model.provider}</span>
          </button>
        {/each}
        <button
          type="button"
          class="agent-models-more"
          aria-label="Another provider"
          data-tip="Another provider"
          onclick={openSignIn}><Icon name="plus" /></button
        >
      </div>
    {/if}
  </footer>
</section>

<!-- The mic's level as seven bars. -->
{#snippet meter()}
  <span class="agent-meter" aria-hidden="true">
    {#each barHeights as height, place (place)}
      <span style:height></span>
    {/each}
  </span>
{/snippet}

<!-- The Speak tab: the mic waits for a press; then its level and Done. -->
{#snippet speaking()}
  {#if speech === "off" || speech === "starting"}
    <button
      type="button"
      class="agent-mic-button"
      class:is-breathing={speech === "starting"}
      aria-label="Start speaking"
      data-tip="Start"
      disabled={speech === "starting"}
      onclick={speak}><Icon name="mic" size="20px" /></button
    >
  {:else if speech === "asking"}
    <!-- The speech model comes once, from Hugging Face; the voice itself is
         read on this computer and never sent. -->
    <button
      type="button"
      class="agent-mic-button is-wide"
      aria-label="Download the speech model"
      data-tip="Speech model from Hugging Face"
      onclick={downloadSpeechModel}
    >
      <Icon name="save" size="18px" />
      {speechModelMegabytes} MB
    </button>
    <button type="button" class="icon-button" aria-label="Not now" data-tip="Not now" onclick={notNow}
      ><Icon name="close" /></button
    >
  {:else if speech === "downloading"}
    <span
      class="agent-mic-button is-wide is-downloading"
      style:--got={`${Math.min(100, downloaded / (speechModelMegabytes * 10_000))}%`}
    >
      {Math.floor(downloaded / 1_000_000)}/{speechModelMegabytes} MB
    </span>
  {:else if speech === "listening"}
    {@render meter()}
    <span class="agent-quiet agent-grow">{micSeconds.toFixed(0)} s</span>
    <button type="button" class="icon-button is-framed is-main" aria-label="Done" data-tip="Done" onclick={finishSpeaking}
      ><Icon name="check" /></button
    >
  {:else}
    <div class="agent-waiting is-small"><Icon name="ear" size="20px" /></div>
  {/if}
{/snippet}

<!-- The Hum tab: Ready, Count in, Listening, Reading, then the notes read,
     described in the message below. -->
{#snippet humming()}
  <div class="agent-box-part agent-hum">
    {#if humStep === "ready"}
      <div class="agent-row">
        <span class="icon-label" data-tip="Tempo"><Icon name="tempo" /></span>
        <div class="agent-words">
          <button type="button" class:is-picked={!humFree} onclick={() => (humFree = false)}>Song</button>
          <button type="button" class:is-picked={humFree} onclick={() => (humFree = true)}>Free</button>
        </div>
      </div>
      {#if !humFree}
        <div class="agent-row">
          <span class="icon-label" data-tip="Bars counted in"><Icon name="bars" /></span>
          <div class="agent-words">
            {#each [0, 1, 2] as bars (bars)}
              <button type="button" class:is-picked={humCountIn === bars} onclick={() => (humCountIn = bars)}
                >{bars}</button
              >
            {/each}
          </div>
          <span class="agent-grow"></span>
          <button
            type="button"
            class="icon-button is-framed"
            class:is-on={humClick}
            aria-label="Click"
            aria-pressed={humClick}
            data-tip={humClick ? "Mute the click" : "Hear the click"}
            onclick={() => (humClick = !humClick)}><Icon name={humClick ? "volume" : "mute"} /></button
          >
        </div>
      {/if}
      <div class="agent-row">
        <span class="icon-label" data-tip="Mic"><Icon name="mic" /></span>
        <select class="agent-mic-pick" bind:value={micChoice} aria-label="Mic">
          <option value="">Default</option>
          {#each mics as name, place (place)}
            <option value={String(place)}>{name}</option>
          {/each}
        </select>
      </div>
      {#if humProblem !== ""}
        <p class="agent-error">{humProblem}</p>
      {/if}
      <div class="agent-row">
        <button type="button" class="agent-mic-button" aria-label="Start humming" data-tip="Start" onclick={startHum}
          ><Icon name="hum" size="20px" /></button
        >
        {@render cancelHumming()}
      </div>
    {:else if humStep === "counting" && humStarted !== null}
      <div class="agent-row">
        <span class="agent-hum-beat">{humBeat}</span>
        <span class="agent-count agent-grow">
          {#each { length: humStarted.count_in_beats } as _, beat (beat)}
            <i class:is-lit={beat < humBeat}></i>
          {/each}
        </span>
        {@render cancelHumming()}
      </div>
    {:else if humStep === "listening"}
      <div class="agent-row">
        {@render meter()}
        <span class="agent-quiet agent-grow">{humSeconds().toFixed(0)} s</span>
        <button type="button" class="icon-button is-framed is-main" aria-label="Done" data-tip="Done" onclick={finishHum}
          ><Icon name="check" /></button
        >
        {@render cancelHumming()}
      </div>
    {:else if humStep === "reading"}
      <div class="agent-waiting is-small"><Icon name="hum" size="20px" /></div>
    {:else if humRead !== null}
      <div class="agent-hum-roll" aria-label="The notes heard">
        {#each rollOf(humRead.notes) as drawn, place (place)}
          <span
            data-tip={drawn.name}
            style:left={drawn.left}
            style:width={drawn.width}
            style:bottom={drawn.bottom}
            style:background={drawn.color}
          ></span>
        {/each}
      </div>
      <div class="agent-row">
        <span class="agent-file-name">{humRead.card.taken}</span>
        <span class="agent-quiet agent-grow">{keyGuessOf(humRead.reading)}</span>
        <button type="button" class="icon-button" aria-label="Hum again" data-tip="Hum again" onclick={humAgain}
          ><Icon name="reset" /></button
        >
        {@render cancelHumming()}
      </div>
    {/if}
  </div>
{/snippet}

{#snippet cancelHumming()}
  <button type="button" class="icon-button" aria-label="Cancel" data-tip="Cancel" onclick={cancelHum}
    ><Icon name="close" /></button
  >
{/snippet}
