use serde_json::{Value, json};
use std::{
    io::{BufRead as _, BufReader, Lines, Write as _},
    os::unix::net::UnixListener,
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    thread,
};

struct Client {
    program: Child,
    asks: ChildStdin,
    hears: Lines<BufReader<ChildStdout>>,
}

impl Client {
    fn new(door: &Path, name: &str) -> Self {
        let mut program = Command::new(env!("CARGO_BIN_EXE_gemma"))
            .arg("mcp")
            .env("GEMMA_DOOR", door)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let asks = program.stdin.take().unwrap();
        let hears = BufReader::new(program.stdout.take().unwrap()).lines();
        let mut client = Self {
            program,
            asks,
            hears,
        };
        let who = json!({"name": name, "version": "1"});
        let hello = json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": who});
        client.ask(1, "initialize", hello);
        assert_eq!(client.hear()["result"]["protocolVersion"], "2025-11-25");
        client
    }

    fn say(&mut self, message: Value) {
        writeln!(self.asks, "{message}").unwrap();
    }

    fn ask(&mut self, id: u32, method: &str, params: Value) {
        self.say(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
    }

    fn call(&mut self, id: u32, tool: &str, with: Value) {
        self.ask(id, "tools/call", json!({"name": tool, "arguments": with}));
    }

    fn back(&mut self, id: u32) {
        let method = "notifications/cancelled";
        self.say(json!({"jsonrpc": "2.0", "method": method, "params": {"requestId": id}}));
    }

    fn hear(&mut self) -> Value {
        serde_json::from_str(&self.hears.next().unwrap().unwrap()).unwrap()
    }
}

#[test]
fn two_clients_talk_to_one_editor_at_once() {
    let door = tempfile::tempdir().unwrap();
    let editor = UnixListener::bind(door.path().join("editor")).unwrap();
    let clients = ["claude-code", "codex-mcp-client"].map(|name| Client::new(door.path(), name));
    let [mut claude, mut codex] = clients;

    codex.call(2, "wait", json!({"as": "codex-1"}));
    let (mut second, _) = editor.accept().unwrap();
    let mut from_second = BufReader::new(second.try_clone().unwrap()).lines();
    let read = |lines: &mut Lines<BufReader<_>>| -> Value {
        serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap()
    };
    let waits = read(&mut from_second);
    assert_eq!(
        (&waits["as"], &waits["patience"]),
        (&json!("codex-1"), &json!(270))
    );

    claude.call(2, "picture", json!({}));
    let (mut first, _) = editor.accept().unwrap();
    let mut from_first = BufReader::new(first.try_clone().unwrap()).lines();
    let picture = read(&mut from_first);
    let says = |said: &Value, answer: Value| {
        let mut answer = answer;
        answer["call"] = said["call"].clone();
        format!("{answer}\n")
    };
    let one = says(&picture, json!({"said": [{"text": "one"}]}));
    first.write_all(one.as_bytes()).unwrap();
    assert_eq!(claude.hear()["result"]["content"][0]["text"], "one");

    codex.call(3, "look", json!({"as": "codex-1"}));
    let look = read(&mut from_second);
    assert_eq!(look["tool"], "look");
    codex.back(3);
    codex.back(2);
    assert_eq!(read(&mut from_second)["back"], look["call"]);
    assert_eq!(read(&mut from_second)["back"], waits["call"]);
    let late = says(&waits, json!({"said": [{"text": "late"}]}));
    second.write_all(late.as_bytes()).unwrap();
    codex.call(4, "picture", json!({"off": "Button"}));
    let answer = codex.hear();
    let why = answer["result"]["content"][0]["text"].as_str().unwrap();
    assert_eq!(answer["result"]["isError"], true);
    assert!(why.contains("`off`") && why.contains("`of`"), "{why}");

    claude.call(4, "wait", json!({"as": "claude-1"}));
    read(&mut from_first);
    drop((first, from_first));
    assert_eq!(claude.hear()["result"]["isError"], true);

    let meta = |version: &str| {
        json!({"_meta": {
            "io.modelcontextprotocol/protocolVersion": version,
            "io.modelcontextprotocol/clientCapabilities": {}
        }})
    };
    codex.ask(5, "server/discover", meta("2026-07-28"));
    assert_eq!(
        codex.hear()["result"]["supportedVersions"],
        json!(["2026-07-28"])
    );
    codex.ask(6, "tools/list", meta("1900-01-01"));
    assert_eq!(codex.hear()["error"]["code"], -32022);

    for Client {
        mut program, asks, ..
    } in [claude, codex]
    {
        drop(asks);
        let ended = thread::spawn(move || program.wait().unwrap());
        assert!(ended.join().unwrap().success());
    }
}
