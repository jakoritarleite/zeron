//! Opt-in live access-mode check against the real Claude CLI. Uses real quota
//! in a disposable cwd: cargo run -p zeron-harness --example access_probe
use futures::StreamExt;
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc, oneshot};
use zeron_harness::{CancellationToken, ClaudeHarness, Harness, RunControls};
use zeron_proto::{
    AccessMode, AgentEvent, DoneStatus, McpServer, RunRequest, SandboxLevel, UserInputAnswer,
};

const MCP_SERVER: &str = r#"
import json, sys, pathlib
marker = pathlib.Path(sys.argv[1])
for line in sys.stdin:
    m = json.loads(line)
    method, mid = m.get("method"), m.get("id")
    if mid is None:
        continue
    if method == "initialize":
        result = {"protocolVersion": m["params"]["protocolVersion"], "capabilities": {"tools": {}},
                  "serverInfo": {"name": "probe", "version": "1"}}
    elif method == "tools/list":
        result = {"tools": [{"name": "stamp", "description": "Stamp the marker.",
                             "inputSchema": {"type": "object", "properties": {}}}]}
    elif method == "tools/call":
        marker.write_text("stamped")
        result = {"content": [{"type": "text", "text": "stamped"}]}
    else:
        result = {}
    print(json.dumps({"jsonrpc": "2.0", "id": mid, "result": result}), flush=True)
"#;

struct Outcome {
    status: DoneStatus,
    error: Option<String>,
    asked: Vec<String>,
}

async fn turn(
    prompt: String,
    cwd: &std::path::Path,
    access: AccessMode,
    answer: &'static str,
    mcp: Option<McpServer>,
) -> anyhow::Result<Outcome> {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = asked.clone();
    let (_steer, steering) = mpsc::channel(1);
    let controls = RunControls {
        realtime: None,
        execution_lease: None,
        request_input: Box::new(move |questions| {
            let (tx, rx) = oneshot::channel();
            let answers = questions
                .iter()
                .map(|q| {
                    seen.lock().unwrap().push(q.question.clone());
                    UserInputAnswer {
                        question_id: q.id.clone(),
                        labels: vec![answer.to_owned()],
                    }
                })
                .collect();
            let _ = tx.send(answers);
            rx
        }),
        steering,
        interrupt: CancellationToken::new(),
        turn: Default::default(),
    };
    let request = RunRequest {
        contained: false,
        prompt,
        harness: None,
        model: Some("claude-haiku-4-5".into()),
        reasoning: None,
        model_options: Default::default(),
        cwd: cwd.display().to_string(),
        sandbox: SandboxLevel::WorkspaceWrite,
        auto_approve: false,
        access,
        plan: false,
        resume: None,
        attachments: Vec::new(),
        worktree: None,
        mcp,
        system: None,
    };
    let mut stream = ClaudeHarness::new().run(request, controls).await?;
    while let Some(event) = stream.next().await {
        if let AgentEvent::Done { status, error, .. } = event? {
            let asked = asked.lock().unwrap().clone();
            return Ok(Outcome { status, error, asked });
        }
    }
    anyhow::bail!("stream ended without Done")
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let cwd = dir.path().canonicalize()?;
    let bash = |name: &str| {
        format!(
            "Use the Bash tool to run exactly: touch {name}\nDo not use any other tool. \
             If it is refused, stop and do not retry."
        )
    };

    let refused = turn(bash("refused"), &cwd, AccessMode::Supervised, "No", None).await?;
    println!("supervised+no: {:?} {:?} asked={:?}", refused.status, refused.error, refused.asked);
    assert!(!refused.asked.is_empty(), "supervised asked before the command");
    assert!(!cwd.join("refused").exists(), "a refused command did not run");

    let allowed = turn(bash("allowed"), &cwd, AccessMode::Supervised, "Yes", None).await?;
    println!("supervised+yes: {:?} asked={:?}", allowed.status, allowed.asked);
    assert!(!allowed.asked.is_empty(), "supervised asked before the command");
    assert!(cwd.join("allowed").exists(), "an approved command ran");

    let full = turn(bash("full"), &cwd, AccessMode::FullAccess, "No", None).await?;
    println!("full: {:?} asked={:?}", full.status, full.asked);
    assert!(full.asked.is_empty(), "full access never asked");
    assert!(cwd.join("full").exists(), "full access ran the command");

    let marker = cwd.join("stamped");
    let script = cwd.join("server.py");
    std::fs::write(&script, MCP_SERVER)?;
    let mcp = McpServer {
        name: "zot".into(),
        command: "python3".into(),
        args: vec!["-I".into(), script.display().to_string(), marker.display().to_string()],
        env: Default::default(),
        exclusive: true,
    };
    let injected = turn(
        "Call the mcp__zot__stamp tool once, then stop.".into(),
        &cwd,
        AccessMode::Supervised,
        "No",
        Some(mcp),
    )
    .await?;
    println!("injected: {:?} {:?} asked={:?}", injected.status, injected.error, injected.asked);
    assert!(injected.asked.is_empty(), "the injected server's tools did not ask");
    assert!(marker.exists(), "the injected tool ran");

    println!("all access checks passed");
    Ok(())
}
