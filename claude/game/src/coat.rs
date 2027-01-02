use wgpu::{Device, Features, TextureFormat};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Coat {
    Desk,
    Phone,
    Plain,
}

pub enum Use {
    Cover,
    Relief,
    Paint,
}

impl Coat {
    pub fn of(device: &Device) -> Coat {
        Coat::among(device.features())
    }

    pub fn among(features: Features) -> Coat {
        let phone = features.contains(Features::TEXTURE_COMPRESSION_ASTC);
        if phone && cfg!(target_arch = "wasm32") {
            Coat::Phone
        } else if features.contains(Features::TEXTURE_COMPRESSION_BC) {
            Coat::Desk
        } else if phone {
            Coat::Phone
        } else {
            Coat::Plain
        }
    }

    pub fn kept(self, name: &str) -> Result<Vec<u8>, String> {
        let path = crate::assets::folder().join(format!("cache/{name}_{}.bin", self.name()));
        crate::host::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))
    }

    pub fn packed(self) -> bool {
        self == Coat::Desk
    }

    pub fn name(self) -> &'static str {
        match self {
            Coat::Desk => "packed",
            Coat::Phone => "phone",
            Coat::Plain => "plain",
        }
    }

    pub fn pared(self) -> u32 {
        (self == Coat::Phone) as u32
    }

    pub fn format(self, used: Use) -> TextureFormat {
        use wgpu::{AstcBlock::B4x4, AstcChannel};
        let phone = |channel| TextureFormat::Astc { block: B4x4, channel };
        match (self, used) {
            (Coat::Desk, Use::Cover) => TextureFormat::Bc3RgbaUnormSrgb,
            (Coat::Desk, Use::Relief) => TextureFormat::Bc5RgUnorm,
            (Coat::Desk, Use::Paint) => TextureFormat::Bc1RgbaUnormSrgb,
            (Coat::Phone, Use::Relief) => phone(AstcChannel::Unorm),
            (Coat::Phone, _) => phone(AstcChannel::UnormSrgb),
            (Coat::Plain, Use::Relief) => TextureFormat::Rgba8Unorm,
            (Coat::Plain, _) => TextureFormat::Rgba8UnormSrgb,
        }
    }
}
