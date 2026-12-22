// The ways a case can be answered (docs/evals.md). Each route is
// { paid, answer(run) }: it does the work in the run's Jello and resolves
// to { said, usd, turns }, the last words, the cost and how often the model
// was asked.
import { spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ModelRuntime } from "@earendil-works/pi-coding-agent";
import { connectTo, Host, toolServer } from "../src-tauri/agent-host/host.mjs";

// Where the player is when a case doesn't say.
const PLACE = "Compose tab";

// Calls each of `steps` in order. Throws when one fails that isn't meant to
// be `refused`, or the other way round.
export async function doSteps(jello, steps) {
  const server = toolServer(jello.url, jello.password);
  for (const step of steps) {
    const answer = await server.ask("tools/call", { name: step.tool, arguments: step.arguments });
    const refused = answer.isError === true;
    if (refused !== (step.refused === true)) {
      throw new Error(`${step.tool} ${JSON.stringify(step.arguments)} answered: ${answer.content[0].text}`);
    }
  }
}

// The case's own right answer. It costs nothing and shows two things: the
// tools can do what is asked, and the grader knows it when it sees it.
const good = {
  paid: false,
  async answer({ jello, asked }) {
    await doSteps(jello, asked.good);
    return { said: asked.answer ?? "Done.", usd: 0, turns: 0 };
  },
};

// Nothing at all, which no grader may pass.
const nothing = {
  paid: false,
  async answer() {
    return { said: "Done.", usd: 0, turns: 0 };
  },
};

// Jello's own agent, as the rail runs it: the same host, prompt and tools.
// `options.agentDir` is the folder with its sign-in.
const rail = {
  paid: true,
  async answer({ jello, asked, options, signal }) {
    if (options.agentDir === undefined) {
      throw new Error("say which folder has the agent's sign-in with --agent-dir");
    }
    process.env.PI_CACHE_RETENTION = "long";
    const runtime = await ModelRuntime.create({
      authPath: join(options.agentDir, "auth.json"),
      modelsPath: join(options.agentDir, "models.json"),
    });
    const { tools, guide } = await connectTo(toolServer(jello.url, jello.password));
    const chatsDir = join(jello.home, "Chats");
    mkdirSync(chatsDir);
    return answerOf(new Host({ tell: () => {}, agentDir: options.agentDir, chatsDir, runtime, tools, guide }), asked, options, signal);
  },
};

// Sends the case to `host`, one of Jello's agent hosts, and waits for the
// answer to end. `options.model` ("provider/model") and `options.thinking`
// replace the picked ones for this run only.
export async function answerOf(host, asked, options, signal) {
  let said = "";
  let turns = 0;
  const problems = [];
  host.tell = (event) => {
    if (event.type === "text") {
      said += event.text;
    }
    // What came before a tool call is not the last word.
    if (event.type === "tool_start") {
      said = "";
    }
    if (event.type === "usage") {
      turns += 1;
    }
    if (event.type === "error") {
      problems.push(event.message);
    }
  };
  await host.refresh();
  if (options.model !== undefined) {
    const [provider, ...model] = options.model.split("/");
    host.model = host.runtime.getModel(provider, model.join("/")) ?? null;
  }
  if (options.thinking !== undefined) {
    host.thinking = options.thinking;
  }
  const stop = () => host.stop();
  signal.addEventListener("abort", stop);
  await host.send(asked.ask, asked.place ?? PLACE, "Untitled 1");
  signal.removeEventListener("abort", stop);
  if (problems.length > 0) {
    throw new Error(problems.join("; "));
  }
  return { said, usd: host.session.getSessionStats().cost, turns };
}

// Claude Code with Jello's MCP server and nothing else: no files, no
// commands, none of the player's own settings.
const claude = {
  paid: true,
  async answer({ jello, asked, options, signal }) {
    const config = join(jello.home, "mcp.json");
    const server = { type: "http", url: jello.url, headers: { Authorization: `Bearer ${jello.password}` } };
    writeFileSync(config, JSON.stringify({ mcpServers: { jello: server } }), { mode: 0o600 });
    const wanted = ["-p", `Open now: ${asked.place ?? PLACE}.\n\n${asked.ask}`, "--output-format", "json"];
    wanted.push("--mcp-config", config, "--strict-mcp-config", "--setting-sources", "", "--tools", "");
    wanted.push("--allowedTools", "mcp__jello", "--no-session-persistence");
    if (options.model !== undefined) {
      wanted.push("--model", options.model.split("/").pop());
    }
    if (options.thinking !== undefined) {
      wanted.push("--effort", options.thinking);
    }
    const answer = JSON.parse(await outputOf("claude", wanted, jello.home, signal));
    if (answer.is_error) {
      throw new Error(answer.result ?? answer.subtype);
    }
    return { said: answer.result ?? "", usd: answer.total_cost_usd, turns: answer.num_turns };
  },
};

function outputOf(program, wanted, folder, signal) {
  return new Promise((done, failed) => {
    const child = spawn(program, wanted, { cwd: folder, stdio: ["ignore", "pipe", "pipe"], signal });
    let output = "";
    let errors = "";
    child.stdout.on("data", (chunk) => {
      output += chunk;
    });
    child.stderr.on("data", (chunk) => {
      errors += chunk;
    });
    child.on("error", failed);
    child.on("close", () => {
      if (output === "") {
        failed(new Error(`${program} said nothing: ${errors.trim().slice(0, 300)}`));
        return;
      }
      done(output);
    });
  });
}

export const ROUTES = { good, nothing, rail, claude };
