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
use std::{env, io, thread};

use ipc_channel::ipc::{self, IpcOneShotServer, IpcReceiver, IpcSender};
use serde::{Deserialize, Serialize};

/// The command-line flag the parent passes to the child process.
pub const LLM_PROCESS_FLAG: &str = "--llm-process";

/// How to load the model in the child process.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct LlmConfig {
    /// Path to a GGUF (or ONNX) model file on disk.
    pub model_path: String,
    /// Sampling temperature. `0.0` is greedy.
    pub temperature: f32,
    /// Random seed, for reproducible output.
    pub seed: Option<u64>,
    /// Cap on the context length, which bounds the size of the KV cache.
    pub max_context_len: Option<usize>,
    /// Run on a GPU if one is available. llama-rs tries the GPU backends
    /// compiled in (CUDA, Metal, DX12, Vulkan, in that order) and falls back
    /// to the CPU if none of them starts.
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

#[derive(Deserialize, Serialize)]
enum LlmRequest {
    Generate {
        prompt: String,
        max_tokens: usize,
        use_chat_template: bool,
        reply: IpcSender<LlmEvent>,
    },
    Shutdown,
}

/// Sent by the parent to the child once the child has connected.
#[derive(Deserialize, Serialize)]
struct LlmSetup {
    config: LlmConfig,
    requests: IpcReceiver<LlmRequest>,
    ready: IpcSender<Result<String, String>>,
}

/// A handle to a running LLM child process. Dropping it shuts the child down.
pub struct LlmProcess {
    child: Child,
    requests: IpcSender<LlmRequest>,
    ready: Option<IpcReceiver<Result<String, String>>>,
    backend: Option<String>,
}

impl LlmProcess {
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

        let (requests, requests_receiver) = ipc::channel()?;
        let (ready_sender, ready) = ipc::channel()?;
        setup_sender
            .send(LlmSetup {
                config,
                requests: requests_receiver,
                ready: ready_sender,
            })
            .map_err(|error| io::Error::other(format!("{error:?}")))?;

        Ok(Self {
            child,
            requests,
            ready: Some(ready),
            backend: None,
        })
    }

    /// Block until the child has loaded the model, or failed to. On success,
    /// returns the name of the backend the model runs on, such as `"cpu"`.
    pub fn wait_until_ready(&mut self) -> Result<String, String> {
        if let Some(ready) = self.ready.take() {
            let backend = ready
                .recv()
                .map_err(|error| format!("LLM process went away: {error:?}"))??;
            self.backend = Some(backend);
        }
        self.backend
            .clone()
            .ok_or_else(|| "LLM process failed to load its model".into())
    }

    /// Ask the child to complete `prompt`. Events stream back on the receiver
    /// and end with [`LlmEvent::Done`] or [`LlmEvent::Error`].
    pub fn generate(
        &self,
        prompt: impl Into<String>,
        max_tokens: usize,
        use_chat_template: bool,
    ) -> io::Result<IpcReceiver<LlmEvent>> {
        let (reply, receiver) = ipc::channel()?;
        self.requests
            .send(LlmRequest::Generate {
                prompt: prompt.into(),
                max_tokens,
                use_chat_template,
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
        // The child finishes any generation in flight before it reads the
        // shutdown request, so don't wait for it for long.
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
    let _ = setup.ready.send(
        engine
            .as_ref()
            .map(|engine| engine.backend().name().to_owned())
            .map_err(Clone::clone),
    );

    while let Ok(request) = setup.requests.recv() {
        match request {
            LlmRequest::Shutdown => break,
            LlmRequest::Generate {
                prompt,
                max_tokens,
                use_chat_template,
                reply,
            } => {
                let engine = match &engine {
                    Ok(engine) => engine,
                    Err(error) => {
                        let _ = reply.send(LlmEvent::Error(error.clone()));
                        continue;
                    },
                };
                let prompt = if use_chat_template {
                    engine.chat_template().wrap_prompt(&prompt)
                } else {
                    prompt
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
