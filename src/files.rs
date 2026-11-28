//! Local file access.
//!
//! Files are only ever read when the user explicitly attaches them in the file
//! browser or drops them on the composer. Nothing is scanned in the background,
//! and contents are only sent to the model as part of the message they belong to.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::model::Attachment;

/// Per-file limit for text sent to the model.
pub const MAX_FILE_BYTES: usize = 192 * 1024;
/// Total attachment budget for a single message.
pub const MAX_TOTAL_BYTES: usize = 768 * 1024;
/// Cap on directory entries returned to the picker.
pub const MAX_DIR_ENTRIES: usize = 500;

#[derive(Debug, Clone)]
pub struct DirEntryInfo {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

pub fn home_dir() -> PathBuf {
    std::env::var("USERPROFILE")
        .ok()
        .or_else(|| std::env::var("HOME").ok())
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Directories first, then files, both case-insensitively sorted.
pub fn list_dir(dir: &Path) -> Result<Vec<DirEntryInfo>, String> {
    let mut entries = Vec::new();
    let read = fs::read_dir(dir).map_err(|e| format!("Cannot open {}: {e}", dir.display()))?;
    for entry in read.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('$') {
            continue; // Windows system junctions
        }
        let is_dir = path.is_dir();
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        entries.push(DirEntryInfo {
            path,
            name,
            is_dir,
            size,
        });
        if entries.len() >= MAX_DIR_ENTRIES {
            break;
        }
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

/// Read a text file, truncating at `max_bytes` on a character boundary.
pub fn read_text(path: &Path, max_bytes: usize) -> Result<(String, bool), String> {
    let mut file =
        fs::File::open(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
    let mut buffer = Vec::with_capacity(8192);
    file.by_ref()
        .take(max_bytes as u64 + 1)
        .read_to_end(&mut buffer)
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;

    if buffer.iter().take(8192).any(|b| *b == 0) {
        return Err(format!(
            "{} looks like a binary file, so it was not attached.",
            display_name(path)
        ));
    }

    let truncated = buffer.len() > max_bytes;
    if truncated {
        buffer.truncate(max_bytes);
        // Never cut a UTF-8 sequence in half.
        while !buffer.is_empty() && std::str::from_utf8(&buffer).is_err() {
            buffer.pop();
        }
    }
    let text = String::from_utf8(buffer)
        .map_err(|_| format!("{} is not valid UTF-8 text.", display_name(path)))?;
    Ok((text.replace("\r\n", "\n"), truncated))
}

/// Load one file into an attachment. Failures are captured in the attachment so
/// the composer can show them without losing the rest of the message.
pub fn build_attachment(path: &Path) -> Attachment {
    let name = display_name(path);
    match read_text(path, MAX_FILE_BYTES) {
        Ok((content, truncated)) => Attachment {
            path: path.to_string_lossy().to_string(),
            name,
            bytes: content.len(),
            truncated,
            language: language_for(path),
            content,
            error: None,
        },
        Err(error) => Attachment {
            path: path.to_string_lossy().to_string(),
            name,
            bytes: 0,
            truncated: false,
            language: language_for(path),
            content: String::new(),
            error: Some(error),
        },
    }
}

pub fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string())
}

pub fn total_bytes(attachments: &[Attachment]) -> usize {
    attachments
        .iter()
        .filter(|a| a.error.is_none())
        .map(|a| a.content.len())
        .sum()
}

/// Build the text block appended to the user message for the model.
pub fn render_context(attachments: &[Attachment]) -> String {
    let usable: Vec<&Attachment> = attachments
        .iter()
        .filter(|a| a.error.is_none() && !a.content.trim().is_empty())
        .collect();
    if usable.is_empty() {
        return String::new();
    }
    let mut out = String::from("\n\n---\nAttached files from the user's computer:\n");
    for file in usable {
        out.push_str(&format!(
            "\n#### {}\n`{}`\n\n```{}\n",
            file.name, file.path, file.language
        ));
        out.push_str(&file.content);
        if !file.content.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("```\n");
        if file.truncated {
            out.push_str("_(file truncated to the first 192 KB)_\n");
        }
    }
    out
}

/// Rough syntax-highlighting hint derived from the extension.
pub fn language_for(path: &Path) -> String {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let lang = match ext.as_str() {
        "rs" => "rust",
        "py" | "pyw" => "python",
        "js" | "mjs" | "cjs" | "jsx" => "javascript",
        "ts" | "tsx" | "mts" => "typescript",
        "json" | "jsonc" => "json",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "sh" | "bash" | "zsh" => "bash",
        "ps1" => "powershell",
        "html" | "htm" => "html",
        "css" | "scss" => "css",
        "md" | "markdown" => "markdown",
        "sql" => "sql",
        "go" => "go",
        "c" | "h" => "c",
        "cpp" | "cc" | "hpp" => "cpp",
        "cs" => "csharp",
        "java" | "kt" => "java",
        "swift" => "swift",
        "rb" => "ruby",
        "php" => "php",
        "xml" => "xml",
        "ini" | "cfg" | "conf" => "ini",
        _ => "",
    };
    lang.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
        let dir = std::env::temp_dir().join(crate::util::new_id("files-test"));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        let mut file = fs::File::create(&path).unwrap();
        file.write_all(bytes).unwrap();
        path
    }

    #[test]
    fn reads_text_and_normalises_newlines() {
        let path = temp_file("a.txt", b"line1\r\nline2\r\n");
        let (text, truncated) = read_text(&path, 1024).unwrap();
        assert_eq!(text, "line1\nline2\n");
        assert!(!truncated);
    }

    #[test]
    fn truncates_at_char_boundary() {
        let path = temp_file("unicode.txt", "äöüäöüäöü".as_bytes());
        let (text, truncated) = read_text(&path, 7).unwrap();
        assert!(truncated);
        assert!(text.len() <= 6, "got {} bytes", text.len());
        assert!(text.starts_with('ä'));
    }

    #[test]
    fn binary_files_are_refused() {
        let path = temp_file("blob.bin", &[0x00, 0x01, 0x02, 0x03]);
        let err = read_text(&path, 1024).unwrap_err();
        assert!(err.contains("binary"));
    }

    #[test]
    fn attachments_render_as_fenced_context() {
        let attachment = Attachment {
            path: "C:/notes/todo.md".into(),
            name: "todo.md".into(),
            bytes: 12,
            truncated: false,
            language: "markdown".into(),
            content: "# Tasks\n- one".into(),
            error: None,
        };
        let context = render_context(std::slice::from_ref(&attachment));
        assert!(context.contains("```markdown"));
        assert!(context.contains("# Tasks"));
        assert!(context.contains("todo.md"));
    }

    #[test]
    fn directory_listing_puts_directories_first() {
        let dir = std::env::temp_dir().join(crate::util::new_id("dir-test"));
        fs::create_dir_all(dir.join("nested")).unwrap();
        fs::write(dir.join("zfile.txt"), b"x").unwrap();
        let entries = list_dir(&dir).unwrap();
        assert!(entries[0].is_dir);
        assert!(entries.iter().any(|e| e.name == "zfile.txt"));
    }

    #[test]
    fn languages_are_guessed_from_extensions() {
        assert_eq!(language_for(Path::new("main.rs")), "rust");
        assert_eq!(language_for(Path::new("data.JSON")), "json");
        assert_eq!(language_for(Path::new("unknown.xyz")), "");
    }
}
