use crate::agent_card::AgentCard;
use crate::tenant::DelegationContext;
use iaml_core::{EdgeParser, Lane};
use iatp_transport::{AutoHandler, AutoRouter, BoxFuture};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// A2A v1.0.0 SCREAMING_SNAKE_CASE TaskState enum
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum TaskState {
    #[serde(rename = "TASK_STATE_UNSPECIFIED")]
    Unspecified,
    #[serde(rename = "TASK_STATE_SUBMITTED")]
    Submitted,
    #[serde(rename = "TASK_STATE_WORKING")]
    Working,
    #[serde(rename = "TASK_STATE_INPUT_REQUIRED")]
    InputRequired,
    #[serde(rename = "TASK_STATE_AUTH_REQUIRED")]
    AuthRequired,
    #[serde(rename = "TASK_STATE_COMPLETED")]
    Completed,
    #[serde(rename = "TASK_STATE_FAILED")]
    Failed,
    #[serde(rename = "TASK_STATE_CANCELED")]
    Canceled,
    #[serde(rename = "TASK_STATE_REJECTED")]
    Rejected,
}

/// A2A v1.0.0 Role enum
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Role {
    #[serde(rename = "ROLE_USER")]
    User,
    #[serde(rename = "ROLE_AGENT")]
    Agent,
}

/// A2A v1.0.0 unified Part (replaces legacy v0.3 TextPart/FilePart/DataPart wrappers)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_type: Option<String>,
}

/// A2A v1.0.0 Message
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub message_id: String,
    pub role: Role,
    pub parts: Vec<Part>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
}

/// A2A v1.0.0 Artifact (task output deliverable)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    pub artifact_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub parts: Vec<Part>,
}

/// A2A v1.0.0 TaskStatus
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskStatus {
    pub state: TaskState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Message>,
}

/// A2A v1.0.0 Task unit of work
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub context_id: String,
    pub status: TaskStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub artifacts: Vec<Artifact>,
}

/// Encodes an A2A `SendMessage` request into IaML wire segments:
/// - `:Ia.auto.a2a.SendMessage` -> empty routing header
/// - `:Ia.eCon.a2a.ctx`         -> DelegationContext JSON
/// - `:Ia.eHum.a2a.message`     -> Quarantined Message payload
pub fn encode_send_message(ctx: &DelegationContext, msg: &Message) -> Result<Vec<u8>, serde_json::Error> {
    let ctx_bytes = serde_json::to_vec(ctx)?;
    let msg_bytes = serde_json::to_vec(msg)?;

    let mut out = Vec::with_capacity(ctx_bytes.len() + msg_bytes.len() + 96);
    append_segment(&mut out, b":Ia.auto.a2a.SendMessage", &[]);
    append_segment(&mut out, b":Ia.eCon.a2a.ctx", &ctx_bytes);
    append_segment(&mut out, b":Ia.eHum.a2a.message", &msg_bytes);
    Ok(out)
}

/// Encodes a completed/updated `Task` into IaML wire segments, isolating `artifacts`
/// inside `:Ia.eHum.a2a.artifact` so remote agent outputs remain quarantined.
pub fn encode_task_response(task: &Task) -> Result<Vec<u8>, serde_json::Error> {
    let status_meta = serde_json::json!({
        "id": task.id,
        "contextId": task.context_id,
        "state": task.status.state,
    });
    let mut out = Vec::with_capacity(256);
    append_segment(
        &mut out,
        b":Ia.eCon.a2a.task_status",
        &serde_json::to_vec(&status_meta)?,
    );

    if let Some(ref msg) = task.status.message {
        append_segment(
            &mut out,
            b":Ia.eHum.a2a.status_message",
            &serde_json::to_vec(msg)?,
        );
    }

    for artifact in &task.artifacts {
        append_segment(
            &mut out,
            b":Ia.eHum.a2a.artifact",
            &serde_json::to_vec(artifact)?,
        );
    }
    Ok(out)
}

