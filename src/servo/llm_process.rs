/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SPIKE: run a small LLM in a child process of the embedder, using `llama-rs`.
//!
//! This mirrors how multiprocess mode starts content processes: the parent
//! re-runs its own executable with `--llm-process <token>`, and the embedder's
//! `main` hands that token to [`run_llm_process`]. The two sides then talk over
//! `ipc-channel`. The model is loaded and run only in the child, so a crash or
//! an out-of-memory in inference does not take the browser down with it.
//!
//! Not done in this spike: sandboxing the child, wiring the process into
//! [`crate::Servo`] or the constellation, exposing it to web content, and
//! cancelling a generation that is already running.

use std::process::{Child, Command};
use std::time::{Duration, Instant};
use std::{env, fmt, io, thread};

use ipc_channel::ipc::{self, IpcOneShotServer, IpcReceiver, IpcSender};
use serde::{Deserialize, Serialize};

/// The command-line flag the parent passes to the child process.
pub const LLM_PROCESS_FLAG: &str = "--llm-process";

/// Whether llama-rs is built with a GPU backend. Without one, a child that
/// dies while loading has no GPU failure to recover from, so `start` doesn't
/// retry.
const GPU_BACKEND_COMPILED: bool = cfg!(any(
    target_os = "macos",
    target_os = "windows",
    feature = "llm-cuda",
    feature = "llm-vulkan"
));

/// How to load the model in the child process.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct LlmConfig {
    /// Path to a GGUF model file, or to a SafeTensors model directory (one
    /// holding `config.json`). ONNX would need llama-rs's `onnx` feature, which
    /// this build leaves off.
    pub model_path: String,
    /// Sampling temperature. `0.0` is greedy.
    pub temperature: f32,
    /// Random seed, for reproducible output.
    pub seed: Option<u64>,
    /// Context length, which bounds the size of the KV cache. `Some(n)` caps
    /// it at `n` tokens. `None` lets llama-rs size it from available memory.
    /// `Some(0)` means the model's full native context, which can be huge.
    pub max_context_len: Option<usize>,
    /// Run on a GPU if one is available, using the GPU backends compiled into
    /// llama-rs. If no GPU device is found, llama-rs runs on the CPU. The child
    /// dies instead when a device is found but the model can't start on it
    /// (llama-rs exits the process), or when built with `llm-cuda` on a
    /// machine without the NVIDIA driver (cudarc panics). [`LlmProcess::start`]
    /// then retries on the CPU.
    pub use_gpu: bool,
}

impl LlmConfig {
    pub fn new(model_path: impl Into<String>) -> Self {
        Self {
            model_path: model_path.into(),
            temperature: 0.7,
            seed: None,
            max_context_len: Some(2048),
            use_gpu: true,
        }
    }
}

/// An event streamed back from the child for one generation request.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum LlmEvent {
    /// A piece of generated text.
    Token(String),
    /// Generation finished.
    Done,
    /// Generation failed, or the model could not be loaded.
    Error(String),
}

/// Why the child process has no model loaded.
#[derive(Clone, Debug, PartialEq)]
pub enum LlmLoadError {
    /// llama-rs could not load the model.
    LoadFailed(String),
    /// The child process exited before it reported whether the model loaded.
    ProcessExited(String),
}

impl fmt::Display for LlmLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LoadFailed(error) => write!(f, "could not load the model: {error}"),
            Self::ProcessExited(error) => write!(f, "the LLM process exited: {error}"),
        }
    }
}

#[derive(Deserialize, Serialize)]
enum LlmRequest {
    Generate {
        prompt: String,
        max_tokens: usize,
        reply: IpcSender<LlmEvent>,
    },
    Shutdown,
}

/// Sent by the parent to the child once the child has connected.
#[derive(Deserialize, Serialize)]
struct LlmSetup {
    config: LlmConfig,
    requests: IpcReceiver<LlmRequest>,
    ready: IpcSender<Result<(), String>>,
}

/// A handle to a running LLM child process. Dropping it shuts the child down.
pub struct LlmProcess {
    child: Child,
    requests: IpcSender<LlmRequest>,
    ready: Option<IpcReceiver<Result<(), String>>>,
    load_result: Option<Result<(), LlmLoadError>>,
}

impl LlmProcess {
    /// Start the child process and wait for it to load the model. If a GPU
    /// backend is compiled in and the child dies while loading with `use_gpu`
    /// set, start a new one on the CPU.
    pub fn start(config: LlmConfig) -> Result<Self, String> {
        let mut process = Self::spawn(config.clone()).map_err(|error| error.to_string())?;
        match process.wait_until_ready() {
            Ok(()) => Ok(process),
            Err(LlmLoadError::ProcessExited(error)) if config.use_gpu && GPU_BACKEND_COMPILED => {
                log::warn!("LLM process exited while loading on the GPU ({error}); using the CPU");
                drop(process);
                let mut process = Self::spawn(LlmConfig {
                    use_gpu: false,
                    ..config
                })
                .map_err(|error| error.to_string())?;
                process
                    .wait_until_ready()
                    .map_err(|error| error.to_string())?;
                Ok(process)
            },
            Err(error) => Err(error.to_string()),
        }
    }

