use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

use sha2::{Digest, Sha256};

const FOLDER: &str = "Xenova/multilingual-e5-small";
const ASSETS: [(&str, u64, &str); 4] = [
    (
        "config.json",
        658,
        "cb99455288675345e1a4f411438d5d0adbba5fbd3a67ea4fb03c015433b996c1",
    ),
    (
        "tokenizer.json",
        17_082_730,
        "0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39",
    ),
    (
        "tokenizer_config.json",
        443,
        "a1d6bc8734a6f635dc158508bef000f8e2e5a759c7d92f984b2c86e5ff53425b",
    ),
    (
        "onnx/model_quantized.onnx",
        118_308_185,
        "f80102d3f2a1229f387d3c81909990d8945513e347b0eab049f7de3c6f98c193",
    ),
];

pub fn validated_path(app_data: &Path) -> io::Result<Option<String>> {
    let models = app_data.join("models");
    let assets = models.join(FOLDER);
    if !assets.try_exists()? {
        return Ok(None);
    }
    for directory in [
        &models,
        &models.join("Xenova"),
        &assets,
        &assets.join("onnx"),
    ] {
        if !fs::symlink_metadata(directory)?.file_type().is_dir() {
            return Err(io::Error::other("model directory"));
        }
    }
    for (name, length, sha256) in ASSETS {
        let path = assets.join(name);
        let metadata = fs::symlink_metadata(&path)?;
        if !metadata.file_type().is_file() || metadata.len() != length {
            return Err(io::Error::other("model file"));
        }
        let mut file = File::open(path)?.take(length + 1);
        let mut bytes = [0; 32 * 1024];
        let mut digest = Sha256::new();
        loop {
            let count = file.read(&mut bytes)?;
            if count == 0 {
                break;
            }
            digest.update(&bytes[..count]);
        }
        if hex::encode(digest.finalize()) != sha256 {
            return Err(io::Error::other("model digest"));
        }
    }
    Ok(Some(
        models
            .to_str()
            .ok_or_else(|| io::Error::other("model path"))?
            .to_string(),
    ))
}