/// Trait implemented by an A2A v1.0.0 remote agent hosted on IATP port 57027
pub trait A2aV1Agent: Send + Sync + 'static {
    fn agent_card(&self) -> &AgentCard;
    fn send_message<'a>(
        &'a self,
        ctx: DelegationContext,
        message: Message,
    ) -> BoxFuture<'a, Result<Task, String>>;
}

/// Mounts an `A2aV1Agent` onto `iatp-transport`'s `AutoRouter`
pub struct A2aV1RouterBridge<A: A2aV1Agent> {
    agent: Arc<A>,
}

impl<A: A2aV1Agent> A2aV1RouterBridge<A> {
    pub fn new(agent: A) -> Self {
        Self {
            agent: Arc::new(agent),
        }
    }

    pub fn mount_onto(&self, router: &mut AutoRouter) {
        router.register(
            b"a2a.card",
            AgentCardRoute {
                agent: Arc::clone(&self.agent),
            },
        );
        router.register(
            b"a2a.SendMessage",
            SendMessageRoute {
                agent: Arc::clone(&self.agent),
            },
        );
    }
}

struct AgentCardRoute<A: A2aV1Agent> {
    agent: Arc<A>,
}

impl<A: A2aV1Agent> AutoHandler for AgentCardRoute<A> {
    fn handle<'a>(&'a self, _spans: &'a [iaml_core::LaneSpan<'a>]) -> BoxFuture<'a, Result<Vec<u8>, String>> {
        Box::pin(async move {
            let card_bytes = serde_json::to_vec(self.agent.agent_card()).map_err(|e| e.to_string())?;
            let mut out = Vec::with_capacity(card_bytes.len() + 32);
            append_segment(&mut out, b":Ia.Identity.a2a.card", &card_bytes);
            Ok(out)
        })
    }
}

struct SendMessageRoute<A: A2aV1Agent> {
    agent: Arc<A>,
}

impl<A: A2aV1Agent> AutoHandler for SendMessageRoute<A> {
    fn handle<'a>(&'a self, spans: &'a [iaml_core::LaneSpan<'a>]) -> BoxFuture<'a, Result<Vec<u8>, String>> {
        Box::pin(async move {
            let mut ctx_bytes: Option<&[u8]> = None;
            let mut msg_bytes: Option<&[u8]> = None;

            for span in spans {
                match (span.lane, span.tag_key) {
                    (Lane::Control, b"a2a.ctx") => ctx_bytes = Some(span.payload),
                    (Lane::Human, b"a2a.message") => msg_bytes = Some(span.payload),
                    _ => {}
                }
            }

            let ctx: DelegationContext = serde_json::from_slice(
                ctx_bytes.ok_or_else(|| "Missing :Ia.eCon.a2a.ctx".to_string())?,
            )
            .map_err(|e| e.to_string())?;
            ctx.validate()?;

            let msg: Message = serde_json::from_slice(
                msg_bytes.ok_or_else(|| "Missing :Ia.eHum.a2a.message".to_string())?,
            )
            .map_err(|e| e.to_string())?;

            let task = self.agent.send_message(ctx, msg).await?;
            encode_task_response(&task).map_err(|e| e.to_string())
        })
    }
}

/// Helper to decode an `AgentCard` from an `:Ia.Identity.a2a.card` response frame
pub fn decode_agent_card(wire_bytes: &[u8]) -> Result<AgentCard, String> {
    let parser = EdgeParser::new(true);
    for item in parser.scan(wire_bytes) {
        let span = item.map_err(|e| format!("IaML scan error: {:?}", e))?;
        if span.lane == Lane::Identity && span.tag_key == b"a2a.card" {
            return serde_json::from_slice(span.payload).map_err(|e| e.to_string());
        }
    }
    Err("Missing :Ia.Identity.a2a.card span".to_string())
}

#[inline]
pub(crate) fn append_segment(buf: &mut Vec<u8>, tag: &[u8], payload: &[u8]) {
    buf.extend_from_slice(&(tag.len() as u16).to_be_bytes());
    buf.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    buf.extend_from_slice(tag);
    buf.extend_from_slice(payload);
}