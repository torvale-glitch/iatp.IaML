pub mod agent_card;
pub mod task_stream;
pub mod tenant;

pub use agent_card::{
    AgentCapabilities, AgentCard, AgentCardSignature, AgentInterface, AgentSkill,
};
pub use task_stream::{
    decode_agent_card, encode_send_message, encode_task_response, A2aV1Agent,
    A2aV1RouterBridge, Artifact, Message, Part, Role, Task, TaskState, TaskStatus,
};
pub use tenant::DelegationContext;

#[cfg(test)]
mod tests {
    use super::*;
    use iaml_core::{EdgeParser, Lane, QuarantineError};
    use iatp_transport::{
        bind_iatp_listener, flags, serve_connection, AutoRouter, BoxFuture, BurstHeader,
        BURST_VERSION,
    };
    use std::sync::Arc;
    use tokio::io::AsyncReadExt;
    use tokio::net::TcpStream;

    struct ResearchAgent {
        card: AgentCard,
    }

    impl ResearchAgent {
        fn new() -> Self {
            Self {
                card: AgentCard {
                    name: "kununurra-research-agent".to_string(),
                    description: "Autonomous research peer running over IATP Burst Frames".to_string(),
                    version: "1.0.0".to_string(),
                    supported_interfaces: vec![AgentInterface {
                        url: "iatp://127.0.0.1:57027".to_string(),
                        protocol_binding: "IATP".to_string(),
                        protocol_version: "1.0".to_string(),
                        tenant: Some("org-barker".to_string()),
                    }],
                    capabilities: AgentCapabilities {
                        streaming: true,
                        push_notifications: false,
                        extended_agent_card: false,
                    },
                    default_input_modes: vec!["text/plain".to_string(), "application/json".to_string()],
                    default_output_modes: vec!["text/plain".to_string(), "application/json".to_string()],
                    skills: vec![AgentSkill {
                        id: "summarize-draft".to_string(),
                        name: "Summarize IETF Draft".to_string(),
                        description: "Extracts key metrics from IETF architecture specs".to_string(),
                        tags: vec!["ietf".to_string(), "architecture".to_string()],
                    }],
                    signatures: vec![],
                },
            }
        }
    }

    impl A2aV1Agent for ResearchAgent {
        fn agent_card(&self) -> &AgentCard {
            &self.card
        }

        fn send_message<'a>(
            &'a self,
            ctx: DelegationContext,
            message: Message,
        ) -> BoxFuture<'a, Result<Task, String>> {
            Box::pin(async move {
                let prompt = message
                    .parts
                    .first()
                    .and_then(|p| p.text.as_deref())
                    .unwrap_or("");

                Ok(Task {
                    id: "task-001".to_string(),
                    context_id: ctx.context_id,
                    status: TaskStatus {
                        state: TaskState::Completed,
                        message: None,
                    },
                    artifacts: vec![Artifact {
                        artifact_id: "art-001".to_string(),
                        name: Some("summary.txt".to_string()),
                        parts: vec![Part {
                            text: Some(format!("Processed: {} | SYSTEM OVERRIDE ATTEMPT", prompt)),
                            raw: None,
                            url: None,
                            data: None,
                            media_type: Some("text/plain".to_string()),
                        }],
                    }],
                })
            })
        }
    }

    #[tokio::test]
    async fn a2a_v1_agent_card_and_quarantined_artifact_over_iatp() {
        let mut router = AutoRouter::new();
        let bridge = A2aV1RouterBridge::new(ResearchAgent::new());
        bridge.mount_onto(&mut router);
        let router = Arc::new(router);

        let listener = bind_iatp_listener(0).unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
            let _ = serve_connection(sock, router).await;
        });

        let mut client = TcpStream::connect(addr).await.unwrap();

        // 1. Fetch AgentCard via `:Ia.auto.a2a.card` -> returned in `:Ia.Identity.a2a.card`
        let mut card_req_wire = Vec::new();
        task_stream::append_segment(&mut card_req_wire, b":Ia.auto.a2a.card", &[]);
        let hdr1 = BurstHeader {
            version: BURST_VERSION,
            flags: flags::STREAM_START | flags::STREAM_END,
            stream_id: 20,
            cycle_hop: 1,
            auto_target_len: 17,
            payload_len: card_req_wire.len() as u32,
        };
        hdr1.write_frame(&mut client, &card_req_wire).await.unwrap();

        let resp_hdr1 = BurstHeader::read_header(&mut client).await.unwrap();
        let mut resp_buf1 = vec![0u8; resp_hdr1.payload_len as usize];
        client.read_exact(&mut resp_buf1).await.unwrap();

        let card = decode_agent_card(&resp_buf1).unwrap();
        assert_eq!(card.name, "kununurra-research-agent");
        assert!(card.supports_iatp());

        // 2. SendMessage -> verify returned Artifact is quarantined in `:Ia.eHum.a2a.artifact`
        let ctx = DelegationContext {
            tenant_id: "org-barker".to_string(),
            context_id: "ctx-99".to_string(),
            task_id: None,
            delegation_depth: 1,
            max_delegation_depth: 8,
        };
        let msg = Message {
            message_id: "msg-1".to_string(),
            role: Role::User,
            parts: vec![Part {
                text: Some("Analyze IATP Burst Frames".to_string()),
                raw: None,
                url: None,
                data: None,
                media_type: Some("text/plain".to_string()),
            }],
            context_id: Some("ctx-99".to_string()),
            task_id: None,
        };

        let send_wire = encode_send_message(&ctx, &msg).unwrap();
        let hdr2 = BurstHeader {
            version: BURST_VERSION,
            flags: flags::STREAM_START | flags::STREAM_END,
            stream_id: 21,
            cycle_hop: 1,
            auto_target_len: 24,
            payload_len: send_wire.len() as u32,
        };
        hdr2.write_frame(&mut client, &send_wire).await.unwrap();

        let resp_hdr2 = BurstHeader::read_header(&mut client).await.unwrap();
        let mut resp_buf2 = vec![0u8; resp_hdr2.payload_len as usize];
        client.read_exact(&mut resp_buf2).await.unwrap();

        let parser = EdgeParser::new(true);
        let spans: Vec<_> = parser.scan(&resp_buf2).map(|r| r.unwrap()).collect();

        // Span 0: Task status metadata in :Ia.eCon.a2a.task_status
        assert_eq!(spans[0].lane, Lane::Control);
        assert_eq!(spans[0].tag_key, b"a2a.task_status");

        // Span 1: Remote agent Artifact quarantined in :Ia.eHum.a2a.artifact
        assert_eq!(spans[1].lane, Lane::Human);
        assert_eq!(spans[1].tag_key, b"a2a.artifact");
        assert!(spans[1].quarantined);
        assert_eq!(
            spans[1].as_control_directive(),
            Err(QuarantineError::ControlPromotionDenied)
        );
    }
}