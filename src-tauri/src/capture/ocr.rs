//! OCR 识别

use crate::error::AppResult;

/// OCR 结果
pub struct OCRResult {
    pub text: String,
    pub confidence: f32,
}

/// OCR 引擎
pub struct OCREngine;

impl OCREngine {
    /// 从屏幕选区识别
    pub async fn recognize_from_screen() -> AppResult<OCRResult> {
        // TODO: 实现 Windows OCR
        Ok(OCRResult {
            text: String::new(),
            confidence: 0.0,
        })
    }

    /// 从图片文件识别
    pub async fn recognize_from_file(_path: &str) -> AppResult<OCRResult> {
        // TODO: 实现
        Ok(OCRResult {
            text: String::new(),
            confidence: 0.0,
        })
    }
}

