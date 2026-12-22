// The agent host against a fake tool server and pi's fake model, so no
// sign-in or network is needed (src-tauri/agent-host/host.mjs).
import { test } from "node:test";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ModelRuntime } from "@earendil-works/pi-coding-agent";
import {
  fauxAssistantMessage,
  fauxProvider,
  fauxText,
  fauxThinking,
  fauxToolCall,
} from "@earendil-works/pi-ai";
import {
  attachedBlock,
  attachedFiles,
  Host,
  connectTo,
  picksFrom,
  toolServer,
  withoutJelloLines,
} from "../../src-tauri/agent-host/host.mjs";
import { INSTRUCTIONS } from "../../src-tauri/agent-host/instructions.mjs";

const PASSWORD = "secret";
// A red picture, 8 by 8, as a JPEG in base64.
const RED_JPEG =
  "/9j/4AAQSkZJRgABAgAAAQABAAD//gAPTGF2YzYzLjEuMTAyAP/bAEMACAQEBAQEBQUFBQUFBgYGBgYGBgYGBgYGBgcHBwgICAcHBwYGBwcICAgICQkJCAgICAkJCgoKDAwLCw4ODhERFP/EAEwAAQEAAAAAAAAAAAAAAAAAAAAGAQEBAAAAAAAAAAAAAAAAAAAGBxABAAAAAAAAAAAAAAAAAAAAABEBAAAAAAAAAAAAAAAAAAAAAP/AABEIAAgACAMBIgACEQADEQD/2gAMAwEAAhEDEQA/AIsATX9//9k=";

// What the fake tool server tells every agent that connects.
const GUIDE = "Picture the whole result, then build it in one jello_batch.";

