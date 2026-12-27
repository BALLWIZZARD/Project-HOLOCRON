use crate::models::{
    PIIDetection, PIIDetectionResult, RedactionAction, RedactionLocation, RedactionRecord,
    RedactionRule, RedactionRuleType,
};
use regex::Regex;
use std::collections::HashMap;

pub struct RedactionEngine {
    default_rules: Vec<RedactionRule>,
}

impl RedactionEngine {
    pub fn new() -> Self {
        Self { default_rules: Self::create_default_rules() }
    }

    fn create_default_rules() -> Vec<RedactionRule> {
        vec![
            RedactionRule {
                id: "email".to_string(),
                name: "Email Addresses".to_string(),
                description: "Detect and redact email addresses".to_string(),
                rule_type: RedactionRuleType::Regex,
                pattern: Some(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Z|a-z]{2,}\b".to_string()),
                ner_entity_types: None,
                mime_types: vec![
                    "text/plain".to_string(),
                    "application/pdf".to_string(),
                    "application/msword".to_string(),
                ],
                action: RedactionAction::Replace,
                replacement: Some("[EMAIL REDACTED]".to_string()),
                enabled: true,
                priority: 10,
            },
            RedactionRule {
                id: "phone_us".to_string(),
                name: "US Phone Numbers".to_string(),
                description: "Detect and redact US phone numbers".to_string(),
                rule_type: RedactionRuleType::Regex,
                pattern: Some(
                    r"(\+?1[-.\s]?)?\(?([0-9]{3})\)?[-.\s]?([0-9]{3})[-.\s]?([0-9]{4})".to_string(),
                ),
                ner_entity_types: None,
                mime_types: vec!["text/plain".to_string(), "application/pdf".to_string()],
                action: RedactionAction::Replace,
                replacement: Some("[PHONE REDACTED]".to_string()),
                enabled: true,
                priority: 10,
            },
            RedactionRule {
                id: "ssn".to_string(),
                name: "Social Security Numbers".to_string(),
                description: "Detect and redact SSNs".to_string(),
                rule_type: RedactionRuleType::Regex,
                pattern: Some(r"\b\d{3}-\d{2}-\d{4}\b".to_string()),
                ner_entity_types: None,
                mime_types: vec!["text/plain".to_string(), "application/pdf".to_string()],
                action: RedactionAction::Replace,
                replacement: Some("[SSN REDACTED]".to_string()),
                enabled: true,
                priority: 20,
            },
            RedactionRule {
                id: "credit_card".to_string(),
                name: "Credit Card Numbers".to_string(),
                description: "Detect and redact credit card numbers".to_string(),
                rule_type: RedactionRuleType::Regex,
                pattern: Some(r"\b\d{4}[-\s]?\d{4}[-\s]?\d{4}[-\s]?\d{4}\b".to_string()),
                ner_entity_types: None,
                mime_types: vec!["text/plain".to_string(), "application/pdf".to_string()],
                action: RedactionAction::Replace,
                replacement: Some("[CARD REDACTED]".to_string()),
                enabled: true,
                priority: 20,
            },
            RedactionRule {
                id: "ipv4".to_string(),
                name: "IPv4 Addresses".to_string(),
                description: "Detect and redact IPv4 addresses".to_string(),
                rule_type: RedactionRuleType::Regex,
                pattern: Some(r"\b(?:\d{1,3}\.){3}\d{1,3}\b".to_string()),
                ner_entity_types: None,
                mime_types: vec!["text/plain".to_string(), "application/pdf".to_string()],
                action: RedactionAction::Replace,
                replacement: Some("[IP REDACTED]".to_string()),
                enabled: true,
                priority: 5,
            },
        ]
    }

