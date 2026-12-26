//! Private, versioned stdio transport. No socket, polling loop or synchronous I/O on GPUI.
use anyhow::{Context as _, Result, bail};
use async_channel::{Receiver, Sender, bounded};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    env,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
};

#[derive(Serialize, Debug)]
pub struct Request {
    pub v: u8,
    pub id: u64,
    pub action: &'static str,
    pub args: Value,
}

#[derive(Debug, Deserialize)]
pub struct Response {
    pub v: u8,
    pub id: u64,
    #[serde(default)]
    pub data: Value,
    #[serde(default)]
    pub error: String,
    #[serde(default)]
    pub event: String,
}

pub struct Backend {
    tx: Sender<Request>,
}

impl Backend {
    pub fn new() -> (Self, Receiver<Result<Response>>) {
        let (tx, requests) = bounded(8);
        let (responses, rx) = bounded(64);
        thread::spawn(move || {
            if let Err(error) = connect(requests, &responses) {
                let _ = responses.send_blocking(Err(error));
            }
        });
        (Self { tx }, rx)
    }

    pub fn send(&self, id: u64, action: &'static str, args: Value) -> Result<()> {
        self.tx
            .try_send(Request {
                v: 1,
                id,
                action,
                args,
            })
            .map_err(|_| anyhow::anyhow!("后台暂时不可用，请重试连接。"))
    }
}

fn runtime_root() -> Result<PathBuf> {
    let exe = env::current_exe()?;
    let valid = |root: &Path| {
        root.join("functions/launcher/__main__.py").is_file()
            || root.join("FaustService.exe").is_file()
    };
    if let Some(root) = env::var_os("FAUST_ROOT") {
        let root = std::path::absolute(root)?;
        anyhow::ensure!(valid(&root), "FAUST_ROOT 未指向启动器目录。");
        return Ok(root);
    }
    if let Some(root) = exe.parent().filter(|dir| valid(dir)) {
        return Ok(root.to_path_buf());
    }
    // The Cargo binary can live on a separate build drive. Installed copies
    // should never fall back to the original developer's source checkout.
    if exe.file_stem().is_some_and(|s| s == "faust-launcher") {
        let roots = [
            exe.ancestors().nth(3).map(Path::to_owned),
            env::current_dir().ok(),
        ];
        if let Some(root) = roots
            .into_iter()
            .flatten()
            .find(|r| r.join("Cargo.toml").is_file() && valid(r))
        {
            return Ok(root);
        }
    }
    bail!("未找到启动器服务。请完整解压启动器，或设置 FAUST_ROOT。")
}

fn command(root: &Path, service: bool) -> Command {
    let frozen = root.join("FaustService.exe");
    let mut command = if frozen.is_file() {
        let mut cmd = Command::new(frozen);
        if service {
            cmd.arg("--native-service");
        }
        cmd
    } else {
        let local = root.join(if cfg!(windows) {
            ".venv/Scripts/python.exe"
        } else {
            ".venv/bin/python"
        });
        let interpreter = env::var_os("FAUST_PYTHON")
            .map(PathBuf::from)
            .or_else(|| local.is_file().then_some(local))
            .unwrap_or_else(|| PathBuf::from(if cfg!(windows) { "python" } else { "python3" }));
        let mut cmd = Command::new(interpreter);
        cmd.args(["-X", "utf8", "-u"]);
        if service {
            cmd.args(["-m", "functions.launcher"]);
        } else {
            cmd.arg(root.join("main.py"));
        }
        cmd
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    command.current_dir(root);
    command
}

/// Preserve launch shortcuts and the original independent Python windows.
/// They must work even while the main GPUI instance is open.
pub fn legacy_mode() -> Result<Option<i32>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if !args.iter().any(|arg| {
        matches!(
            arg.to_str(),
            Some(
                "--tk-ui"
                    | "--web-ui"
                    | "--launcher-mode"
                    | "--mod-loader-progress"
                    | "--custom-translation-window"
                    | "--mod-manager-window"
                    | "--nyos-window"
                    | "--yisang-workflow"
                    | "--yisang-worker"
                    | "--update-window"
                    | "--native-service"
            )
        )
    }) {
        return Ok(None);
    }
    let status = command(&runtime_root()?, false)
        .args(args)
        .status()
        .context("无法打开兼容模式")?;
    Ok(Some(status.code().unwrap_or(1)))
}

fn connect(requests: Receiver<Request>, responses: &Sender<Result<Response>>) -> Result<()> {
    let root = runtime_root()?;
    let mut command = command(&root, true);
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(if cfg!(debug_assertions) {
            Stdio::inherit()
        } else {
            Stdio::null()
        })
        .spawn()
        .context("无法启动后台服务，请检查 Python 和运行依赖。")?;
    let mut input = child.stdin.take().context("无法连接服务输入")?;
    let out = child.stdout.take().context("无法连接服务输出")?;
    let writer = requests.clone();
    thread::spawn(move || {
        while let Ok(request) = writer.recv_blocking() {
            let Ok(mut line) = serde_json::to_vec(&request) else {
                break;
            };
            line.push(b'\n');
            if input.write_all(&line).is_err() {
                break;
            }
        }
        // Dropping the descriptor tells the worker to finish and unload plugins.
    });
    let read = read_responses(BufReader::new(out), responses);
    requests.close();
    let status = child.wait()?;
    read?;
    if !responses.is_closed() {
        bail!("后台服务已退出（{status}）。请检查 Python 环境。");
    }
    Ok(())
}

fn read_responses(stream: impl BufRead, responses: &Sender<Result<Response>>) -> Result<()> {
    for line in stream.lines() {
        let msg: Response = serde_json::from_str(&line?).context("后台返回格式错误")?;
        if msg.v != 1 {
            bail!("桌面客户端与后台版本不一致。");
        }
        if responses.send_blocking(Ok(msg)).is_err() {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_version_mismatch() {
        let (tx, _rx) = bounded(1);
        assert!(read_responses(&br#"{"id":1,"v":2}"#[..], &tx).is_err());
    }

    #[test]
    fn frame_preserves_unicode_and_escaped_newlines() {
        let (tx, rx) = bounded(1);
        let input = r#"{"id":32,"v":1,"data":{"message":"开始\n处理"}}"#;
        read_responses(input.as_bytes(), &tx).unwrap();
        assert_eq!(
            rx.try_recv().unwrap().unwrap().data["message"],
            "开始\n处理"
        );
    }
}
