#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InlineSpan {
    Normal(String),
    Bold(String),
    Emphasis(String),
    Cue(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptBlock {
    Chapter {
        level: u8,
        title: String,
    },
    Cue {
        label: String,
    },
    Note {
        text: String,
    },
    Divider,
    Blank,
    Paragraph {
        spans: Vec<InlineSpan>,
        word_count: usize,
    },
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct ChapterRef {
    pub block_index: usize,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct ParsedScript {
    pub blocks: Vec<ScriptBlock>,
    pub chapters: Vec<ChapterRef>,
    pub total_words: usize,
    pub cue_count: usize,
}

impl ParsedScript {
    pub fn parse(raw: &str) -> Self {
        let mut blocks = Vec::new();
        let mut chapters = Vec::new();
        let mut total_words = 0usize;
        let mut cue_count = 0usize;

        for line in raw.lines() {
            let trimmed = line.trim();

            if trimmed.is_empty() {
                // Collapse consecutive blank lines for clean rhythm.
                if !matches!(blocks.last(), Some(ScriptBlock::Blank) | None) {
                    blocks.push(ScriptBlock::Blank);
                }
                continue;
            }

            if trimmed == "---" || trimmed == "***" || trimmed == "___" {
                blocks.push(ScriptBlock::Divider);
                continue;
            }

            if let Some(note) = trimmed.strip_prefix("//") {
                blocks.push(ScriptBlock::Note {
                    text: note.trim().to_string(),
                });
                continue;
            }

            if let Some(rest) = trimmed.strip_prefix("## ") {
                let title = rest.trim().to_string();
                let idx = blocks.len();
                chapters.push(ChapterRef {
                    block_index: idx,
                    title: title.clone(),
                });
                blocks.push(ScriptBlock::Chapter { level: 2, title });
                continue;
            }

            if let Some(rest) = trimmed.strip_prefix("# ") {
                let title = rest.trim().to_string();
                let idx = blocks.len();
                chapters.push(ChapterRef {
                    block_index: idx,
                    title: title.clone(),
                });
                blocks.push(ScriptBlock::Chapter { level: 1, title });
                continue;
            }

            if is_standalone_cue(trimmed) {
                cue_count += 1;
                blocks.push(ScriptBlock::Cue {
                    label: trimmed[1..trimmed.len() - 1].trim().to_string(),
                });
                continue;
            }

            let spans = parse_inline_spans(trimmed);
            let mut wc = 0usize;
            for span in &spans {
                match span {
                    InlineSpan::Normal(t)
                    | InlineSpan::Bold(t)
                    | InlineSpan::Emphasis(t) => {
                        wc += count_spoken_words(t);
                    }
                    InlineSpan::Cue(_) => {
                        cue_count += 1;
                    }
                }
            }
            total_words += wc;
            blocks.push(ScriptBlock::Paragraph {
                spans,
                word_count: wc,
            });
        }

        // Remove trailing blank block.
        while matches!(blocks.last(), Some(ScriptBlock::Blank)) {
            blocks.pop();
        }

        Self {
            blocks,
            chapters,
            total_words,
            cue_count,
        }
    }

    pub fn estimated_duration_secs(&self, wpm: f32) -> f32 {
        let safe_wpm = wpm.max(20.0);
        // Add ~0.9 s per standalone/inline cue to reflect natural pauses.
        (self.total_words as f32 / safe_wpm) * 60.0 + (self.cue_count as f32 * 0.9)
    }
}

fn is_standalone_cue(trimmed: &str) -> bool {
    trimmed.starts_with('[')
        && trimmed.ends_with(']')
        && trimmed.len() >= 3
        && !trimmed[1..trimmed.len() - 1].contains('[')
        && !trimmed[1..trimmed.len() - 1].contains(']')
}

fn parse_inline_spans(input: &str) -> Vec<InlineSpan> {
    let mut spans = Vec::new();
    let mut buf = String::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    let flush_normal = |spans: &mut Vec<InlineSpan>, buf: &mut String| {
        if !buf.is_empty() {
            spans.push(InlineSpan::Normal(std::mem::take(buf)));
        }
    };

    while i < chars.len() {
        // Bold **...**
        if i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '*' {
            if let Some(end) = find_double_char(&chars, i + 2, '*') {
                flush_normal(&mut spans, &mut buf);
                let text: String = chars[i + 2..end].iter().collect();
                if !text.is_empty() {
                    spans.push(InlineSpan::Bold(text));
                }
                i = end + 2;
                continue;
            }
        }

        // Emphasis *...*
        if chars[i] == '*' {
            if let Some(end) = find_single_char(&chars, i + 1, '*') {
                flush_normal(&mut spans, &mut buf);
                let text: String = chars[i + 1..end].iter().collect();
                if !text.is_empty() {
                    spans.push(InlineSpan::Emphasis(text));
                }
                i = end + 1;
                continue;
            }
        }

        // Inline cue [...]
        if chars[i] == '[' {
            if let Some(end) = find_single_char(&chars, i + 1, ']') {
                flush_normal(&mut spans, &mut buf);
                let label: String = chars[i + 1..end].iter().collect();
                let trimmed = label.trim();
                if !trimmed.is_empty() {
                    spans.push(InlineSpan::Cue(trimmed.to_string()));
                }
                i = end + 1;
                continue;
            }
        }

        buf.push(chars[i]);
        i += 1;
    }

    flush_normal(&mut spans, &mut buf);
    spans
}

fn find_double_char(chars: &[char], start: usize, target: char) -> Option<usize> {
    let mut i = start;
    while i + 1 < chars.len() {
        if chars[i] == target && chars[i + 1] == target {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn find_single_char(chars: &[char], start: usize, target: char) -> Option<usize> {
    (start..chars.len()).find(|&i| chars[i] == target)
}

pub fn count_spoken_words(text: &str) -> usize {
    text.split_whitespace()
        .filter(|tok| tok.chars().any(|c| c.is_alphanumeric()))
        .count()
}

pub fn format_mm_ss(seconds: f32) -> String {
    let total = seconds.max(0.0).round() as u32;
    let mins = total / 60;
    let secs = total % 60;
    format!("{mins:02}:{secs:02}")
}

pub fn default_demo_script() -> String {
    include_str!("../examples/demo_youtube_fr.md").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chapters_cues_notes_and_emphasis() {
        let raw = "\
# INTRO
// Note non lue
[PAUSE]
Voici le **point clé** et un *détail* [RESPIRATION] important.
---
## Suite
Deuxième phrase.";
        let parsed = ParsedScript::parse(raw);

        assert_eq!(parsed.chapters.len(), 2);
        assert_eq!(parsed.chapters[0].block_index, 0);
        assert_eq!(parsed.chapters[0].title, "INTRO");
        assert_eq!(parsed.chapters[1].title, "Suite");
        assert_eq!(parsed.cue_count, 2);
        assert_eq!(parsed.total_words, 10);

        assert!(matches!(parsed.blocks[0], ScriptBlock::Chapter { level: 1, .. }));
        assert!(matches!(parsed.blocks[1], ScriptBlock::Note { .. }));
        assert!(matches!(parsed.blocks[2], ScriptBlock::Cue { .. }));
        if let ScriptBlock::Paragraph { spans, word_count } = &parsed.blocks[3] {
            assert_eq!(*word_count, 8);
            assert!(spans.contains(&InlineSpan::Bold("point clé".to_string())));
            assert!(spans.contains(&InlineSpan::Emphasis("détail".to_string())));
            assert!(spans.contains(&InlineSpan::Cue("RESPIRATION".to_string())));
        } else {
            panic!("Expected paragraph at index 3");
        }
        assert!(matches!(parsed.blocks[4], ScriptBlock::Divider));
    }

    #[test]
    fn computes_duration_with_french_wpm() {
        let raw = "word ".repeat(135);
        let parsed = ParsedScript::parse(&raw);
        assert_eq!(parsed.total_words, 135);
        let secs = parsed.estimated_duration_secs(135.0);
        assert!((secs - 60.0).abs() < 0.01);
    }

    #[test]
    fn excludes_punctuation_only_tokens() {
        assert_eq!(count_spoken_words("Bonjour … — alors !"), 2);
    }

    #[test]
    fn formats_mm_ss_cleanly() {
        assert_eq!(format_mm_ss(0.0), "00:00");
        assert_eq!(format_mm_ss(75.4), "01:15");
        assert_eq!(format_mm_ss(-5.0), "00:00");
    }

    #[test]
    fn demo_script_is_rich_and_valid() {
        let demo = ParsedScript::parse(&default_demo_script());
        assert!(demo.chapters.len() >= 3);
        assert!(demo.cue_count >= 4);
        assert!(demo.total_words >= 120);
    }
}