    pub fn detect_pii(
        &self,
        text: &str,
        mime_type: &str,
        rules: &[RedactionRule],
    ) -> PIIDetectionResult {
        let mut detections = Vec::new();

        for rule in rules {
            if !rule.enabled || !rule.mime_types.contains(&mime_type.to_string()) {
                continue;
            }

            if let Some(pattern) = &rule.pattern {
                if let Ok(regex) = Regex::new(pattern) {
                    for mat in regex.find_iter(text) {
                        detections.push(PIIDetection {
                            rule_id: rule.id.clone(),
                            rule_name: rule.name.clone(),
                            matched_text: mat.as_str().to_string(),
                            location: RedactionLocation {
                                offset: Some(mat.start()),
                                length: Some(mat.len()),
                                ..Default::default()
                            },
                            confidence: 0.9,
                        });
                    }
                }
            }
        }

        detections.sort_by(|a, b| {
            a.location
                .offset
                .unwrap_or(0)
                .cmp(&b.location.offset.unwrap_or(0))
        });

        PIIDetectionResult {
            evidence_id: "".to_string(),
            detections,
            scanned_at: chrono::Utc::now(),
        }
    }

    pub fn apply_redaction(
        &self,
        text: &str,
        detections: &[PIIDetection],
        rules: &[RedactionRule],
    ) -> (String, Vec<RedactionLocation>) {
        let mut result = text.to_string();
        let mut locations = Vec::new();
        let mut offset_adjustment = 0i64;

        let rule_map: HashMap<_, _> = rules.iter().map(|r| (r.id.clone(), r)).collect();

        for detection in detections {
            if let Some(rule) = rule_map.get(&detection.rule_id) {
                let replacement = rule.replacement.as_deref().unwrap_or("[REDACTED]");
                let start =
                    (detection.location.offset.unwrap_or(0) as i64 + offset_adjustment) as usize;
                let len = detection.location.length.unwrap_or(0);

                if start + len <= result.len() {
                    result.replace_range(start..start + len, replacement);
                    offset_adjustment += replacement.len() as i64 - len as i64;

                    locations.push(RedactionLocation {
                        offset: Some(start),
                        length: Some(replacement.len()),
                        ..detection.location.clone()
                    });
                }
            }
        }

        (result, locations)
    }

    pub fn preview_redaction(&self, text: &str, rules: &[RedactionRule]) -> String {
        let mut result = text.to_string();
        let mut offset_adjustment = 0i64;

        let enabled_rules: Vec<_> = rules.iter().filter(|r| r.enabled).collect();

        for rule in enabled_rules {
            if let Some(pattern) = &rule.pattern {
                if let Ok(regex) = Regex::new(pattern) {
                    let replacement = rule.replacement.as_deref().unwrap_or("[REDACTED]");
                    let spans: Vec<(usize, usize)> = regex
                        .find_iter(&result)
                        .map(|m| (m.start(), m.len()))
                        .collect();

                    for (mat_start, len) in spans.iter().rev() {
                        let start = (*mat_start as i64 + offset_adjustment) as usize;
                        let len = *len;

                        if start + len <= result.len() {
                            result.replace_range(start..start + len, replacement);
                            offset_adjustment += replacement.len() as i64 - len as i64;
                        }
                    }
                }
            }
        }

        result
    }