// A tool server like Jello's with two tools: jello_look, which only reads,
// and jello_sound. It keeps every call it was asked, and every request's
// headers. Each call takes `callMs`.
async function fakeToolServer(callMs = 0) {
  const calls = [];
  const headers = [];
  const server = createServer((request, response) => {
    let body = "";
    request.on("data", (chunk) => {
      body += chunk;
    });
    request.on("end", () => {
      headers.push(request.headers);
      if (request.headers.authorization !== `Bearer ${PASSWORD}`) {
        response.writeHead(401);
        response.end();
        return;
      }
      const message = JSON.parse(body);
      let result = {};
      if (message.method === "initialize") {
        result = { instructions: GUIDE };
      } else if (message.method === "tools/list") {
        result = {
          tools: [
            {
              name: "jello_look",
              description: "Reads Jello.",
              inputSchema: { type: "object", properties: {} },
              annotations: { readOnlyHint: true },
            },
            {
              name: "jello_sound",
              description: "Changes sound values.",
              inputSchema: {
                type: "object",
                properties: { changes: { type: "object" } },
                required: ["changes"],
              },
            },
          ],
        };
      } else if (message.method === "tools/call") {
        calls.push({ ...message.params, at: performance.now() });
        result = {
          content: [{ type: "text", text: "{\"filter\":{\"cutoff_hz\":800}}" }],
          isError: false,
          _meta: {
            "jello/changes": ["Filter cutoff 1200 -> 800 Hz"],
            "jello/card": { kind: "sound", title: "" },
          },
        };
      }
      const answer = () => {
        response.writeHead(200, { "Content-Type": "application/json" });
        response.end(JSON.stringify({ jsonrpc: "2.0", id: message.id, result }));
      };
      if (message.method === "tools/call" && callMs > 0) {
        setTimeout(answer, callMs);
      } else {
        answer();
      }
    });
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  const url = `http://127.0.0.1:${server.address().port}/mcp`;
  return { server, url, calls, headers };
}

// A host on the fake model, with the fake model picked, and every event it
// told kept in `events`.
async function fakeHost(tools, guide = "") {
  const agentDir = mkdtempSync(join(tmpdir(), "jello-agent-host-"));
  const runtime = await ModelRuntime.create({
    authPath: join(agentDir, "auth.json"),
    modelsPath: null,
    refreshOnCreate: false,
  });
  const faux = fauxProvider({ tokensPerSecond: 1000 });
  runtime.registerNativeProvider(faux.provider);
  await runtime.refresh({ allowNetwork: false });
  const model = faux.getModel();
  writeFileSync(
    join(agentDir, "jello-agent.json"),
    JSON.stringify({ provider: model.provider, model: model.id }),
  );
  const events = [];
  const opened = [];
  const host = new Host({
    tell: (event) => events.push(event),
    agentDir,
    chatsDir: join(agentDir, "Chats"),
    runtime,
    tools,
    guide,
    openUrl: (url) => opened.push(url),
  });
  await host.refresh();
  return { host, faux, model, events, opened, agentDir };
}

// A host connected to the tool server `server`, as Jello connects it.
async function connectedHost(server) {
  const { tools, guide } = await connectTo(toolServer(server.url, PASSWORD));
  return fakeHost(tools, guide);
}

// Waits until `reached` says so.
async function until(reached) {
  while (!reached()) {
    await new Promise((done) => setTimeout(done, 5));
  }
}

// The player's messages in what the model was sent.
function playerMessages(context) {
  const said = [];
  for (const message of context.messages) {
    if (message.role === "user") {
      said.push(message);
    }
  }
  return said;
}

function typesOf(events) {
  const types = [];
  for (const event of events) {
    types.push(event.type);
  }
  return types;
}

test("a message runs live: thinking, the tool call with its changes, text, the end", async () => {
  const tools = await fakeToolServer();
  const made = await connectedHost(tools);
  const seen = [];
  try {
    made.faux.setResponses([
      (context) => {
        seen.push(context);
        return fauxAssistantMessage([
          fauxThinking("Darker means a lower cutoff."),
          fauxToolCall("jello_sound", { changes: { filter: { cutoff_hz: 800 } } }),
        ], { stopReason: "toolUse" });
      },
      fauxAssistantMessage([fauxText("Darker now.")]),
      (context) => {
        seen.push(context);
        return fauxAssistantMessage([fauxText("Still Composer.")]);
      },
    ]);

    assert.equal(made.events[0].type, "status");
    assert.equal(made.events[0].model.id, made.model.id);

    made.events.length = 0;
    await made.host.send("Make it darker", "Compose tab");
    const types = typesOf(made.events);
    assert.equal(types[0], "run_start");
    assert.ok(types.indexOf("thinking_start") < types.indexOf("tool_start"));
    assert.ok(types.indexOf("tool_start") < types.indexOf("tool_end"));
    assert.ok(types.indexOf("tool_end") < types.indexOf("text"));
    assert.equal(types[types.length - 1], "run_end");

    const ended = made.events.find((event) => event.type === "tool_end");
    assert.equal(ended.tool, "jello_sound");
    assert.equal(ended.failed, false);
    assert.deepEqual(ended.changes, ["Filter cutoff 1200 -> 800 Hz"]);
    assert.deepEqual(ended.card, { kind: "sound", title: "" });
    assert.equal(tools.calls[0].name, "jello_sound");
    assert.deepEqual(tools.calls[0].arguments, { changes: { filter: { cutoff_hz: 800 } } });

    let text = "";
    for (const event of made.events) {
      if (event.type === "text") {
        text += event.text;
      }
    }
    assert.equal(text, "Darker now.");

    // The model gets Jello's instructions, the guide every agent gets, only
    // Jello's tools, and what is open.
    assert.ok(JSON.stringify(seen[0]).includes(GUIDE));
    assert.ok(JSON.stringify(seen[0]).includes(JSON.stringify(INSTRUCTIONS).slice(1, -1)));
    assert.deepEqual(made.host.session.getActiveToolNames(), ["jello_look", "jello_sound"]);
    const first = JSON.stringify(playerMessages(seen[0])[0]);
    assert.ok(first.includes("Open now: Compose tab."));
    assert.ok(first.includes("Make it darker"));

    // The same place again gets no new line.
    await made.host.send("Thanks", "Compose tab");
    const said = playerMessages(seen[1]);
    const last = JSON.stringify(said[said.length - 1]);
    assert.ok(last.includes("Thanks"));
    assert.ok(!last.includes("Open now"));

    // Fetch sends no Origin header, which Jello's server would refuse.
    for (const header of tools.headers) {
      assert.equal(header.origin, undefined);
    }
  } finally {
    tools.server.close();
    rmSync(made.agentDir, { recursive: true, force: true });
  }
});

// Runs one message whose model answer calls `names` all at once, and
// returns when each call reached the tool server, in ms after the first.
async function callTimes(names) {
  const tools = await fakeToolServer(60);
  const made = await connectedHost(tools);
  try {
    const calls = names.map((name) => fauxToolCall(name, { changes: {} }));
    made.faux.setResponses([
      fauxAssistantMessage(calls, { stopReason: "toolUse" }),
      fauxAssistantMessage([fauxText("Done.")]),
    ]);
    await made.host.send("Go", "Compose tab");
    const first = tools.calls[0].at;
    return tools.calls.map((call) => ({ name: call.name, after: call.at - first }));
  } finally {
    tools.server.close();
    rmSync(made.agentDir, { recursive: true, force: true });
  }
}

test("calls that change something run one after another, in order", async () => {
  const calls = await callTimes(["jello_look", "jello_sound", "jello_sound"]);
  assert.deepEqual(calls.map((call) => call.name), ["jello_look", "jello_sound", "jello_sound"]);
  assert.ok(calls[1].after >= 55, `the second call came ${calls[1].after} ms after the first`);
  assert.ok(calls[2].after >= 110, `the third call came ${calls[2].after} ms after the first`);
});

test("calls that only read run together", async () => {
  const calls = await callTimes(["jello_look", "jello_look", "jello_look"]);
  assert.ok(calls[2].after < 55, `the third call came ${calls[2].after} ms after the first`);
});

test("what the player adds while it works reaches the model before its next step", async () => {
  const tools = await fakeToolServer(120);
  const made = await connectedHost(tools);
  const seen = [];
  try {
    made.faux.setResponses([
      fauxAssistantMessage([fauxToolCall("jello_sound", { changes: {} })], { stopReason: "toolUse" }),
      (context) => {
        seen.push(context);
        return fauxAssistantMessage([fauxText("Slower too.")]);
      },
    ]);
    const running = made.host.send("Make it darker", "Compose tab");
    await until(() => tools.calls.length === 1);
    await made.host.handle({ type: "send", adding: true, text: "And slower", place: "Compose tab" });
    await running;
    const said = playerMessages(seen[0]);
    assert.equal(said.length, 2);
    assert.ok(JSON.stringify(said[1]).includes("And slower"));
    assert.equal(typesOf(made.events).filter((type) => type === "run_start").length, 1);
  } finally {
    tools.server.close();
    rmSync(made.agentDir, { recursive: true, force: true });
  }
});

test("what the player adds as the last words come still gets an answer", async () => {
  const tools = await fakeToolServer();
  const made = await connectedHost(tools);
  const seen = [];
  try {
    made.faux.setResponses([
      fauxAssistantMessage([fauxText("Darker now.")]),
      (context) => {
        seen.push(context);
        return fauxAssistantMessage([fauxText("Slower too.")]);
      },
    ]);
    // The words come just after pi has looked for more to read the last time.
    const startChat = made.host.startChat.bind(made.host);
    made.host.startChat = async (...given) => {
      await startChat(...given);
      const { session } = made.host;
      const prompt = session.prompt.bind(session);
      session.prompt = async (...asked) => {
        await prompt(...asked);
        if (seen.length === 0) {
          await made.host.handle({ type: "send", adding: true, text: "And slower", place: "Compose tab" });
        }
      };
    };
    await made.host.send("Make it darker", "Compose tab");
    assert.equal(seen.length, 1);
    assert.match(JSON.stringify(playerMessages(seen[0]).at(-1)), /And slower/);
    assert.deepEqual(made.events.filter((event) => event.type === "not_added"), []);
  } finally {
    tools.server.close();
    rmSync(made.agentDir, { recursive: true, force: true });
  }
});

test("an addition that comes after the answer ended is handed back", async () => {
  const made = await fakeHost([]);
  try {
    made.faux.setResponses([fauxAssistantMessage([fauxText("Done.")])]);
    await made.host.send("Hi", "Play tab");
    made.events.length = 0;
    await made.host.handle({ type: "send", adding: true, text: "One more thing" });
    assert.deepEqual(made.events, [{ type: "not_added", text: "One more thing" }]);
  } finally {
    rmSync(made.agentDir, { recursive: true, force: true });
  }
});

test("Stop hands back what the player added and the model hasn't read", async () => {
  const tools = await fakeToolServer(120);
  const made = await connectedHost(tools);
  const seen = [];
  try {
    made.faux.setResponses([
      fauxAssistantMessage([fauxToolCall("jello_sound", { changes: {} })], { stopReason: "toolUse" }),
      (context) => {
        seen.push(context);
        return fauxAssistantMessage([fauxText("Hello.")]);
      },
    ]);
    const running = made.host.send("Make it darker", "Compose tab");
    await until(() => tools.calls.length === 1);
    await made.host.handle({ type: "send", adding: true, text: "And slower", place: "Compose tab" });
    await made.host.stop();
    await running;
    assert.equal(made.events.at(-1).stopped, true);
    assert.deepEqual(
      made.events.filter((event) => event.type === "not_added"),
      [{ type: "not_added", text: "And slower" }],
    );
    await made.host.send("Hi", "Compose tab");
    const last = seen.at(-1);
    assert.ok(!JSON.stringify(last.messages).includes("And slower"));
  } finally {
    tools.server.close();
    rmSync(made.agentDir, { recursive: true, force: true });
  }
});

test("Stop ends a run part way", async () => {
  const made = await fakeHost([]);
  try {
    made.faux.setResponses([fauxAssistantMessage([fauxText("word ".repeat(400))])]);
    const running = made.host.send("Talk a lot", "Play tab");
    // Stop once the text starts coming.
    await new Promise((done) => {
      const timer = setInterval(() => {
        if (made.events.some((event) => event.type === "text")) {
          clearInterval(timer);
          done();
        }
      }, 5);
    });
    await made.host.stop();
    await running;
    const end = made.events[made.events.length - 1];
    assert.equal(end.type, "run_end");
    assert.equal(end.stopped, true);
  } finally {
    rmSync(made.agentDir, { recursive: true, force: true });
  }
});

test("one run at a time, a model that can't be used is refused, and a new chat forgets what was open", async () => {
  const made = await fakeHost([]);
  try {
    made.faux.setResponses([
      fauxAssistantMessage([fauxText("one")]),
      fauxAssistantMessage([fauxText("two")]),
    ]);
    const first = made.host.send("One", "Play tab");
    await made.host.send("Two", "Play tab");
    await first;
    assert.ok(made.events.some((event) => event.message === "The agent is still answering. Stop it first."));

    await made.host.pick("anthropic", "not-a-model");
    assert.match(made.events[made.events.length - 1].message, /sign in to anthropic first/);
    assert.equal(made.host.model.id, made.model.id);

    await made.host.newChat();
    assert.equal(made.host.session, null);
    assert.equal(made.host.place, null);
    assert.equal(made.events[made.events.length - 1].type, "new_chat");
  } finally {
    rmSync(made.agentDir, { recursive: true, force: true });
  }
});

// A host on a fake provider with a thinking model, "deep", and one that
// can't think, "plain", with "deep" picked.
async function thinkingHost() {
  const agentDir = mkdtempSync(join(tmpdir(), "jello-agent-host-"));
  const runtime = await ModelRuntime.create({
    authPath: join(agentDir, "auth.json"),
    modelsPath: null,
    refreshOnCreate: false,
  });
  const faux = fauxProvider({
    tokensPerSecond: 1000,
    models: [
      { id: "deep", name: "Deep", reasoning: true },
      { id: "plain", name: "Plain", reasoning: false },
    ],
  });
  runtime.registerNativeProvider(faux.provider);
  await runtime.refresh({ allowNetwork: false });
  const deep = faux.getModel("deep");
  writeFileSync(join(agentDir, "jello-agent.json"), JSON.stringify({ provider: deep.provider, model: "deep" }));
  const events = [];
  const made = { faux, events, agentDir, runtime, provider: deep.provider };
  made.newHost = async () => {
    const host = new Host({ tell: (event) => events.push(event), agentDir, chatsDir: join(agentDir, "Chats"), runtime, tools: [] });
    await host.refresh();
    return host;
  };
  made.host = await made.newHost();
  return made;
}

function lastStatus(events) {
  const statuses = events.filter((event) => event.type === "status");
  return statuses[statuses.length - 1];
}

test("the player picks how hard the model thinks, and the pick is kept", async () => {
  const made = await thinkingHost();
  try {
    const heard = [];
    const answer = (context, options) => {
      heard.push(options.reasoning);
      return fauxAssistantMessage([fauxText("ok")]);
    };
    made.faux.setResponses([answer, answer, answer, answer]);

    // Each model says the levels it has; medium comes first.
    let status = lastStatus(made.events);
    assert.equal(status.thinking, "medium");
    const deep = status.models.find((model) => model.id === "deep");
    const plain = status.models.find((model) => model.id === "plain");
    assert.ok(deep.thinking.includes("high"));
    assert.ok(deep.thinking.includes("off"));
    assert.ok(!deep.thinking.includes("max"));
    assert.deepEqual(plain.thinking, ["off"]);

    await made.host.send("One", "Play tab");
    await made.host.pickThinking("high");
    assert.equal(lastStatus(made.events).thinking, "high");
    // The open chat thinks harder from its next message on.
    await made.host.send("Two", "Play tab");
    assert.equal(heard[0], "medium");
    assert.equal(heard[1], "high");

    // A level the model lacks is refused and changes nothing.
    await made.host.pickThinking("max");
    assert.match(made.events[made.events.length - 1].message, /Deep can't think at "max"/);
    assert.equal(made.host.thinking, "high");

    // A model that can't think shows off, and the pick comes back with the
    // next model that can.
    await made.host.pick(made.provider, "plain");
    assert.equal(lastStatus(made.events).thinking, "off");
    await made.host.pick(made.provider, "deep");
    assert.equal(lastStatus(made.events).thinking, "high");
    await made.host.send("Back", "Play tab");
    assert.equal(heard[2], "high");

    // The next start remembers it.
    const again = await made.newHost();
    assert.equal(again.thinking, "high");
    assert.equal(lastStatus(made.events).thinking, "high");
    await again.send("Three", "Play tab");
    assert.equal(heard[3], "high");
  } finally {
    rmSync(made.agentDir, { recursive: true, force: true });
  }
});

test("picking how hard it thinks needs a model first", async () => {
  const agentDir = mkdtempSync(join(tmpdir(), "jello-agent-host-"));
  try {
    const runtime = await ModelRuntime.create({ authPath: join(agentDir, "auth.json"), modelsPath: null, refreshOnCreate: false });
    await runtime.refresh({ allowNetwork: false });
    const events = [];
    const host = new Host({ tell: (event) => events.push(event), agentDir, chatsDir: join(agentDir, "Chats"), runtime, tools: [] });
    await host.refresh();
    assert.equal(lastStatus(events).thinking, null);
    await host.pickThinking("high");
    assert.equal(events[events.length - 1].message, "Pick a model before picking how hard it thinks.");
  } finally {
    rmSync(agentDir, { recursive: true, force: true });
  }
});

test("signing in asks through the panel and opens only web pages", async () => {
  const made = await fakeHost([]);
  try {
    made.host.notifyPlayer({ type: "auth_url", url: "https://example.com/login" });
    assert.deepEqual(made.opened, ["https://example.com/login"]);
    const info = made.events[made.events.length - 1];
    assert.equal(info.type, "sign_in_info");
    assert.equal(info.url, "https://example.com/login");

    const answer = made.host.askPlayer({ type: "secret", message: "API key" });
    const asked = made.events[made.events.length - 1];
    assert.equal(asked.type, "sign_in_prompt");
    assert.equal(asked.kind, "secret");
    made.host.answerPrompt("typed");
    assert.equal(await answer, "typed");

    const providers = made.host.providers();
    const first = providers.slice(0, 3).map((provider) => provider.id);
    assert.deepEqual(first, ["anthropic", "openai", "google"]);
    assert.equal(providers[1].browser, "Sign in with ChatGPT");
  } finally {
    rmSync(made.agentDir, { recursive: true, force: true });
  }
});

test("chats are saved with their song, places and memory, listed, and carried on once opened", async () => {
  const tools = await fakeToolServer();
  const made = await connectedHost(tools);
  const seen = [];
  try {
    made.faux.setResponses([
      fauxAssistantMessage([
        fauxThinking("Lower cutoff."),
        fauxToolCall("jello_sound", { changes: { filter: { cutoff_hz: 800 } } }),
      ], { stopReason: "toolUse" }),
      fauxAssistantMessage([fauxText("Darker now.")]),
      fauxAssistantMessage([fauxText("Play C, then G.")]),
      (context) => {
        seen.push(context);
        return fauxAssistantMessage([fauxText("Again, slower.")]);
      },
    ]);
    await made.host.send("Make it darker", "Compose tab", "Prism Drift", [], "Habits:\n- [1] Rushes bar 3 (2026-10-24)");
    await made.host.send("Teach me the chorus", "Play tab", "Other song", ["the player used option 2, Darker, of offer 1"]);
    const path = made.events.find((event) => event.type === "chat").path;

    await made.host.tellChats();
    const listed = made.events[made.events.length - 1];
    assert.equal(listed.type, "chats");
    assert.equal(listed.chats.length, 1);
    assert.equal(listed.open, path);
    const chat = listed.chats[0];
    assert.equal(chat.path, path);
    assert.equal(chat.title, "Make it darker");
    assert.equal(chat.song, "Prism Drift");
    assert.ok(chat.text.includes("Teach me the chorus"));

    await made.host.newChat();
    await made.host.openChat(path);
    const opened = made.events[made.events.length - 1];
    assert.equal(opened.type, "chat_opened");
    assert.equal(made.host.place, "Play tab");
    assert.equal(opened.turns.length, 2);
    const [first, second] = opened.turns;
    assert.equal(first.said, "Make it darker");
    // The player's message drops the place line and the options used.
    assert.equal(second.said, "Teach me the chorus");
    const ended = first.events.find((event) => event.type === "tool_end");
    assert.deepEqual(ended.changes, ["Filter cutoff 1200 -> 800 Hz"]);
    assert.deepEqual(ended.card, { kind: "sound", title: "" });
    assert.ok(first.events.some((event) => event.type === "thinking" && event.text === "Lower cutoff."));
    assert.ok(first.events.some((event) => event.type === "text" && event.text === "Darker now."));

    // Carrying on: the model gets the whole chat, the same place needs no
    // new line, and it stays one file.
    await made.host.send("Once more", "Play tab", "Other song", [], "Goals:\n- [2] Play at 90 (2026-10-24)");
    const sent = JSON.stringify(seen[0]);
    // The chat keeps the memory it began with, so its start stays cached.
    assert.ok(sent.includes("Rushes bar 3"));
    assert.ok(!sent.includes("Play at 90"));
    assert.ok(sent.includes("Make it darker"));
    assert.ok(sent.includes("(Jello: the player used option 2, Darker, of offer 1.)"));
    const said = playerMessages(seen[0]);
    assert.ok(!JSON.stringify(said[said.length - 1]).includes("Open now"));
    await made.host.tellChats();
    assert.equal(made.events[made.events.length - 1].chats.length, 1);
  } finally {
    tools.server.close();
    rmSync(made.agentDir, { recursive: true, force: true });
  }
});

test("attached files go with one message, are kept beside the chat and show again", async () => {
  const made = await fakeHost([]);
  const seen = [];
  try {
    const original = join(made.agentDir, "Score.pdf");
    writeFileSync(original, "pdf bytes");
    const attachments = [
      {
        name: "Score.pdf",
        path: original,
        kind: "pdf",
        text: "A PDF of 1 pages.\n\nPage 1:\nAllegro",
        images: [{ data: RED_JPEG, mimeType: "image/jpeg" }],
      },
    ];
    made.faux.setResponses([
      (context) => {
        seen.push(context);
        return fauxAssistantMessage([fauxText("It is in G.")]);
      },
      (context) => {
        seen.push(context);
        return fauxAssistantMessage([fauxText("Sure.")]);
      },
    ]);
    await made.host.send("What key is this?", "Play tab", "Song", [], "", attachments);
    const path = made.events.find((event) => event.type === "chat").path;
    const sent = playerMessages(seen[0])[0];
    const text = JSON.stringify(sent.content);
    assert.ok(text.includes("[Attached pdf: Score.pdf]"));
    assert.ok(text.includes("Allegro"));
    assert.ok(text.includes("What key is this?"));
    assert.ok(sent.content.some((part) => part.type === "image"));
    const kept = join(path.replace(/\.jsonl$/, ""), "Score.pdf");
    assert.ok(existsSync(kept));
    assert.equal(readFileSync(kept, "utf8"), "pdf bytes");

    // The next message has none.
    await made.host.send("Thanks", "Play tab", "Song");
    const later = playerMessages(seen[1]);
    assert.ok(!JSON.stringify(later[later.length - 1]).includes("Attached"));

    await made.host.newChat();
    await made.host.openChat(path);
    const [first, second] = made.events[made.events.length - 1].turns;
    assert.equal(first.said, "What key is this?");
    assert.deepEqual(first.attachments, [{ kind: "pdf", name: "Score.pdf" }]);
    assert.deepEqual(second.attachments, []);
  } finally {
    rmSync(made.agentDir, { recursive: true, force: true });
  }
});

test("a model that can't see pictures is told they were left out", () => {
  const files = [{ name: "a.png", kind: "image", text: "A picture.", images: [{ data: "x", mimeType: "image/jpeg" }] }];
  const blind = attachedBlock(files, false);
  assert.ok(blind.includes("can't see pictures"));
  assert.ok(!attachedBlock(files, true).includes("can't see pictures"));
  const said = `${blind}Look at this`;
  assert.equal(withoutJelloLines(said), "Look at this");
  assert.deepEqual(attachedFiles(said), [{ kind: "image", name: "a.png" }]);
  assert.deepEqual(attachedFiles("no files"), []);
});

test("only chat files in the chats folder can be opened", async () => {
  const made = await fakeHost([]);
  try {
    const outside = [
      "/etc/passwd",
      "/tmp/chat.jsonl",
      join(made.agentDir, "Chats", "..", "auth.jsonl"),
      join(made.agentDir, "Chats", "notes.json"),
    ];
    for (const path of outside) {
      await made.host.openChat(path);
      assert.equal(made.events[made.events.length - 1].message, "That isn't one of Jello's chats.");
    }
    assert.equal(made.host.session, null);
  } finally {
    rmSync(made.agentDir, { recursive: true, force: true });
  }
});

test("the Learn line comes when the switch changes, and is left out of what the player said", async () => {
  const tools = await fakeToolServer();
  const made = await connectedHost(tools);
  const seen = [];
  try {
    const answer = (context) => {
      seen.push(context);
      return fauxAssistantMessage([fauxText("Ok.")]);
    };
    made.faux.setResponses([answer, answer, answer, answer]);
    await made.host.send("Why does my chorus float?", "Compose tab", "Song", [], "", [], true);
    await made.host.send("Hint?", "Compose tab", "Song", [], "", [], true);
    await made.host.send("Just do it", "Compose tab", "Song", [], "", [], false);
    await made.host.send("Thanks", "Compose tab", "Song");

    const lastSaid = (context) => {
      const said = playerMessages(context);
      return JSON.stringify(said[said.length - 1]);
    };
    assert.ok(lastSaid(seen[0]).includes("Learn is on for this song."));
    assert.ok(!lastSaid(seen[1]).includes("Learn is"));
    assert.ok(lastSaid(seen[2]).includes("Learn is off for this song."));
    assert.ok(!lastSaid(seen[3]).includes("Learn is"));

    const said = "Now Composer, in the Compose tab.\n\nLearn is on for this song.\n\nWhy?";
    assert.equal(withoutJelloLines(said), "Why?");
    assert.equal(withoutJelloLines("Learn is off for this song.\n\nDo it"), "Do it");
    const placed = "Open now: Compose tab, Mix panel.\n\nLearn is on for this song.\n\nWhy?";
    assert.equal(withoutJelloLines(placed), "Why?");
  } finally {
    tools.server.close();
    rmSync(made.agentDir, { recursive: true, force: true });
  }
});

test("a jam's moments are picked and named outside the chat", async () => {
  const tools = await fakeToolServer();
  const made = await connectedHost(tools);
  const seen = [];
  try {
    made.faux.setResponses([
      (context) => {
        seen.push(context);
        return fauxAssistantMessage([fauxText("2: Rising hook\n1: Falling line to a long G")]);
      },
      fauxAssistantMessage([fauxText("Nothing here is worth it.")]),
    ]);
    const moments = ["1. Held ending: 3 presses over 2.0 s, C4 D4 G4", "2. Played 2 times: 4 presses over 1.2 s, C4 E4 G4 C5"];
    await made.host.pickMoments(41, moments);
    const picked = made.events[made.events.length - 1];
    assert.deepEqual(picked, {
      type: "moments_picked",
      jam: 41,
      picks: [
        { place: 1, name: "Rising hook" },
        { place: 0, name: "Falling line to a long G" },
      ],
    });
    assert.equal(seen[0].messages.length, 2);
    assert.ok(seen[0].messages[0].content.includes("moments worth keeping"));
    assert.equal(playerMessages(seen[0])[0].content, moments.join("\n"));
    assert.equal(made.host.session, null);

    await made.host.pickMoments(42, moments);
    const none = made.events[made.events.length - 1];
    assert.equal(none.picks, null);
    assert.equal(none.jam, 42);

    made.host.model = null;
    await made.host.pickMoments(43, moments);
    assert.equal(made.events[made.events.length - 1].why, "no model");
  } finally {
    tools.server.close();
    rmSync(made.agentDir, { recursive: true, force: true });
  }
});

test("the jam partner answers a call outside the chat", async () => {
  const tools = await fakeToolServer();
  const made = await connectedHost(tools);
  const seen = [];
  try {
    made.faux.setResponses([
      (context) => {
        seen.push(context);
        return fauxAssistantMessage([fauxText("E4 0 1\nG4 1 3")]);
      },
    ]);
    const call = "Call, 2 bars of 4 beats at 96 bpm, in C major:\nC4 at 0 for 1 beats";
    await made.host.answerCall(3, call);
    assert.deepEqual(made.events[made.events.length - 1], { type: "partner_answer", round: 3, text: "E4 0 1\nG4 1 3" });
    assert.ok(seen[0].messages[0].content.includes("jam partner"));
    assert.equal(playerMessages(seen[0])[0].content, call);
    assert.equal(made.host.session, null);

    const complete = made.host.runtime.completeSimple;
    made.host.runtime.completeSimple = async () => {
      throw new Error("the line dropped");
    };
    await made.host.answerCall(5, call);
    assert.deepEqual(made.events[made.events.length - 1], { type: "partner_answer", round: 5, text: null, why: "the line dropped" });
    made.host.runtime.completeSimple = complete;

    made.host.model = null;
    await made.host.answerCall(4, call);
    assert.deepEqual(made.events[made.events.length - 1], { type: "partner_answer", round: 4, text: null, why: "no model" });
  } finally {
    tools.server.close();
    rmSync(made.agentDir, { recursive: true, force: true });
  }
});

test("picks name only real candidates, once each, at most three, with short names", () => {
  const answer = [
    "Here you go:",
    "9: Not a candidate",
    "0: Not one either",
    "2: \"Rising hook\"",
    "2) The same again",
    "3. **Bold answer**",
    "1 - A very long name that goes on and on past what fits in a rail line",
    "4: One too many",
    "5:",
  ].join("\n");
  const picks = picksFrom(answer, 5);
  assert.equal(picks.length, 3);
  assert.deepEqual(picks[0], { place: 1, name: "Rising hook" });
  assert.deepEqual(picks[1], { place: 2, name: "Bold answer" });
  assert.equal(picks[2].place, 0);
  assert.ok(picks[2].name.length <= 40);
  assert.ok(picks[2].name.endsWith("…"));
  assert.deepEqual(picksFrom("", 3), []);
  assert.deepEqual(picksFrom("1: Hook", 0), []);
});
