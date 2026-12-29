//! Small marks from the deployed Dash, decoded lazily on the UI thread.
use objc2::{AnyThread, rc::Retained};
use objc2_app_kit::NSImage;
use objc2_foundation::NSData;
use std::cell::OnceCell;

#[derive(Clone, Copy)]
pub enum Brand {
    Kairos,
    Voice,
    Comfy,
    Meta,
    Nvidia,
    OpenAI,
    DeepSeek,
    Mistral,
    Qwen,
    Hunyuan,
}

impl Brand {
    pub fn image(self) -> Retained<NSImage> {
        let bytes: &[u8] = match self {
            Self::Kairos => include_bytes!("../assets/brands/kairos.png"),
            Self::Voice => include_bytes!("../assets/brands/kairosvoz.png"),
            Self::Comfy => include_bytes!("../assets/brands/comfyui.png"),
            Self::Meta => include_bytes!("../assets/brands/meta.png"),
            Self::Nvidia => include_bytes!("../assets/brands/nvidia.png"),
            Self::OpenAI => include_bytes!("../assets/brands/openai.png"),
            Self::DeepSeek => include_bytes!("../assets/brands/deepseek.png"),
            Self::Mistral => include_bytes!("../assets/brands/mistral.png"),
            Self::Qwen => include_bytes!("../assets/brands/qwen.png"),
            Self::Hunyuan => include_bytes!("../assets/brands/hunyuan.png"),
        };
        thread_local! {
            static IMAGES:[OnceCell<Retained<NSImage>>;10]=const{[const{OnceCell::new()};10]};
        }
        IMAGES.with(|images| {
            images[self as usize]
                .get_or_init(|| {
                    NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(bytes))
                        .expect("PNG integrado")
                })
                .clone()
        })
    }
}

pub fn for_model(name: &str) -> Option<Brand> {
    let s = name.to_ascii_lowercase();
    use Brand::*;
    [
        (Hunyuan, &["hy4.1", "hunyuan"][..]),
        (DeepSeek, &["deepseek", "deep-seek", "dsv4"]),
        (Mistral, &["mistral", "nemochonk"]),
        (Meta, &["glimmer", "llama"]),
        (Qwen, &["qwen", "cyber-frost-35b"]),
        (OpenAI, &["openai", "chatgpt", "gpt-", "codex"]),
    ]
    .into_iter()
    .find(|(_, keys)| keys.iter().any(|key| s.contains(key)))
    .map(|(brand, _)| brand)
}
