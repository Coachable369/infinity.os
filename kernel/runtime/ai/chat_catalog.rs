// Shared production model metadata; included by runtime and native UI preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChatModel {
    pub id: ModelId,
    pub name: &'static [u8],
    pub description: &'static [u8],
}

// Specialist modes retain native authorization and dispatch to their own engines.
pub const BONSAI_MODEL: ChatModel = ChatModel {
    id: BONSAI_MODEL_ID,
    name: b"Bonsai 2 27B (Coding)",
    description: b"Coding only - native editor source generation, updates and repair",
};

pub const CHAT_MODELS: [ChatModel; 7] = [
    ChatModel {
        id: SYSTEM_ASSISTANT_MODEL_ID,
        name: b"Infinity Dialogue v1",
        description: b"Local conversational reasoning",
    },
    ChatModel {
        id: CREATIVE_MODEL_ID,
        name: b"Infinity Creative v1",
        description: b"Local creative conversation",
    },
    ChatModel {
        id: INTENT_ASSISTANT_MODEL_ID,
        name: b"Local Intent v1",
        description: b"Typed operation classification",
    },
    ChatModel {
        id: HERMES_MODEL_ID,
        name: b"Hermes 3 Llama 3.2 3B",
        description: b"Primary local intent/tools - Q4_K_M - 4K context",
    },
    BONSAI_MODEL,
    ChatModel {
        id: IMAGE_MODEL_ID,
        name: b"SDXL-Lightning (Images)",
        description: b"Local image generation - saves to your Documents folder",
    },
    ChatModel {id:CODER_MODEL_ID,name:b"Qwen Coder 7B (Fast)",description:b"Default local coding model - source, updates and repair"},
];