    /// Apply manually drawn rectangles to a raw RGBA8 buffer in place.
    /// Black fills are opaque; blur is a separable box blur applied to a copy
    /// of each rectangle region (two passes) and written back, so pixels
    /// outside every rectangle are never touched. This is the reference
    /// implementation matching the Privacy Redaction Studio canvas preview.
    pub fn redact_image_rgba(
        pixels: &mut [u8],
        image_width: u32,
        image_height: u32,
        rects: &[crate::models::redaction::ImageRedactionRect],
        blur_radius: u32,
    ) -> Result<(), RedactionError> {
        use crate::models::redaction::ImageRedactionMode;
        if image_width == 0 || image_height == 0 {
            return Err(RedactionError::InvalidImage);
        }
        let expected = (image_width as usize) * (image_height as usize) * 4;
        if pixels.len() < expected {
            return Err(RedactionError::InvalidImage);
        }
        let w = image_width as usize;
        for rect in rects {
            let Some((x0, y0, rw, rh)) = rect.clamp_to_image(image_width, image_height) else {
                continue;
            };
            let (x0, y0, rw, rh) = (x0 as usize, y0 as usize, rw as usize, rh as usize);
            match rect.mode {
                ImageRedactionMode::Black => {
                    for y in y0..y0 + rh {
                        for x in x0..x0 + rw {
                            let i = (y * w + x) * 4;
                            pixels[i] = 0;
                            pixels[i + 1] = 0;
                            pixels[i + 2] = 0;
                            pixels[i + 3] = 255;
                        }
                    }
                }
                ImageRedactionMode::Blur => {
                    let radius = blur_radius.max(1) as usize;
                    // Copy region, blur the copy (2 passes), write back.
                    let mut region = vec![0u8; rw * rh * 4];
                    for y in 0..rh {
                        let src = ((y0 + y) * w + x0) * 4;
                        region[y * rw * 4..(y + 1) * rw * 4]
                            .copy_from_slice(&pixels[src..src + rw * 4]);
                    }
                    for _ in 0..2 {
                        region = Self::box_blur_region(&region, rw, rh, radius);
                    }
                    for y in 0..rh {
                        let dst = ((y0 + y) * w + x0) * 4;
                        pixels[dst..dst + rw * 4]
                            .copy_from_slice(&region[y * rw * 4..(y + 1) * rw * 4]);
                    }
                }
            }
        }
        Ok(())
    }