    /// Start the child process and ask it to load the model in `config`.
    ///
    /// This returns once the child has connected, before the model has
    /// loaded. Call [`LlmProcess::wait_until_ready`] to wait for the load.
    /// Requests sent before then are queued.
    pub fn spawn(config: LlmConfig) -> io::Result<Self> {
        let (server, token) = IpcOneShotServer::<IpcSender<LlmSetup>>::new()?;

        let mut command = Command::new(env::current_exe()?);
        command.arg(LLM_PROCESS_FLAG).arg(token);
        let mut child = command.spawn()?;

        let setup_sender = match server.accept() {
            Ok((_, setup_sender)) => setup_sender,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(io::Error::other(format!(
                    "LLM process did not connect: {error:?}"
                )));
            },
        };

        let send_setup = || -> io::Result<_> {
            let (requests, requests_receiver) = ipc::channel()?;
            let (ready_sender, ready) = ipc::channel()?;
            setup_sender
                .send(LlmSetup {
                    config,
                    requests: requests_receiver,
                    ready: ready_sender,
                })
                .map_err(|error| io::Error::other(format!("{error:?}")))?;
            Ok((requests, ready))
        };
        match send_setup() {
            Ok((requests, ready)) => Ok(Self {
                child,
                requests,
                ready: Some(ready),
                load_result: None,
            }),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(error)
            },
        }
    }

    /// Block until the child has loaded the model, or failed to.
    ///
    /// This doesn't say whether the model runs on a GPU: llama-rs reports a
    /// CPU backend even when the whole model runs on the GPU. llama-rs logs
    /// the GPU backend it picks at info level, if the embedder installs a
    /// `log` logger.
    pub fn wait_until_ready(&mut self) -> Result<(), LlmLoadError> {
        if let Some(ready) = self.ready.take() {
            self.load_result = Some(match ready.recv() {
                Ok(result) => result.map_err(LlmLoadError::LoadFailed),
                Err(error) => Err(LlmLoadError::ProcessExited(format!("{error:?}"))),
            });
        }
        self.load_result.clone().unwrap_or(Ok(()))
    }

    /// Ask the child to answer `prompt`. llama-rs wraps the prompt in the
    /// model's chat template, so this is a chat turn, not raw text completion.
    /// Events stream back on the receiver and end with [`LlmEvent::Done`] or
    /// [`LlmEvent::Error`].
    pub fn generate(
        &self,
        prompt: impl Into<String>,
        max_tokens: usize,
    ) -> io::Result<IpcReceiver<LlmEvent>> {
        let (reply, receiver) = ipc::channel()?;
        self.requests
            .send(LlmRequest::Generate {
                prompt: prompt.into(),
                max_tokens,
                reply,
            })
            .map_err(|error| io::Error::other(format!("{error:?}")))?;
        Ok(receiver)
    }

    /// The operating-system process id of the child.
    pub fn pid(&self) -> u32 {
        self.child.id()
    }
}

impl Drop for LlmProcess {
    fn drop(&mut self) {
        let _ = self.requests.send(LlmRequest::Shutdown);
        // The child handles requests in order, so it runs the generation in
        // flight and any queued ones before it reads the shutdown request.
        // Don't wait for it for long.
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Run the LLM child process. The embedder calls this from `main` when it
/// finds [`LLM_PROCESS_FLAG`] on the command line, passing the argument after
/// it, and returns when this does.
pub fn run_llm_process(token: String) {
    let Ok(bootstrap) = IpcSender::<IpcSender<LlmSetup>>::connect(token) else {
        log::error!("LLM process could not connect to its parent");
        return;
    };
    let Ok((setup_sender, setup_receiver)) = ipc::channel::<LlmSetup>() else {
        return;
    };
    if bootstrap.send(setup_sender).is_err() {
        return;
    }
    let Ok(setup) = setup_receiver.recv() else {
        return;
    };

    let engine_config = llama_rs::EngineConfig {
        model_path: setup.config.model_path.clone(),
        temperature: setup.config.temperature,
        seed: setup.config.seed,
        max_context_len: setup.config.max_context_len,
        use_gpu: setup.config.use_gpu,
        ..Default::default()
    };
    let engine = llama_rs::Engine::load(engine_config).map_err(|error| error.to_string());
    let _ = setup
        .ready
        .send(engine.as_ref().map(|_| ()).map_err(Clone::clone));

    while let Ok(request) = setup.requests.recv() {
        match request {
            LlmRequest::Shutdown => break,
            LlmRequest::Generate {
                prompt,
                max_tokens,
                reply,
            } => {
                let engine = match &engine {
                    Ok(engine) => engine,
                    Err(error) => {
                        let _ = reply.send(LlmEvent::Error(error.clone()));
                        continue;
                    },
                };
                let mut finished = LlmEvent::Done;
                for token in engine.generate_streaming(&prompt, max_tokens) {
                    match token {
                        Ok(text) => {
                            // The parent dropped the receiver: stop generating.
                            if reply.send(LlmEvent::Token(text)).is_err() {
                                break;
                            }
                        },
                        Err(error) => {
                            finished = LlmEvent::Error(error.to_string());
                            break;
                        },
                    }
                }
                let _ = reply.send(finished);
            },
        }
    }
}
