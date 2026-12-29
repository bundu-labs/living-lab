//! One run in one sandbox: start a container that has no internet, run the test in it, take what it
//! printed, destroy it. The object is used once and holds nothing afterwards.

use std::time::Duration;

use futures_util::future::{Either, select};
use serde::{Deserialize, Serialize};
use worker::js_sys::{Array, Function, Promise, Reflect, Uint8Array};
use worker::wasm_bindgen::{JsCast, JsValue};
use worker::wasm_bindgen_futures::JsFuture;
use worker::{
    Container, ContainerStartupOptions, Delay, DurableObject, Env, Error, Request, Response,
    Result, State, durable_object,
};

/// The longest a test may take, the sandbox's start included.
const LONGEST: Duration = Duration::from_secs(60);
/// The most output that is kept, in bytes.
const MOST: u32 = 64 * 1024;

/// What a test printed and how it ended.
#[derive(Serialize, Deserialize)]
pub struct Outcome {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Outcome {
    pub fn failed(why: &str) -> Self {
        Self {
            exit_code: None,
            stdout: String::new(),
            stderr: why.into(),
        }
    }
}

/// The object that owns one container.
#[durable_object]
pub struct Sandbox {
    state: State,
}

impl DurableObject for Sandbox {
    fn new(state: State, _env: Env) -> Self {
        Self { state }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let command: Vec<String> = req.json().await?;
        let container = self
            .state
            .container()
            .ok_or_else(|| Error::from("no container is attached"))?;
        if container.running() {
            return Err("a sandbox is used once".into());
        }
        // The image's own command waits 90 seconds and ends, for when nothing is left to stop it.
        let mut options = ContainerStartupOptions::new();
        options.enable_internet(false);
        container.start(Some(options))?;

        let test = Box::pin(exec(&container, &command));
        let outcome = match select(test, Box::pin(Delay::from(LONGEST))).await {
            Either::Left((outcome, _)) => outcome,
            Either::Right(_) => Ok(Outcome::failed("Stopped: the test took over a minute.")),
        };
        // Before the answer, and whatever the outcome: a stopped container costs nothing.
        container.destroy(None).await?;
        Response::from_json(&outcome?)
    }
}

/// `container.exec(command)` and its output. workers-rs 0.10 has no method for it yet, so this calls
/// the one Cloudflare documents.
async fn exec(container: &Container, command: &[String]) -> Result<Outcome> {
    let arguments: Array = command.iter().map(|a| JsValue::from_str(a)).collect();
    let process = call(container.as_ref(), "exec", &arguments).await?;
    let output = call(&process, "output", &JsValue::UNDEFINED).await?;
    let text = |name: &str| -> Result<String> {
        let bytes = Uint8Array::new(&Reflect::get(&output, &name.into())?);
        let kept = bytes.subarray(0, bytes.length().min(MOST)).to_vec();
        Ok(String::from_utf8_lossy(&kept).into_owned())
    };
    #[allow(clippy::cast_possible_truncation)]
    let exit_code = Reflect::get(&output, &"exitCode".into())?
        .as_f64()
        .map(|code| code as i32);
    Ok(Outcome {
        exit_code,
        stdout: text("stdout")?,
        stderr: text("stderr")?,
    })
}

/// Calls a method that returns a promise, and waits for it.
async fn call(on: &JsValue, method: &str, argument: &JsValue) -> Result<JsValue> {
    let function: Function = Reflect::get(on, &method.into())?.dyn_into()?;
    let promise: Promise = function.call1(on, argument)?.dyn_into()?;
    Ok(JsFuture::from(promise).await?)
}