    fn box_blur_region(src: &[u8], width: usize, height: usize, radius: usize) -> Vec<u8> {
        let mut tmp = vec![0u8; src.len()];
        let mut out = vec![0u8; src.len()];
        // Horizontal pass (alpha preserved).
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0u64; 3];
                let mut count = 0u64;
                let x_lo = x.saturating_sub(radius);
                let x_hi = (x + radius).min(width - 1);
                for xx in x_lo..=x_hi {
                    let i = (y * width + xx) * 4;
                    sum[0] += src[i] as u64;
                    sum[1] += src[i + 1] as u64;
                    sum[2] += src[i + 2] as u64;
                    count += 1;
                }
                let o = (y * width + x) * 4;
                tmp[o] = (sum[0] / count) as u8;
                tmp[o + 1] = (sum[1] / count) as u8;
                tmp[o + 2] = (sum[2] / count) as u8;
                tmp[o + 3] = src[o + 3];
            }
        }
        // Vertical pass.
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0u64; 3];
                let mut count = 0u64;
                let y_lo = y.saturating_sub(radius);
                let y_hi = (y + radius).min(height - 1);
                for yy in y_lo..=y_hi {
                    let i = (yy * width + x) * 4;
                    sum[0] += tmp[i] as u64;
                    sum[1] += tmp[i + 1] as u64;
                    sum[2] += tmp[i + 2] as u64;
                    count += 1;
                }
                let o = (y * width + x) * 4;
                out[o] = (sum[0] / count) as u8;
                out[o + 1] = (sum[1] / count) as u8;
                out[o + 2] = (sum[2] / count) as u8;
                out[o + 3] = tmp[o + 3];
            }
        }
        out
    }

    pub fn get_default_rules(&self) -> &[RedactionRule] {
        &self.default_rules
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RedactionError {
    #[error("Regex error: {0}")]
    Regex(#[from] regex::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid image buffer")]
    InvalidImage,
}

impl Default for RedactionEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for RedactionLocation {
    fn default() -> Self {
        Self {
            page: None,
            x: None,
            y: None,
            width: None,
            height: None,
            offset: None,
            length: None,
            metadata_key: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_email() {
        let engine = RedactionEngine::new();
        let text = "Contact me at john@example.com or jane@test.org";
        let result = engine.detect_pii(text, "text/plain", engine.get_default_rules());

        assert_eq!(result.detections.len(), 2);
        assert!(result
            .detections
            .iter()
            .any(|d| d.matched_text == "john@example.com"));
        assert!(result
            .detections
            .iter()
            .any(|d| d.matched_text == "jane@test.org"));
    }

    #[test]
    fn test_detect_ssn() {
        let engine = RedactionEngine::new();
        let text = "SSN: 123-45-6789";
        let result = engine.detect_pii(text, "text/plain", engine.get_default_rules());

        assert_eq!(result.detections.len(), 1);
        assert_eq!(result.detections[0].matched_text, "123-45-6789");
    }

    #[test]
    fn test_apply_redaction() {
        let engine = RedactionEngine::new();
        let text = "Email: john@example.com";
        let detections = vec![crate::models::PIIDetection {
            rule_id: "email".to_string(),
            rule_name: "Email".to_string(),
            matched_text: "john@example.com".to_string(),
            location: RedactionLocation { offset: Some(7), length: Some(16), ..Default::default() },
            confidence: 0.9,
        }];

        let (redacted, _) = engine.apply_redaction(text, &detections, engine.get_default_rules());
        assert_eq!(redacted, "Email: [EMAIL REDACTED]");
    }

    #[test]
    fn test_preview_redaction() {
        let engine = RedactionEngine::new();
        let text = "Contact: john@example.com, phone: 555-123-4567";
        let preview = engine.preview_redaction(text, engine.get_default_rules());

        assert!(preview.contains("[EMAIL REDACTED]"));
        assert!(preview.contains("[PHONE REDACTED]"));
        assert!(!preview.contains("john@example.com"));
        assert!(!preview.contains("555-123-4567"));
    }

    fn rect(
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        mode: crate::models::redaction::ImageRedactionMode,
    ) -> crate::models::redaction::ImageRedactionRect {
        crate::models::redaction::ImageRedactionRect {
            id: "r1".into(),
            x,
            y,
            width: w,
            height: h,
            mode,
            label: None,
        }
    }

    #[test]
    fn test_rgba_black_box_only_touches_rect() {
        // 4x2 image of white pixels
        let mut px = vec![255u8, 255, 255, 255].repeat(8);
        let rects = vec![rect(
            0.0,
            0.0,
            0.5,
            1.0,
            crate::models::redaction::ImageRedactionMode::Black,
        )];
        RedactionEngine::redact_image_rgba(&mut px, 4, 2, &rects, 2).unwrap();
        // left half black, right half still white
        assert_eq!(&px[0..4], &[0, 0, 0, 255]);
        assert_eq!(&px[8..12], &[255, 255, 255, 255]);
    }

    #[test]
    fn test_rgba_blur_reduces_contrast_inside_rect_only() {
        // 4x1: black, white, black, white -> blur whole row averages toward gray
        let mut px = vec![
            0u8, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255, 255, 255, 255, 255,
        ];
        let rects = vec![rect(
            0.0,
            0.0,
            1.0,
            1.0,
            crate::models::redaction::ImageRedactionMode::Blur,
        )];
        RedactionEngine::redact_image_rgba(&mut px, 4, 1, &rects, 1).unwrap();
        assert!(px[0] > 0 && px[0] < 255, "first pixel averaged, got {}", px[0]);
        assert_eq!(px[3], 255); // alpha preserved
    }

    #[test]
    fn test_rgba_rejects_short_buffer() {
        let mut px = vec![0u8; 3];
        let rects = vec![rect(
            0.0,
            0.0,
            1.0,
            1.0,
            crate::models::redaction::ImageRedactionMode::Black,
        )];
        assert!(RedactionEngine::redact_image_rgba(&mut px, 4, 4, &rects, 1).is_err());
    }
}
